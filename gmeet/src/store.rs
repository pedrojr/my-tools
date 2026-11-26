//! Keeps the OAuth token in the Windows Credential Manager, never in a file.

use std::ptr::null_mut;

use common::wide;
use windows_sys::Win32::Security::Credentials::*;

use crate::auth::Token;

const TARGET: &str = "my-tools/gmeet/oauth-token";

pub fn save(token: &Token) -> Result<(), String> {
    let blob = serde_json::to_vec(token).map_err(|e| e.to_string())?;
    let target = wide(TARGET);
    let user = wide("oauth-token");
    let mut cred: CREDENTIALW = unsafe { std::mem::zeroed() };
    cred.Type = CRED_TYPE_GENERIC;
    cred.TargetName = target.as_ptr() as *mut u16;
    cred.UserName = user.as_ptr() as *mut u16;
    cred.CredentialBlobSize = blob.len() as u32;
    cred.CredentialBlob = blob.as_ptr() as *mut u8;
    cred.Persist = CRED_PERSIST_LOCAL_MACHINE;
    if unsafe { CredWriteW(&cred, 0) } != 0 { Ok(()) } else { Err(std::io::Error::last_os_error().to_string()) }
}

pub fn load() -> Option<Token> {
    let target = wide(TARGET);
    let mut p: *mut CREDENTIALW = null_mut();
    unsafe {
        if CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut p) == 0 || p.is_null() {
            return None;
        }
        let c = &*p;
        let blob = std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize).to_vec();
        CredFree(p as _);
        serde_json::from_slice(&blob).ok()
    }
}

pub fn delete() {
    let target = wide(TARGET);
    unsafe { CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) };
}
