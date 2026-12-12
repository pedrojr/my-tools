//! Ícone na bandeja do sistema e menu.

use std::ptr::null_mut;
use std::sync::atomic::{AtomicPtr, Ordering};

use tiny_skia::Pixmap;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use common::{tr, Lang};

use crate::config::Config;
use crate::render::{self, Cor};
use crate::win::wide;

pub const WM_TRAY: u32 = WM_APP + 10;

pub const CMD_CAPTURAR: usize = 1;
pub const CMD_TELA_INTEIRA: usize = 2;
pub const CMD_ABRIR_PASTA: usize = 3;
pub const CMD_ESCOLHER_PASTA: usize = 4;
pub const CMD_CONFIG: usize = 5;
pub const CMD_INICIAR_WINDOWS: usize = 6;
pub const CMD_SAIR: usize = 7;
pub const CMD_BARRA_FIXA: usize = 8;
pub const CMD_FUNDO_CINZA: usize = 9;
pub const CMD_IDIOMA_PT: usize = 20;
pub const CMD_IDIOMA_EN: usize = 21;

static JANELA: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(null_mut());

fn dados_icone(janela: HWND) -> NOTIFYICONDATAW {
    let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = janela;
    nid.uID = 1;
    nid
}

fn copiar_wide(dst: &mut [u16], s: &str) {
    let w: Vec<u16> = s.encode_utf16().collect();
    let n = w.len().min(dst.len() - 1);
    dst[..n].copy_from_slice(&w[..n]);
    dst[n] = 0;
}

static ICONE: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(null_mut());

/// Coloca o ícone na bandeja. Retorna `false` se o Explorer ainda não
/// aceitou o ícone (acontece logo após o logon); quem chama tenta de novo.
pub fn criar(janela: HWND) -> bool {
    JANELA.store(janela, Ordering::SeqCst);
    let mut nid = dados_icone(janela);
    nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    nid.uCallbackMessage = WM_TRAY;
    // Reaproveita o ícone quando o Explorer reinicia (TaskbarCreated).
    let mut icone = ICONE.load(Ordering::SeqCst);
    if icone.is_null() {
        icone = criar_icone(32);
        ICONE.store(icone, Ordering::SeqCst);
    }
    nid.hIcon = icone;
    copiar_wide(&mut nid.szTip, dica());
    unsafe { Shell_NotifyIconW(NIM_ADD, &nid) != 0 || Shell_NotifyIconW(NIM_MODIFY, &nid) != 0 }
}

/// Texto ao passar o mouse sobre o ícone.
fn dica() -> &'static str {
    tr(
        "prtscn: PrtScn seleciona área, Ctrl+PrtScn tela inteira",
        "prtscn: PrtScn selects an area, Ctrl+PrtScn the full screen",
    )
}

/// Atualiza a dica do ícone depois de trocar o idioma.
pub fn atualizar_dica() {
    let j = JANELA.load(Ordering::SeqCst);
    if j.is_null() {
        return;
    }
    let mut nid = dados_icone(j);
    nid.uFlags = NIF_TIP;
    copiar_wide(&mut nid.szTip, dica());
    unsafe {
        Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

pub fn remover() {
    let j = JANELA.load(Ordering::SeqCst);
    if j.is_null() {
        return;
    }
    let nid = dados_icone(j);
    unsafe {
        Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

/// Notificação curta na bandeja (respeita `notificar_ao_salvar`).
pub fn notificar(cfg: &Config, texto: &str) {
    if !cfg.notificar_ao_salvar {
        return;
    }
    let j = JANELA.load(Ordering::SeqCst);
    if j.is_null() {
        return;
    }
    let mut nid = dados_icone(j);
    nid.uFlags = NIF_INFO;
    copiar_wide(&mut nid.szInfoTitle, "prtscn");
    copiar_wide(&mut nid.szInfo, texto);
    nid.dwInfoFlags = NIIF_INFO | NIIF_NOSOUND;
    unsafe {
        Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

pub fn mostrar_menu(janela: HWND) {
    unsafe {
        let menu = CreatePopupMenu();
        let item = |id: usize, texto: &str, marcado: bool| {
            let t = wide(texto);
            let flags = MF_STRING | if marcado { MF_CHECKED } else { MF_UNCHECKED };
            AppendMenuW(menu, flags, id, t.as_ptr());
        };
        item(CMD_CAPTURAR, tr("Capturar área\tPrtScn", "Capture area\tPrtScn"), false);
        item(CMD_TELA_INTEIRA, tr("Capturar tela inteira\tCtrl+PrtScn", "Capture full screen\tCtrl+PrtScn"), false);
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        item(CMD_ABRIR_PASTA, tr("Abrir pasta dos prints", "Open screenshots folder"), false);
        item(CMD_ESCOLHER_PASTA, tr("Escolher pasta padrão…", "Choose default folder…"), false);
        let cfg = Config::carregar();
        item(CMD_BARRA_FIXA, tr("Barra de ferramentas fixa", "Pinned toolbar"), cfg.barra_fixa);
        item(CMD_FUNDO_CINZA, tr("Fundo cinza na seleção", "Gray background in selection"), cfg.fundo_cinza());
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        item(CMD_CONFIG, tr("Abrir arquivo de configuração", "Open configuration file"), false);
        item(CMD_INICIAR_WINDOWS, tr("Iniciar com o Windows", "Start with Windows"), crate::inicio::ligado());
        let idiomas = CreatePopupMenu();
        for (id, lang) in [(CMD_IDIOMA_PT, Lang::PtBr), (CMD_IDIOMA_EN, Lang::En)] {
            let t = wide(lang.name());
            let flags = MF_STRING | if Lang::current() == lang { MF_CHECKED } else { MF_UNCHECKED };
            AppendMenuW(idiomas, flags, id, t.as_ptr());
        }
        let t = wide(tr("Idioma", "Language"));
        AppendMenuW(menu, MF_STRING | MF_POPUP, idiomas as usize, t.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        item(CMD_SAIR, tr("Sair", "Quit"), false);

        common::tray::allow_dark_menus();
        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        SetForegroundWindow(janela);
        TrackPopupMenu(menu, TPM_RIGHTBUTTON | TPM_BOTTOMALIGN, pt.x, pt.y, 0, janela, std::ptr::null());
        PostMessageW(janela, WM_NULL, 0, 0);
        DestroyMenu(menu);
    }
}

/// Desenha o ícone do programa (moldura de seleção com cantos) e cria um HICON.
pub fn criar_icone(tam: u32) -> HICON {
    let Some(mut px) = Pixmap::new(tam, tam) else { return null_mut() };
    let t = tam as f32;
    render::rr_preenchido(&mut px, 0.0, 0.0, t, t, t * 0.24, Cor::hex(0x4F46E5));
    let m = t * 0.24;
    let c = t * 0.2;
    let lw = t * 0.09;
    let branco = Cor::rgb(255, 255, 255);
    for (x, y, dx, dy) in [(m, m, 1.0, 1.0), (t - m, m, -1.0, 1.0), (m, t - m, 1.0, -1.0), (t - m, t - m, -1.0, -1.0)] {
        render::linha(&mut px, x, y, x + dx * c, y, branco, lw, None);
        render::linha(&mut px, x, y, x, y + dy * c, branco, lw, None);
    }
    if let Some(p) = render::circulo(t / 2.0, t / 2.0, t * 0.09) {
        render::preencher(&mut px, &p, branco, None);
    }

    unsafe {
        // O pixmap já está em BGRA pré-multiplicado, que é o que o ícone espera.
        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = tam as i32;
        bmi.bmiHeader.biHeight = -(tam as i32);
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;
        let mut bits: *mut core::ffi::c_void = null_mut();
        let hdc = GetDC(null_mut());
        let cor = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        ReleaseDC(null_mut(), hdc);
        if cor.is_null() {
            return null_mut();
        }
        std::ptr::copy_nonoverlapping(px.data().as_ptr(), bits as *mut u8, px.data().len());
        let mascara = CreateBitmap(tam as i32, tam as i32, 1, 1, std::ptr::null());
        let info = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mascara, hbmColor: cor };
        let icone = CreateIconIndirect(&info);
        DeleteObject(cor);
        DeleteObject(mascara);
        icone
    }
}
