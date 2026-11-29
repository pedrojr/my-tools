//! gmeet: watches Google Calendar from the system tray and opens each Google
//! Meet call in Chrome a few minutes before it starts, in the Chrome profile
//! where the calendar account is signed in.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod auth;
mod browser;
mod calendar;
mod config;
mod http;
mod scheduler;
mod store;

use std::io::Write as _;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use chrono::{Local, Utc};
use common::tray::{self, Item, Tray, WM_TRAY};
use common::{Lang, tr, wide};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use calendar::Event;
use config::Config;
use scheduler::Scheduler;

const TICK: Duration = Duration::from_secs(15);
const SYNC_EVERY: Duration = Duration::from_secs(2 * 60);
const LOOK_AHEAD_HOURS: i64 = 24;
const MAX_TITLE: usize = 40;

/// Posted to the window when the tray needs a refresh or a notification.
const WM_UPDATE: u32 = WM_APP + 2;
const TIMER_TRAY: usize = 1;

const CMD_OPEN_NEXT: u32 = 2;
const CMD_ACCOUNT: u32 = 3;
const CMD_AUTOSTART: u32 = 4;
const CMD_PAUSE: u32 = 5;
const CMD_FOLDER: u32 = 6;
const CMD_QUIT: u32 = 7;
const CMD_LANG: u32 = 10;

/// State shared by the UI thread, the sync thread and the sign-in thread.
struct Shared {
    cfg: Config,
    token: Option<auth::Token>,
    events: Vec<Event>,
    last_sync: Option<Instant>,
    sync_failed: bool,
    /// Set while a sign-in is in progress; storing `true` cancels it.
    signing_in: Option<Arc<AtomicBool>>,
    sched: Scheduler,
    /// Notifications waiting for the UI thread: (title, body).
    notices: Vec<(String, String)>,
}

static SHARED: OnceLock<Mutex<Shared>> = OnceLock::new();
static HWND_MAIN: AtomicUsize = AtomicUsize::new(0);
/// Wakes the sync thread before its next tick.
static KICK: AtomicBool = AtomicBool::new(false);
static TASKBAR_CREATED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn shared() -> MutexGuard<'static, Shared> {
    SHARED.get().expect("state").lock().unwrap_or_else(|e| e.into_inner())
}

fn post_update() {
    let h = HWND_MAIN.load(Ordering::Relaxed);
    if h != 0 {
        unsafe { PostMessageW(h as HWND, WM_UPDATE, 0, 0) };
    }
}

fn notify(title: &str, body: &str) {
    shared().notices.push((title.into(), body.into()));
    post_update();
}

/// Appends a line to `gmeet.log` in the app folder (kept under 1 MB).
fn log(msg: &str) {
    let path = common::paths::app_dir(config::APP).join("gmeet.log");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 1 << 20) {
        let _ = std::fs::rename(&path, path.with_extension("log.old"));
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "{} {msg}", Local::now().format("%Y-%m-%d %H:%M:%S"));
    }
}

fn open_default(url: &str) -> bool {
    let (verb, target) = (wide("open"), wide(url));
    unsafe { ShellExecuteW(null_mut(), verb.as_ptr(), target.as_ptr(), null(), null(), SW_SHOWNORMAL) as isize > 32 }
}

/// Event title shortened to fit a menu line.
fn title(e: &Event) -> String {
    if e.title.is_empty() {
        return tr("(sem título)", "(no title)").into();
    }
    let chars: Vec<char> = e.title.chars().collect();
    if chars.len() <= MAX_TITLE { e.title.clone() } else { chars[..MAX_TITLE - 1].iter().collect::<String>() + "…" }
}

fn main() {
    let cfg = Config::load();
    cfg.language.set();
    // A second instance would open every meeting twice.
    let Some(_guard) = common::instance::acquire(config::APP) else { return };

    let lead = chrono::Duration::minutes(cfg.lead_minutes);
    let token = store::load();
    let _ = SHARED.set(Mutex::new(Shared {
        cfg,
        token,
        events: Vec::new(),
        last_sync: None,
        sync_failed: false,
        signing_in: None,
        sched: Scheduler::new(lead),
        notices: Vec::new(),
    }));
    log("gmeet started");
    std::thread::spawn(sync_loop);
    unsafe { run() };
}

// ---------------------------------------------------------------- sync thread

fn sync_loop() {
    loop {
        tick();
        let until = Instant::now() + TICK;
        while Instant::now() < until && !KICK.swap(false, Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(250));
        }
    }
}

fn tick() {
    let stale = {
        let s = shared();
        s.token.is_some() && s.last_sync.is_none_or(|t| t.elapsed() >= SYNC_EVERY)
    };
    if stale {
        sync();
    }
    let due = {
        let mut s = shared();
        if s.token.is_some() && !s.cfg.paused {
            let events = s.events.clone();
            s.sched.due(&events, Utc::now())
        } else {
            Vec::new()
        }
    };
    for e in due {
        open_meeting(&e);
    }
    post_update();
}

fn sync() {
    let dir = common::paths::app_dir(config::APP);
    let client = match auth::load_client(&dir) {
        Ok(c) => c,
        Err(e) => {
            log(&format!("saved token ignored: {e}"));
            return;
        }
    };
    let Some(mut token) = shared().token.clone() else { return };
    let now = Utc::now();
    let mut result = Err(calendar::Error::Unauthorized);
    // A rejected access token gets one refresh and one more try.
    for attempt in 0..2 {
        match auth::fresh(&client, &mut token) {
            Ok(true) => {
                if let Err(e) = store::save(&token) {
                    log(&format!("cannot save the token: {e}"));
                }
            }
            Ok(false) => {}
            Err(auth::Error::Revoked) => {
                result = Err(calendar::Error::Unauthorized);
                break;
            }
            Err(e) => {
                result = Err(calendar::Error::Other(e.to_string()));
                break;
            }
        }
        result = calendar::upcoming(&token.access_token, now, now + chrono::Duration::hours(LOOK_AHEAD_HOURS));
        if matches!(result, Err(calendar::Error::Unauthorized)) && attempt == 0 {
            auth::expire(&mut token);
            continue;
        }
        break;
    }

    match result {
        Err(calendar::Error::Unauthorized) => {
            log("token rejected, signing out");
            sign_out();
            notify(
                tr("Sessão expirada", "Session expired"),
                tr("Entre com o Google novamente.", "Sign in with Google again."),
            );
        }
        Err(e) => {
            // Keep the last known events: a network blip must not hide a meeting.
            log(&format!("calendar sync failed: {e}"));
            let mut s = shared();
            s.token = Some(token);
            s.last_sync = Some(Instant::now());
            s.sync_failed = true;
        }
        Ok(events) => {
            let mut s = shared();
            s.token = Some(token);
            s.last_sync = Some(Instant::now());
            s.sync_failed = false;
            s.events = events;
        }
    }
}

/// Opens the meeting in the Chrome profile of the calendar account, or in the
/// default browser when Chrome cannot be started.
fn open_meeting(e: &Event) {
    let (email, chrome_path) = {
        let s = shared();
        (s.cfg.email.clone(), s.cfg.chrome_path.clone())
    };
    let link = browser::meet_url(&e.meet_url, &email);
    let chrome = browser::find(&chrome_path).ok_or_else(|| "Chrome not found".to_string()).and_then(|inst| {
        let profile = browser::profile_for(&inst.user_data_dir, &email);
        if profile.is_none() {
            log("no Chrome profile for the account, using the last active one");
        }
        browser::open(&inst, profile.as_deref(), &link).map_err(|e| e.to_string())
    });
    let ok = match chrome {
        Ok(()) => true,
        Err(err) => {
            log(&format!("cannot start Chrome, using the default browser: {err}"));
            open_default(&link)
        }
    };
    if ok {
        log(&format!("meeting opened: {} at {}", e.id, e.start));
        notify(tr("Abrindo reunião", "Opening meeting"), &title(e));
    } else {
        log(&format!("cannot open the meeting {}", e.id));
        notify(tr("Não foi possível abrir a reunião", "Could not open the meeting"), &title(e));
    }
}

fn sign_out() {
    store::delete();
    let mut s = shared();
    s.token = None;
    s.events.clear();
    s.sync_failed = false;
    s.cfg.email.clear();
    s.cfg.save();
}

/// Explains that the Google OAuth client is missing and offers to open the
/// folder where `credentials.json` goes. A dialog, not a toast: the toast can
/// be hidden by Do Not Disturb, and then the sign-in seems to do nothing.
fn missing_client_dialog(dir: &std::path::Path) {
    let text = match Lang::current() {
        Lang::PtBr => format!(
            "O gmeet precisa de um cliente OAuth do Google para entrar.\n\n\
             1. No Google Cloud Console, ative a Google Calendar API.\n\
             2. Crie uma credencial OAuth do tipo \"App para computador\".\n\
             3. Baixe o JSON e salve como {} nesta pasta:\n{}\n\n\
             O README do gmeet tem o passo a passo.\n\nAbrir a pasta agora?",
            auth::CREDENTIALS_FILE,
            dir.display()
        ),
        Lang::En => format!(
            "gmeet needs a Google OAuth client to sign in.\n\n\
             1. In the Google Cloud Console, enable the Google Calendar API.\n\
             2. Create an OAuth credential of type \"Desktop app\".\n\
             3. Download the JSON and save it as {} in this folder:\n{}\n\n\
             The gmeet README has the full steps.\n\nOpen the folder now?",
            auth::CREDENTIALS_FILE,
            dir.display()
        ),
    };
    let (text, caption) = (wide(&text), wide(tr("gmeet: cliente OAuth ausente", "gmeet: OAuth client missing")));
    let flags = MB_YESNO | MB_ICONINFORMATION | MB_TOPMOST | MB_SETFOREGROUND;
    if unsafe { MessageBoxW(null_mut(), text.as_ptr(), caption.as_ptr(), flags) } == IDYES {
        let _ = std::fs::create_dir_all(dir);
        open_default(&dir.to_string_lossy());
    }
}

fn sign_in() {
    let dir = common::paths::app_dir(config::APP);
    let client = match auth::load_client(&dir) {
        Ok(c) => c,
        Err(auth::Error::NoCredentials) => {
            log(&format!("no OAuth client: {} not found", dir.join(auth::CREDENTIALS_FILE).display()));
            missing_client_dialog(&dir);
            return;
        }
        Err(e) => {
            log(&format!("cannot load the OAuth client: {e}"));
            notify(tr("Falha no login", "Sign-in failed"), &e.to_string());
            return;
        }
    };
    let cancel = Arc::new(AtomicBool::new(false));
    shared().signing_in = Some(cancel.clone());
    post_update();

    log("sign-in started");
    let result = auth::login(&client, &cancel, |url| {
        if !open_default(url) {
            log("cannot open the browser for the sign-in");
            notify(
                tr("Falha no login", "Sign-in failed"),
                tr("Não foi possível abrir o navegador.", "Could not open the browser."),
            );
        }
    })
    .and_then(|token| auth::email(&token).map(|email| (token, email)));
    shared().signing_in = None;

    match result {
        Ok((token, email)) => {
            if let Err(e) = store::save(&token) {
                log(&format!("cannot save the token: {e}"));
            }
            let mut s = shared();
            s.token = Some(token);
            s.cfg.email = email;
            s.cfg.save();
            s.last_sync = None;
            KICK.store(true, Ordering::Relaxed);
        }
        Err(auth::Error::Cancelled) => {}
        Err(e) => {
            log(&format!("sign-in failed: {e}"));
            notify(tr("Falha no login", "Sign-in failed"), &e.to_string());
        }
    }
    post_update();
}

// ------------------------------------------------------------------ UI thread

fn status_text() -> String {
    let s = shared();
    let mut status = if s.token.is_none() {
        tr("Sem conta conectada", "Not signed in").to_string()
    } else if let Some(e) = scheduler::next(&s.events, Utc::now()) {
        let at = e.start.with_timezone(&Local).format("%H:%M");
        match Lang::current() {
            Lang::PtBr => format!("Próxima: {} às {at}", title(e)),
            Lang::En => format!("Next: {} at {at}", title(e)),
        }
    } else if s.sync_failed {
        tr("Não foi possível ler a agenda", "Could not read the calendar").to_string()
    } else {
        tr("Nenhuma reunião nas próximas 24 horas", "No meetings in the next 24 hours").to_string()
    };
    if s.token.is_some() && s.cfg.paused {
        status += tr(" (pausado)", " (paused)");
    }
    status
}

fn tray_icon() -> HICON {
    unsafe {
        let size = GetSystemMetrics(SM_CXSMICON);
        LoadImageW(GetModuleHandleW(null()), 1 as _, IMAGE_ICON, size, size, LR_DEFAULTCOLOR) as HICON
    }
}

fn menu() -> Vec<Item> {
    let status = status_text();
    let s = shared();
    let has_next = s.token.is_some() && scheduler::next(&s.events, Utc::now()).is_some();
    let account = if s.signing_in.is_some() {
        tr(
            "Aguardando o login no navegador… (clique para cancelar)",
            "Waiting for sign-in in the browser… (click to cancel)",
        )
        .to_string()
    } else if s.token.is_some() {
        format!("{} ({})", tr("Sair da conta", "Sign out"), s.cfg.email)
    } else {
        tr("Entrar com o Google", "Sign in with Google").to_string()
    };
    let langs = Lang::ALL
        .iter()
        .enumerate()
        .map(|(i, l)| Item::check(CMD_LANG + i as u32, l.name(), *l == Lang::current()))
        .collect();
    vec![
        Item::disabled(&status),
        Item::Action {
            id: CMD_OPEN_NEXT,
            text: tr("Abrir a próxima reunião agora", "Open next meeting now").into(),
            checked: false,
            enabled: has_next,
        },
        Item::Separator,
        Item::action(CMD_ACCOUNT, &account),
        Item::check(
            CMD_AUTOSTART,
            tr("Iniciar com o Windows", "Start with Windows"),
            common::autostart::is_enabled(config::APP),
        ),
        Item::check(CMD_PAUSE, tr("Pausar abertura automática", "Pause automatic opening"), s.cfg.paused),
        Item::action(CMD_FOLDER, tr("Abrir pasta de configuração", "Open configuration folder")),
        Item::Submenu { text: tr("Idioma", "Language").into(), items: langs },
        Item::Separator,
        Item::action(CMD_QUIT, tr("Sair do gmeet", "Quit gmeet")),
    ]
}

fn command(hwnd: HWND, id: u32) {
    match id {
        CMD_OPEN_NEXT => {
            let e = {
                let mut s = shared();
                let e = scheduler::next(&s.events, Utc::now()).cloned();
                if let Some(e) = &e {
                    s.sched.mark_opened(e);
                }
                e
            };
            if let Some(e) = e {
                std::thread::spawn(move || open_meeting(&e));
            }
        }
        CMD_ACCOUNT => {
            let (signing, signed_in) = {
                let s = shared();
                (s.signing_in.clone(), s.token.is_some())
            };
            match (signing, signed_in) {
                (Some(cancel), _) => cancel.store(true, Ordering::Relaxed),
                (None, true) => {
                    sign_out();
                    post_update();
                }
                (None, false) => {
                    std::thread::spawn(sign_in);
                }
            }
        }
        CMD_AUTOSTART => {
            let on = common::autostart::is_enabled(config::APP);
            if let Err(e) = common::autostart::set(config::APP, !on, "") {
                log(&format!("cannot change the startup setting: {e}"));
                notify(tr("Não foi possível alterar a inicialização", "Could not change the startup setting"), &e);
            }
        }
        CMD_PAUSE => {
            let mut s = shared();
            s.cfg.paused = !s.cfg.paused;
            s.cfg.save();
            drop(s);
            post_update();
        }
        CMD_FOLDER => {
            open_default(&common::paths::app_dir(config::APP).to_string_lossy());
        }
        CMD_QUIT => unsafe {
            DestroyWindow(hwnd);
        },
        id if id >= CMD_LANG && ((id - CMD_LANG) as usize) < Lang::ALL.len() => {
            let lang = Lang::ALL[(id - CMD_LANG) as usize];
            lang.set();
            let mut s = shared();
            s.cfg.language = lang;
            s.cfg.save();
            drop(s);
            post_update();
        }
        _ => {}
    }
}

unsafe fn run() {
    unsafe {
        let instance = GetModuleHandleW(null());
        let class = wide("my-tools.gmeet");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: null_mut(),
            hCursor: null_mut(),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&wc);
        let title = wide("gmeet");
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return;
        }
        HWND_MAIN.store(hwnd as usize, Ordering::Relaxed);
        TASKBAR_CREATED.store(tray::taskbar_created_message(), Ordering::Relaxed);
        add_tray(hwnd);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        Tray::new(hwnd).remove();
        log("gmeet stopped");
    }
}

fn tooltip() -> String {
    let text = format!("gmeet\n{}", status_text());
    let mut w: Vec<u16> = text.encode_utf16().collect();
    w.truncate(tray::TIP_MAX);
    String::from_utf16_lossy(&w)
}

fn add_tray(hwnd: HWND) {
    if !Tray::new(hwnd).add(tray_icon(), &tooltip()) {
        // Right after logon the taskbar may not exist yet.
        unsafe { SetTimer(hwnd, TIMER_TRAY, 2000, None) };
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_UPDATE => {
                let notices = std::mem::take(&mut shared().notices);
                let t = Tray::new(hwnd);
                for (title, body) in notices {
                    t.notify(&title, &body);
                }
                t.update(None, Some(&tooltip()));
                0
            }
            WM_TRAY => {
                match (lparam as u32) & 0xFFFF {
                    WM_LBUTTONUP | WM_RBUTTONUP | WM_CONTEXTMENU => {
                        let items = menu();
                        let id = tray::popup(hwnd, &items);
                        command(hwnd, id);
                    }
                    _ => {}
                }
                0
            }
            WM_TIMER if wparam == TIMER_TRAY => {
                KillTimer(hwnd, TIMER_TRAY);
                add_tray(hwnd);
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            m if m != 0 && m == TASKBAR_CREATED.load(Ordering::Relaxed) => {
                add_tray(hwnd);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}
