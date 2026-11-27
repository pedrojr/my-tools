//! "Start with Windows" through `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.

use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::*;

use crate::wide;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// Tells whether `name` is registered to start with Windows.
pub fn is_enabled(name: &str) -> bool {
    let key = wide(RUN_KEY);
    let value = wide(name);
    let mut size = 0u32;
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut size,
        )
    };
    r == ERROR_SUCCESS
}

/// Registers (or removes) the current executable, started with `args`.
pub fn set(name: &str, on: bool, args: &str) -> Result<(), String> {
    let key = wide(RUN_KEY);
    let value = wide(name);
    unsafe {
        let mut hkey: HKEY = std::ptr::null_mut();
        let r = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            0,
            std::ptr::null(),
            0,
            KEY_SET_VALUE,
            std::ptr::null(),
            &mut hkey,
            std::ptr::null_mut(),
        );
        if r != ERROR_SUCCESS {
            return Err(format!("RegCreateKeyExW: {r}"));
        }
        let r = if on {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let mut cmd = format!("\"{}\"", exe.display());
            if !args.is_empty() {
                cmd.push(' ');
                cmd.push_str(args);
            }
            let data = wide(&cmd);
            RegSetValueExW(hkey, value.as_ptr(), 0, REG_SZ, data.as_ptr().cast(), (data.len() * 2) as u32)
        } else {
            match RegDeleteValueW(hkey, value.as_ptr()) {
                2 => ERROR_SUCCESS, // ERROR_FILE_NOT_FOUND: already off
                r => r,
            }
        };
        RegCloseKey(hkey);
        if r == ERROR_SUCCESS { Ok(()) } else { Err(format!("registry error {r}")) }
    }
}
