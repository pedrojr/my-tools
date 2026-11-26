//! Single-instance guard based on a named mutex.

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows_sys::Win32::System::Threading::CreateMutexW;

use crate::wide;

/// Holds the mutex while the app runs. Dropping it releases the name.
pub struct Guard(HANDLE);

impl Drop for Guard {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

/// Returns `None` when another instance already holds `name`.
pub fn acquire(name: &str) -> Option<Guard> {
    let n = wide(&format!("Local\\my-tools.{name}"));
    unsafe {
        let h = CreateMutexW(std::ptr::null(), 1, n.as_ptr());
        if h.is_null() {
            return None;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(h);
            return None;
        }
        Some(Guard(h))
    }
}
