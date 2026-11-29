//! Windows Disk Cleanup handlers.
//!
//! `cleanmgr.exe` lists the subkeys of
//! `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\VolumeCaches`,
//! creates the COM object named by each one and talks to it through
//! `IEmptyVolumeCache` / `IEmptyVolumeCache2`: `InitializeEx`, then
//! `GetSpaceUsed` to measure and `Purge` to clean. wclear does the same, so
//! it removes exactly what Disk Cleanup removes, with Windows' own logic.

use std::sync::Mutex;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use common::tr;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CLSIDFromString, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::Registry::{
    HKEY, HKEY_LOCAL_MACHINE, KEY_ALL_ACCESS, KEY_READ, KEY_WOW64_64KEY, REG_SAM_FLAGS, RegCloseKey, RegOpenKeyExW,
};
use windows::Win32::UI::LegacyWindowsEnvironmentFeatures::{
    EMPTY_VOLUME_CACHE_FLAGS, EVCF_ENABLEBYDEFAULT, IEmptyVolumeCache, IEmptyVolumeCache2, IEmptyVolumeCacheCallBack,
    IEmptyVolumeCacheCallBack_Impl,
};
use windows::core::{GUID, HSTRING, Interface, PCWSTR, PWSTR, implement};

use crate::registry::Key;
use crate::task::{Ctx, Event, Group, Info, Outcome, Task};

const ROOT: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\VolumeCaches";

/// Handlers left out on purpose.
const SKIP: &[&str] = &[
    // Your Downloads folder: personal files, never cleaned by wclear.
    "DownloadsFolder",
];

/// Disk Cleanup handlers registered on this machine.
pub fn handlers() -> Vec<HandlerTask> {
    let Some(root) = Key::open(HKEY_LOCAL_MACHINE, ROOT, KEY_READ) else { return vec![] };
    let mut out = Vec::new();
    for name in root.subkeys() {
        if SKIP.iter().any(|s| s.eq_ignore_ascii_case(&name)) {
            continue;
        }
        let Some(sub) = root.child(&name, KEY_READ) else { continue };
        let Some(clsid) = sub.string("").and_then(|s| unsafe { CLSIDFromString(&HSTRING::from(s)).ok() }) else {
            continue;
        };
        let label = sub.string("Display").map(|d| crate::registry::indirect(&d)).unwrap_or_else(|| name.clone());
        let id = format!("windows.{}", name.to_lowercase().replace(' ', "-"));
        let mut info = Info::new(&id, Group::Windows, &label, "", false);
        // The real default comes from the handler; this one holds until then.
        info.default_on = DEFAULT_ON.iter().any(|d| d.eq_ignore_ascii_case(&name));
        out.push(HandlerTask { info, key: name, clsid, handler: None, used: 0 });
    }
    out
}

/// Handlers Disk Cleanup checks by default on a clean Windows install,
/// used until the handler reports its own default.
const DEFAULT_ON: &[&str] = &[
    "Downloaded Program Files",
    "Internet Cache Files",
    "Thumbnail Cache",
    "Temporary Files",
    "Delivery Optimization Files",
    "D3D Shader Cache",
    "Windows Error Reporting Files",
];

pub struct HandlerTask {
    info: Info,
    key: String,
    clsid: GUID,
    handler: Option<IEmptyVolumeCache>,
    used: u64,
}

impl HandlerTask {
    fn start(&mut self, ctx: &mut Ctx) -> windows::core::Result<()> {
        let volume = volume();
        let path = format!(r"{ROOT}\{}", self.key);
        // Some handlers save settings in their key and need write access.
        let key = open_raw(&path, KEY_ALL_ACCESS).or_else(|| open_raw(&path, KEY_READ)).ok_or_else(access_denied)?;
        let result = unsafe { self.init(key.0, &volume, ctx) };
        unsafe {
            let _ = RegCloseKey(key.0);
        }
        result
    }

    unsafe fn init(&mut self, key: HKEY, volume: &str, ctx: &mut Ctx) -> windows::core::Result<()> {
        let handler: IEmptyVolumeCache = unsafe { CoCreateInstance(&self.clsid, None, CLSCTX_INPROC_SERVER)? };
        let mut display = PWSTR::null();
        let mut description = PWSTR::null();
        let mut button = PWSTR::null();
        let mut flags = EMPTY_VOLUME_CACHE_FLAGS(0);
        let volume = HSTRING::from(volume);
        let name = HSTRING::from(self.key.as_str());
        unsafe {
            match handler.cast::<IEmptyVolumeCache2>() {
                Ok(h2) => {
                    h2.InitializeEx(key, &volume, &name, &mut display, &mut description, &mut button, &mut flags)?
                }
                Err(_) => handler.Initialize(key, &volume, &mut display, &mut description, &mut flags)?,
            }
        }
        let display = take(display);
        let description = take(description);
        take(button);
        if !display.is_empty() {
            self.info.label = display;
        }
        self.info.detail = description;
        self.info.default_on = flags.0 & EVCF_ENABLEBYDEFAULT.0 != 0 || self.info.default_on;
        ctx.rename(&self.info.label, &self.info.detail, Some(self.info.default_on));
        self.handler = Some(handler);
        Ok(())
    }
}

impl Task for HandlerTask {
    fn info(&self) -> &Info {
        &self.info
    }

    fn scan(&mut self, ctx: &mut Ctx) {
        ctx.label = self.info.label.clone();
        if let Err(e) = self.start(ctx) {
            report(ctx, &e);
            return;
        }
        let Some(handler) = &self.handler else { return };
        let cb: IEmptyVolumeCacheCallBack = Callback::new(ctx.tx.clone(), ctx.idx, None).into();
        let mut used = 0u64;
        match unsafe { handler.GetSpaceUsed(&mut used, &cb) } {
            Ok(()) => {
                self.used = used;
                ctx.found(used, 0);
            }
            Err(e) => report(ctx, &e),
        }
    }

    fn clean(&mut self, ctx: &mut Ctx) -> Outcome {
        let Some(handler) = self.handler.take() else { return Outcome::default() };
        let progress = Some((ctx.base, ctx.total, ctx.line("")));
        let callback = Callback::new(ctx.tx.clone(), ctx.idx, progress);
        let shared = callback.freed.clone();
        let cb: IEmptyVolumeCacheCallBack = callback.into();
        let result = unsafe { handler.Purge(self.used, &cb) };
        let reported = *shared.lock().unwrap_or_else(|e| e.into_inner());
        unsafe {
            let _ = handler.Deactivate();
        }
        match result {
            Ok(()) => Outcome { bytes: if reported > 0 { reported } else { self.used }, count: 0, failed: 0 },
            Err(e) => {
                report(ctx, &e);
                Outcome { bytes: reported, count: 0, failed: 1 }
            }
        }
    }
}

impl Drop for HandlerTask {
    fn drop(&mut self) {
        if let Some(h) = self.handler.take() {
            unsafe {
                let _ = h.Deactivate();
            }
        }
    }
}

/// Receives progress from a handler.
#[implement(IEmptyVolumeCacheCallBack)]
struct Callback {
    tx: Sender<Event>,
    idx: usize,
    /// While cleaning: bytes done before this item, total and label.
    purge: Option<(u64, u64, String)>,
    freed: std::sync::Arc<Mutex<u64>>,
    last: Mutex<Instant>,
}

impl Callback {
    fn new(tx: Sender<Event>, idx: usize, purge: Option<(u64, u64, String)>) -> Self {
        Callback { tx, idx, purge, freed: Default::default(), last: Mutex::new(Instant::now()) }
    }

    fn due(&self) -> bool {
        let mut last = self.last.lock().unwrap_or_else(|e| e.into_inner());
        if last.elapsed() < Duration::from_millis(100) {
            return false;
        }
        *last = Instant::now();
        true
    }
}

impl IEmptyVolumeCacheCallBack_Impl for Callback_Impl {
    fn ScanProgress(&self, used: u64, _flags: u32, _status: &PCWSTR) -> windows::core::Result<()> {
        if self.due() {
            let _ = self.tx.send(Event::Found { idx: self.idx, bytes: used, count: 0 });
        }
        Ok(())
    }

    fn PurgeProgress(&self, freed: u64, _to_free: u64, _flags: u32, _status: &PCWSTR) -> windows::core::Result<()> {
        *self.freed.lock().unwrap_or_else(|e| e.into_inner()) = freed;
        if let Some((base, total, label)) = &self.purge
            && self.due()
        {
            let fraction = if *total == 0 { 0.0 } else { ((base + freed) as f32 / *total as f32).min(1.0) };
            let _ = self.tx.send(Event::Progress { fraction, label: label.clone() });
        }
        Ok(())
    }
}

struct RawKey(HKEY);

fn open_raw(path: &str, access: REG_SAM_FLAGS) -> Option<RawKey> {
    let mut key = HKEY::default();
    let path = HSTRING::from(path);
    let err = unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, &path, Some(0), access | KEY_WOW64_64KEY, &mut key) };
    (err == ERROR_SUCCESS).then_some(RawKey(key))
}

fn access_denied() -> windows::core::Error {
    windows::core::Error::from(windows::Win32::Foundation::E_ACCESSDENIED)
}

/// System drive with a trailing backslash, as the handlers expect.
fn volume() -> String {
    let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    format!("{}\\", drive.trim_end_matches('\\'))
}

/// Copies and frees a string returned by a handler.
fn take(p: PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    let s = unsafe { p.to_string().unwrap_or_default() };
    unsafe { CoTaskMemFree(Some(p.0 as *const _)) };
    s
}

/// Tells the user when a handler needs administrator rights. Other
/// failures leave the item empty, and the list hides it.
fn report(ctx: &Ctx, e: &windows::core::Error) {
    // E_ACCESSDENIED, and HRESULT_FROM_WIN32(ERROR_ELEVATION_REQUIRED).
    const ELEVATION_REQUIRED: i32 = 0x8007_02E4_u32 as i32;
    let code = e.code();
    if code == windows::Win32::Foundation::E_ACCESSDENIED || code.0 == ELEVATION_REQUIRED {
        ctx.note(tr("Precisa de administrador", "Needs administrator rights"));
    }
}
