//! Funções auxiliares pequenas sobre a API Win32.

use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;

use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Converte para UTF-16 terminado em zero.
pub fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain(std::iter::once(0)).collect()
}

pub fn from_wide(buf: &[u16]) -> String {
    let fim = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    OsString::from_wide(&buf[..fim]).to_string_lossy().into_owned()
}

/// Pasta "Imagens" do usuário (respeita redirecionamento, ex.: OneDrive).
pub fn known_folder_pictures() -> Option<PathBuf> {
    known_folder(&FOLDERID_Pictures)
}

/// Pasta "Imagens\Screenshots", a mesma que o Windows usa para Win + PrtScn.
pub fn known_folder_screenshots() -> Option<PathBuf> {
    known_folder(&FOLDERID_Screenshots)
}

fn known_folder(id: &windows_sys::core::GUID) -> Option<PathBuf> {
    unsafe {
        let mut p: windows_sys::core::PWSTR = null_mut();
        // KF_FLAG_DONT_VERIFY (0x4000): devolve o caminho mesmo se a pasta ainda não existir.
        let hr = SHGetKnownFolderPath(id, 0x4000, null_mut(), &mut p);
        if hr != 0 || p.is_null() {
            return None;
        }
        let mut len = 0;
        while *p.add(len) != 0 {
            len += 1;
        }
        let s = OsString::from_wide(std::slice::from_raw_parts(p, len));
        CoTaskMemFree(p as _);
        Some(PathBuf::from(s))
    }
}

pub fn mensagem(texto: &str, erro: bool) {
    mensagem_com_dono(null_mut(), texto, erro);
}

pub fn mensagem_com_dono(dono: windows_sys::Win32::Foundation::HWND, texto: &str, erro: bool) {
    let t = wide(texto);
    let titulo = wide("prtscn");
    let flags = if erro { MB_ICONERROR } else { MB_ICONINFORMATION };
    unsafe {
        MessageBoxW(dono, t.as_ptr(), titulo.as_ptr(), flags | MB_OK | MB_TOPMOST);
    }
}

/// Abre um arquivo ou pasta com o programa associado.
pub fn abrir(caminho: &Path) {
    let verbo = wide("open");
    let alvo = wide(caminho);
    unsafe {
        ShellExecuteW(
            null_mut(),
            verbo.as_ptr(),
            alvo.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}

/// Data e hora local no formato usado no nome dos arquivos.
pub fn carimbo_de_tempo() -> String {
    unsafe {
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        let t: windows_sys::Win32::Foundation::SYSTEMTIME = t;
        format!(
            "{:04}-{:02}-{:02}_{:02}-{:02}-{:02}",
            t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
        )
    }
}

#[inline]
pub fn loword(v: usize) -> i32 {
    (v & 0xFFFF) as u16 as i16 as i32
}

#[inline]
pub fn hiword(v: usize) -> i32 {
    ((v >> 16) & 0xFFFF) as u16 as i16 as i32
}

/// Texto Unicode da área de transferência, se houver.
pub fn texto_da_area_de_transferencia() -> Option<String> {
    use windows_sys::Win32::System::DataExchange::*;
    use windows_sys::Win32::System::Memory::*;
    use windows_sys::Win32::System::Ole::CF_UNICODETEXT;
    unsafe {
        if OpenClipboard(null_mut()) == 0 {
            return None;
        }
        let h = GetClipboardData(CF_UNICODETEXT as u32);
        let mut out = None;
        if !h.is_null() {
            let p = GlobalLock(h) as *const u16;
            if !p.is_null() {
                let mut len = 0;
                while *p.add(len) != 0 {
                    len += 1;
                }
                out = Some(String::from_utf16_lossy(std::slice::from_raw_parts(p, len)));
                GlobalUnlock(h);
            }
        }
        CloseClipboard();
        out
    }
}
