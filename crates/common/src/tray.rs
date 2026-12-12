//! Notification-area (system tray) icon and popup menu, on plain Win32.

// Window and icon handles are opaque values passed to Win32, never dereferenced here.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::wide;

/// Message the tray icon sends to its window. `lparam` holds the mouse message.
pub const WM_TRAY: u32 = WM_APP + 1;

/// Longest tooltip Windows shows, in UTF-16 units (without the NUL).
pub const TIP_MAX: usize = 127;

pub struct Tray {
    hwnd: HWND,
}

fn copy_wide(dst: &mut [u16], s: &str) {
    let w: Vec<u16> = s.encode_utf16().collect();
    let n = w.len().min(dst.len() - 1);
    dst[..n].copy_from_slice(&w[..n]);
    dst[n] = 0;
}

impl Tray {
    pub fn new(hwnd: HWND) -> Self {
        Self { hwnd }
    }

    fn data(&self) -> NOTIFYICONDATAW {
        let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = self.hwnd;
        nid.uID = 1;
        nid
    }

    /// Shows the icon. Returns `false` while Explorer is not ready yet (right
    /// after logon); call it again later, or on `TaskbarCreated`.
    pub fn add(&self, icon: HICON, tip: &str) -> bool {
        let mut nid = self.data();
        nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY;
        nid.hIcon = icon;
        copy_wide(&mut nid.szTip, tip);
        unsafe { Shell_NotifyIconW(NIM_ADD, &nid) != 0 || Shell_NotifyIconW(NIM_MODIFY, &nid) != 0 }
    }

    /// Changes the icon and/or the tooltip.
    pub fn update(&self, icon: Option<HICON>, tip: Option<&str>) {
        let mut nid = self.data();
        if let Some(i) = icon {
            nid.uFlags |= NIF_ICON;
            nid.hIcon = i;
        }
        if let Some(t) = tip {
            nid.uFlags |= NIF_TIP;
            copy_wide(&mut nid.szTip, t);
        }
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &nid) };
    }

    /// Shows a notification (a toast on Windows 10 and 11).
    pub fn notify(&self, title: &str, text: &str) {
        let mut nid = self.data();
        nid.uFlags = NIF_INFO;
        copy_wide(&mut nid.szInfoTitle, title);
        copy_wide(&mut nid.szInfo, text);
        nid.dwInfoFlags = NIIF_INFO;
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &nid) };
    }

    pub fn remove(&self) {
        let nid = self.data();
        unsafe { Shell_NotifyIconW(NIM_DELETE, &nid) };
    }
}

/// Message Explorer broadcasts when the taskbar is recreated; the icon must be added again.
pub fn taskbar_created_message() -> u32 {
    unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) }
}

/// An entry of the tray menu.
pub enum Item {
    Action { id: u32, text: String, checked: bool, enabled: bool },
    Separator,
    Submenu { text: String, items: Vec<Item> },
}

impl Item {
    pub fn action(id: u32, text: &str) -> Item {
        Item::Action { id, text: text.into(), checked: false, enabled: true }
    }
    pub fn check(id: u32, text: &str, checked: bool) -> Item {
        Item::Action { id, text: text.into(), checked, enabled: true }
    }
    pub fn disabled(text: &str) -> Item {
        Item::Action { id: 0, text: text.into(), checked: false, enabled: false }
    }
}

unsafe fn build(items: &[Item]) -> HMENU {
    unsafe {
        let menu = CreatePopupMenu();
        for item in items {
            match item {
                Item::Action { id, text, checked, enabled } => {
                    let t = wide(text);
                    let mut flags = MF_STRING;
                    if *checked {
                        flags |= MF_CHECKED;
                    }
                    if !*enabled {
                        flags |= MF_GRAYED;
                    }
                    AppendMenuW(menu, flags, *id as usize, t.as_ptr());
                }
                Item::Separator => {
                    AppendMenuW(menu, MF_SEPARATOR, 0, null());
                }
                Item::Submenu { text, items } => {
                    let t = wide(text);
                    let sub = build(items);
                    AppendMenuW(menu, MF_STRING | MF_POPUP, sub as usize, t.as_ptr());
                }
            }
        }
        menu
    }
}

/// Opens the menu at the mouse cursor and returns the chosen id (0 = none).
/// Lets the popup menus of this process follow the Windows dark mode, like
/// Explorer's. Windows has no public API for this: `SetPreferredAppMode`
/// (ordinal 135 of uxtheme.dll, Windows 10 1903 and later) is what Notepad++,
/// Windows Terminal and others call. Without it the menus stay light. Safe to
/// call more than once; it does nothing where the function is missing.
pub fn allow_dark_menus() {
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| unsafe {
        let lib = LoadLibraryW(wide("uxtheme.dll").as_ptr());
        if lib.is_null() {
            return;
        }
        // PreferredAppMode::AllowDark: dark when Windows uses the dark app mode.
        const ALLOW_DARK: i32 = 1;
        if let Some(f) = GetProcAddress(lib, 135 as _) {
            let set: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(f);
            set(ALLOW_DARK);
        }
        // FlushMenuThemes: applies the mode to menus already themed.
        if let Some(f) = GetProcAddress(lib, 136 as _) {
            let flush: unsafe extern "system" fn() = std::mem::transmute(f);
            flush();
        }
    });
}

pub fn popup(hwnd: HWND, items: &[Item]) -> u32 {
    allow_dark_menus();
    unsafe {
        let menu = build(items);
        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        let id = TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_RETURNCMD | TPM_NONOTIFY,
            pt.x,
            pt.y,
            0,
            hwnd,
            null(),
        );
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu); // also destroys the submenus
        id as u32
    }
}

/// Builds an icon from premultiplied RGBA pixels (the `tiny-skia` layout).
pub fn icon_from_rgba(width: u32, height: u32, rgba: &[u8]) -> HICON {
    unsafe {
        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = width as i32;
        bmi.bmiHeader.biHeight = -(height as i32);
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;
        let mut bits: *mut core::ffi::c_void = null_mut();
        let hdc = GetDC(null_mut());
        let color = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        ReleaseDC(null_mut(), hdc);
        if color.is_null() {
            return null_mut();
        }
        let dst = std::slice::from_raw_parts_mut(bits as *mut u8, (width * height * 4) as usize);
        for (d, s) in dst.as_chunks_mut::<4>().0.iter_mut().zip(rgba.as_chunks::<4>().0) {
            d[0] = s[2];
            d[1] = s[1];
            d[2] = s[0];
            d[3] = s[3];
        }
        let mask = CreateBitmap(width as i32, height as i32, 1, 1, null());
        let info = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color };
        let icon = CreateIconIndirect(&info);
        DeleteObject(color);
        DeleteObject(mask);
        icon
    }
}
