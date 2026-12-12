//! claude-use: a small round widget with the Claude usage limits.
//!
//! The outer ring is the current session (5 hours), the inner ring is the
//! week. The full details are in the tooltip of the tray icon.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod render;
mod usage;

use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::sync::Mutex;

use chrono::{DateTime, Local, Utc};
use common::tray::{self, Item, Tray, WM_TRAY};
use common::{Lang, tr, wide};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use config::{Config, Pos};
use render::{Fonts, View};
use usage::{Fetched, Usage, UsageError};

const REFRESH_MS: u32 = 5 * 60 * 1000;
const TICK_MS: u32 = 30 * 1000;
/// Sooner retry while offline (for example right after waking from sleep).
const RETRY_MS: u32 = 60 * 1000;

const TIMER_REFRESH: usize = 1;
const TIMER_TICK: usize = 2;
const TIMER_RETRY: usize = 3;
const TIMER_TRAY: usize = 4;

/// Posted by the fetch thread when a result is waiting in `FETCHED`.
const WM_FETCHED: u32 = WM_APP + 2;

const CMD_REFRESH: u32 = 1;
const CMD_CLICK_THROUGH: u32 = 2;
const CMD_TOGGLE: u32 = 3;
const CMD_RESET_POS: u32 = 4;
const CMD_AUTOSTART: u32 = 5;
const CMD_CONFIG: u32 = 6;
const CMD_QUIT: u32 = 7;
const CMD_LANG: u32 = 10;

/// Margin from the screen edge for the default position, at 100 % scaling.
const MARGIN: i32 = 16;

static FETCHED: Mutex<Option<Fetched>> = Mutex::new(None);

struct App {
    hwnd: HWND,
    tray: Tray,
    tray_icon: HICON,
    tray_added: bool,
    cfg: Config,
    fonts: Fonts,
    plan: String,
    usage: Option<Usage>,
    error: Option<UsageError>,
    last_update: Option<DateTime<Local>>,
    refreshing: bool,
    visible: bool,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Runs `f` on the app state. Windows sends some messages synchronously from
/// inside other calls (SetWindowPos, ShowWindow...), so a nested call finds the
/// state busy and is skipped instead of panicking.
fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok()?.as_mut().map(f))
}

/// `TaskbarCreated` message id, broadcast when Explorer restarts.
static TASKBAR_CREATED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn main() {
    let cfg = Config::load();
    cfg.language.set();

    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--print") => return print_usage(),
        Some("--autostart") => {
            let on = match args.get(1).map(String::as_str) {
                Some("on") => true,
                Some("off") => false,
                _ => std::process::exit(2),
            };
            let code = if common::autostart::set(config::APP, on, "").is_ok() { 0 } else { 1 };
            std::process::exit(code);
        }
        _ => {}
    }

    let Some(_guard) = common::instance::acquire(config::APP) else { return };
    let Some(fonts) = Fonts::load() else {
        message(tr(
            "Não encontrei as fontes do sistema (Segoe UI ou Arial).",
            "Could not find the system fonts (Segoe UI or Arial).",
        ));
        return;
    };
    unsafe { run(cfg, fonts) };
}

/// Prints the usage to the terminal (handy for testing without the UI).
fn print_usage() {
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    let f = usage::fetch();
    match f.usage {
        Err(e) => {
            println!("{} {e}", tr("erro:", "error:"));
            std::process::exit(1);
        }
        Ok(u) => {
            println!("{} {}", tr("plano:", "plan:"), usage::plan_label(&f.plan));
            let now = Utc::now();
            for (name, l) in [
                (tr("sessão", "session"), &u.five_hour),
                (tr("semana", "week"), &u.seven_day),
                ("opus", &u.seven_day_opus),
                ("sonnet", &u.seven_day_sonnet),
            ] {
                if let Some(l) = l {
                    let reset = usage::reset_text(l.reset_time(), now).unwrap_or_default();
                    println!("{name:<8} {:>4.0}%  {reset}", l.utilization);
                }
            }
        }
    }
}

fn message(text: &str) {
    let t = wide(text);
    let title = wide("claude-use");
    unsafe { MessageBoxW(null_mut(), t.as_ptr(), title.as_ptr(), MB_ICONERROR | MB_OK) };
}

unsafe fn run(cfg: Config, fonts: Fonts) {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance = GetModuleHandleW(null());
        let class = wide("my-tools.claude-use");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS,
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: LoadIconW(instance, 1 as _),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&wc);
        let title = wide("claude-use");
        let mut ex = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        if cfg.click_through {
            ex |= WS_EX_TRANSPARENT;
        }
        let hwnd = CreateWindowExW(
            ex,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            message("CreateWindowExW failed");
            return;
        }

        TASKBAR_CREATED.store(tray::taskbar_created_message(), std::sync::atomic::Ordering::Relaxed);
        APP.with(|a| {
            *a.borrow_mut() = Some(App {
                hwnd,
                tray: Tray::new(hwnd),
                tray_icon: null_mut(),
                tray_added: false,
                cfg,
                fonts,
                plan: String::new(),
                usage: None,
                error: None,
                last_update: None,
                refreshing: false,
                visible: true,
            })
        });

        with_app(|a| {
            a.update_tray();
            a.paint();
        });
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetTimer(hwnd, TIMER_REFRESH, REFRESH_MS, None);
        SetTimer(hwnd, TIMER_TICK, TICK_MS, None);
        refresh();

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        with_app(|a| a.tray.remove());
    }
}

/// Fetches the usage on a worker thread; the result comes back as `WM_FETCHED`.
fn refresh() {
    let Some(hwnd) = with_app(|a| {
        if a.refreshing {
            return None;
        }
        a.refreshing = true;
        a.update_tray();
        Some(a.hwnd as usize)
    })
    .flatten() else {
        return;
    };
    std::thread::spawn(move || {
        // A panic in the fetch still ends the refresh, or the widget would
        // stay on "Refreshing..." and never try again.
        let f = std::panic::catch_unwind(usage::fetch)
            .unwrap_or_else(|_| usage::Fetched { plan: String::new(), usage: Err(usage::UsageError::BadReply) });
        *FETCHED.lock().unwrap_or_else(|e| e.into_inner()) = Some(f);
        unsafe { PostMessageW(hwnd as HWND, WM_FETCHED, 0, 0) };
    });
}

impl App {
    fn view(&self) -> View {
        let u = self.usage.as_ref();
        View {
            session: u.and_then(|u| u.five_hour.as_ref()).map(|l| l.utilization),
            weekly: u.and_then(|u| u.seven_day.as_ref()).map(|l| l.utilization),
            error: self.error.is_some(),
        }
    }

    fn scale(&self) -> f32 {
        let dpi = unsafe { GetDpiForWindow(self.hwnd) };
        if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 }
    }

    /// Where the widget goes: the saved spot kept inside its monitor, or the
    /// right edge of the primary monitor, vertically centered.
    fn position(&self, side: i32) -> (i32, i32) {
        unsafe {
            let mut mi: MONITORINFO = std::mem::zeroed();
            mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            match self.cfg.position {
                Some(p) => {
                    let want = RECT { left: p.x, top: p.y, right: p.x + side, bottom: p.y + side };
                    GetMonitorInfoW(MonitorFromRect(&want, MONITOR_DEFAULTTONEAREST), &mut mi);
                    let w = mi.rcWork;
                    (p.x.clamp(w.left, (w.right - side).max(w.left)), p.y.clamp(w.top, (w.bottom - side).max(w.top)))
                }
                None => {
                    GetMonitorInfoW(MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY), &mut mi);
                    let w = mi.rcWork;
                    let margin = (MARGIN as f32 * self.scale()) as i32;
                    (w.right - side - margin, w.top + (w.bottom - w.top - side) / 2)
                }
            }
        }
    }

    /// Renders the widget and hands the pixels to the layered window.
    fn paint(&self) {
        let side = (self.cfg.size as f32 * self.scale()).round() as u32;
        let Some(px) = render::widget(&self.fonts, side, &self.view()) else { return };
        let (x, y) = self.position(side as i32);
        unsafe { present(self.hwnd, &px, x, y) };
    }

    fn tooltip(&self) -> String {
        let mut head = tr("Uso do Claude", "Claude usage").to_string();
        let plan = usage::plan_label(&self.plan);
        if !plan.is_empty() {
            head += &format!(" · {plan}");
        }
        if let Some(t) = self.last_update {
            head += &format!(" · {}", t.format("%H:%M"));
        }
        let mut lines = vec![head];
        if self.refreshing {
            lines.push(tr("Atualizando…", "Refreshing…").into());
        } else if let Some(e) = self.error {
            lines.push(format!("⚠ {e}"));
        }
        let now = Utc::now();
        let line = |name: &str, l: &usage::Limit| {
            let mut s = format!("{name}: {:.0}%", l.utilization);
            if let Some(r) = usage::reset_text(l.reset_time(), now) {
                s += &format!(" · {r}");
            }
            s
        };
        if let Some(u) = &self.usage {
            if let Some(l) = &u.five_hour {
                lines.push(line(tr("Sessão", "Session"), l));
            }
            if let Some(l) = &u.seven_day {
                lines.push(line(tr("Semana", "Week"), l));
            }
            let models: Vec<String> = [("Opus", &u.seven_day_opus), ("Sonnet", &u.seven_day_sonnet)]
                .into_iter()
                .filter_map(|(n, l)| l.as_ref().map(|l| format!("{n}: {:.0}%", l.utilization)))
                .collect();
            if !models.is_empty() {
                lines.push(models.join(" · "));
            }
        } else if !self.refreshing && self.error.is_none() {
            lines.push(tr("Carregando…", "Loading…").into());
        }
        let text = lines.join("\n");
        // The tray shows at most 127 characters.
        let mut out: Vec<u16> = text.encode_utf16().collect();
        out.truncate(tray::TIP_MAX);
        String::from_utf16_lossy(&out)
    }

    /// Redraws the tray icon (two small rings) and its tooltip.
    fn update_tray(&mut self) {
        let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16) as u32 * 2;
        let icon = render::tray_icon(size, &self.view())
            .map(|px| tray::icon_from_rgba(px.width(), px.height(), px.data()))
            .unwrap_or(null_mut());
        let tip = self.tooltip();
        if self.tray_added {
            self.tray.update(Some(icon), Some(&tip));
        } else {
            self.tray_added = self.tray.add(icon, &tip);
            if !self.tray_added {
                // Right after logon the taskbar may not exist yet.
                unsafe { SetTimer(self.hwnd, TIMER_TRAY, 2000, None) };
            }
        }
        if !self.tray_icon.is_null() {
            unsafe { DestroyIcon(self.tray_icon) };
        }
        self.tray_icon = icon;
    }

    fn apply_click_through(&self) {
        unsafe {
            let mut ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE) as u32;
            if self.cfg.click_through {
                ex |= WS_EX_TRANSPARENT;
            } else {
                ex &= !WS_EX_TRANSPARENT;
            }
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, ex as isize);
        }
    }

    fn show_result(&mut self, f: Fetched) {
        self.refreshing = false;
        self.plan = f.plan;
        unsafe { KillTimer(self.hwnd, TIMER_RETRY) };
        match f.usage {
            Ok(u) => {
                self.usage = Some(u);
                self.error = None;
                self.last_update = Some(Local::now());
            }
            Err(e) => {
                if e == UsageError::Offline {
                    unsafe { SetTimer(self.hwnd, TIMER_RETRY, RETRY_MS, None) };
                }
                self.error = Some(e);
            }
        }
        self.update_tray();
        self.paint();
    }

    /// A limit whose reset time passed after the last update is stale: fetch
    /// the new values now instead of waiting for the next scheduled refresh.
    fn reset_passed(&self) -> bool {
        let (Some(u), Some(last)) = (&self.usage, self.last_update) else { return false };
        let now = Utc::now();
        [&u.five_hour, &u.seven_day, &u.seven_day_opus, &u.seven_day_sonnet]
            .into_iter()
            .flatten()
            .filter_map(|l| l.reset_time())
            .any(|t| t > last.with_timezone(&Utc) && t <= now)
    }

    fn menu(&self) -> Vec<Item> {
        let langs = Lang::ALL
            .iter()
            .enumerate()
            .map(|(i, l)| Item::check(CMD_LANG + i as u32, l.name(), *l == Lang::current()))
            .collect();
        vec![
            Item::action(CMD_REFRESH, tr("Atualizar agora", "Refresh now")),
            Item::check(
                CMD_CLICK_THROUGH,
                tr("Ignorar cliques (atravessar)", "Click-through (ignore clicks)"),
                self.cfg.click_through,
            ),
            Item::action(CMD_TOGGLE, if self.visible { tr("Ocultar", "Hide") } else { tr("Mostrar", "Show") }),
            Item::action(CMD_RESET_POS, tr("Restaurar posição", "Reset position")),
            Item::check(
                CMD_AUTOSTART,
                tr("Iniciar com o Windows", "Start with Windows"),
                common::autostart::is_enabled(config::APP),
            ),
            Item::action(CMD_CONFIG, tr("Abrir arquivo de configuração", "Open configuration file")),
            Item::Submenu { text: tr("Idioma", "Language").into(), items: langs },
            Item::Separator,
            Item::action(CMD_QUIT, tr("Sair", "Quit")),
        ]
    }
}

/// Copies the pixmap (premultiplied RGBA) into a DIB and updates the layered window.
unsafe fn present(hwnd: HWND, px: &tiny_skia::Pixmap, x: i32, y: i32) {
    unsafe {
        let (w, h) = (px.width() as i32, px.height() as i32);
        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = w;
        bmi.bmiHeader.biHeight = -h;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;
        let screen = GetDC(null_mut());
        let mem = CreateCompatibleDC(screen);
        let mut bits: *mut core::ffi::c_void = null_mut();
        let dib = CreateDIBSection(mem, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if !dib.is_null() {
            let dst = std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize);
            for (d, s) in dst.as_chunks_mut::<4>().0.iter_mut().zip(px.data().as_chunks::<4>().0) {
                d[0] = s[2];
                d[1] = s[1];
                d[2] = s[0];
                d[3] = s[3];
            }
            let old = SelectObject(mem, dib);
            let pos = POINT { x, y };
            let size = SIZE { cx: w, cy: h };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            UpdateLayeredWindow(hwnd, screen, &pos, &size, mem, &src, 0, &blend, ULW_ALPHA);
            SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            SelectObject(mem, old);
            DeleteObject(dib);
        }
        DeleteDC(mem);
        ReleaseDC(null_mut(), screen);
    }
}

fn command(id: u32) {
    match id {
        CMD_REFRESH => refresh(),
        CMD_CLICK_THROUGH => {
            with_app(|a| {
                a.cfg.click_through = !a.cfg.click_through;
                a.apply_click_through();
                a.cfg.save();
            });
        }
        CMD_TOGGLE => {
            with_app(|a| {
                a.visible = !a.visible;
                unsafe { ShowWindow(a.hwnd, if a.visible { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
                if a.visible {
                    a.paint();
                }
            });
        }
        CMD_RESET_POS => {
            with_app(|a| {
                a.cfg.position = None;
                a.cfg.save();
                a.paint();
            });
        }
        CMD_AUTOSTART => {
            let on = common::autostart::is_enabled(config::APP);
            if common::autostart::set(config::APP, !on, "").is_err() {
                message(tr("Não foi possível alterar o início com o Windows.", "Could not change start with Windows."));
            }
        }
        CMD_CONFIG => {
            with_app(|a| a.cfg.save());
            let path = common::paths::config_file(config::APP);
            let (verb, file) = (wide("open"), wide(&path.to_string_lossy()));
            unsafe {
                windows_sys::Win32::UI::Shell::ShellExecuteW(
                    null_mut(),
                    verb.as_ptr(),
                    file.as_ptr(),
                    null(),
                    null(),
                    SW_SHOWNORMAL,
                );
            }
        }
        CMD_QUIT => {
            with_app(|a| unsafe { DestroyWindow(a.hwnd) });
        }
        id if id >= CMD_LANG && ((id - CMD_LANG) as usize) < Lang::ALL.len() => {
            let lang = Lang::ALL[(id - CMD_LANG) as usize];
            lang.set();
            with_app(|a| {
                a.cfg.language = lang;
                a.cfg.save();
                a.update_tray();
                a.paint();
            });
        }
        _ => {}
    }
}

fn show_menu(hwnd: HWND) {
    // The menu runs a modal loop that dispatches messages to wndproc, so the
    // app state must not stay borrowed while it is open.
    let Some(items) = with_app(|a| a.menu()) else { return };
    let id = tray::popup(hwnd, &items);
    command(id);
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_FETCHED => {
                if let Some(f) = FETCHED.lock().unwrap_or_else(|e| e.into_inner()).take() {
                    with_app(|a| a.show_result(f));
                }
                0
            }
            WM_TIMER => {
                match wparam {
                    TIMER_REFRESH => refresh(),
                    TIMER_RETRY => {
                        KillTimer(hwnd, TIMER_RETRY);
                        refresh();
                    }
                    TIMER_TICK => {
                        // Keeps the countdown in the tooltip current.
                        let stale = with_app(|a| {
                            a.update_tray();
                            a.error.is_none() && a.reset_passed()
                        });
                        if stale == Some(true) {
                            refresh();
                        }
                    }
                    TIMER_TRAY => {
                        KillTimer(hwnd, TIMER_TRAY);
                        with_app(|a| a.update_tray());
                    }
                    _ => {}
                }
                0
            }
            WM_TRAY => {
                match (lparam as u32) & 0xFFFF {
                    WM_LBUTTONUP | WM_RBUTTONUP | WM_CONTEXTMENU => show_menu(hwnd),
                    _ => {}
                }
                0
            }
            // The whole widget is a handle to drag it around.
            WM_NCHITTEST => HTCAPTION as LRESULT,
            WM_NCRBUTTONUP => {
                show_menu(hwnd);
                0
            }
            WM_NCLBUTTONDBLCLK => {
                refresh();
                0
            }
            WM_EXITSIZEMOVE => {
                let mut r: RECT = std::mem::zeroed();
                GetWindowRect(hwnd, &mut r);
                with_app(|a| {
                    a.cfg.position = Some(Pos { x: r.left, y: r.top });
                    a.paint(); // keeps it inside the monitor
                    let mut r: RECT = std::mem::zeroed();
                    GetWindowRect(hwnd, &mut r);
                    a.cfg.position = Some(Pos { x: r.left, y: r.top });
                    a.cfg.save();
                });
                0
            }
            WM_DPICHANGED | WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
                with_app(|a| a.paint());
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            m if m != 0 && m == TASKBAR_CREATED.load(std::sync::atomic::Ordering::Relaxed) => {
                // Explorer restarted: the tray icon has to be added again.
                with_app(|a| {
                    a.tray_added = false;
                    a.update_tray();
                });
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}
