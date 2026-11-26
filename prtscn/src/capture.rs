//! Captura da tela via GDI (BitBlt) e informações dos monitores.

use std::ptr::null_mut;

use tiny_skia::Pixmap;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Retângulo em pixels físicos, coordenadas da área de trabalho virtual.
#[derive(Clone, Copy, Debug)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct Monitor {
    pub area: Area,
    /// Fator de escala do monitor (DPI / 96).
    pub escala: f32,
}

/// Monitor onde o cursor do mouse está agora.
pub fn monitor_ativo() -> Monitor {
    unsafe {
        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(hmon, &mut info);
        let r = info.rcMonitor;
        let (mut dx, mut dy) = (96u32, 96u32);
        if GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) != 0 {
            dx = 96;
        }
        Monitor {
            area: Area { x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top },
            escala: dx as f32 / 96.0,
        }
    }
}

/// Área que cobre todos os monitores.
pub fn area_virtual() -> Area {
    unsafe {
        Area {
            x: GetSystemMetrics(SM_XVIRTUALSCREEN),
            y: GetSystemMetrics(SM_YVIRTUALSCREEN),
            w: GetSystemMetrics(SM_CXVIRTUALSCREEN),
            h: GetSystemMetrics(SM_CYVIRTUALSCREEN),
        }
    }
}

/// Copia os pixels da área para um `Pixmap`.
///
/// Os bytes ficam na ordem BGRA (a mesma do GDI). O resto do programa
/// trata o pixmap como BGRA e troca R e B nas cores que desenha, o que
/// evita converter a imagem inteira a cada quadro.
pub fn capturar(area: Area) -> Option<Pixmap> {
    unsafe {
        let tela = GetDC(null_mut());
        if tela.is_null() {
            return None;
        }
        let mem = CreateCompatibleDC(tela);
        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = area.w;
        bmi.bmiHeader.biHeight = -area.h; // de cima para baixo
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;
        let mut bits: *mut core::ffi::c_void = null_mut();
        let dib = CreateDIBSection(mem, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if dib.is_null() || bits.is_null() {
            DeleteDC(mem);
            ReleaseDC(null_mut(), tela);
            return None;
        }
        let antigo = SelectObject(mem, dib);
        BitBlt(mem, 0, 0, area.w, area.h, tela, area.x, area.y, SRCCOPY | CAPTUREBLT);
        GdiFlush();

        let n = (area.w * area.h * 4) as usize;
        let origem = std::slice::from_raw_parts(bits as *const u8, n);
        let mut dados = origem.to_vec();
        // O BitBlt deixa o alfa zerado; a imagem é opaca.
        for px in dados.as_chunks_mut::<4>().0 {
            px[3] = 255;
        }

        SelectObject(mem, antigo);
        DeleteObject(dib);
        DeleteDC(mem);
        ReleaseDC(null_mut(), tela);

        Pixmap::from_vec(dados, tiny_skia::IntSize::from_wh(area.w as u32, area.h as u32)?)
    }
}

/// Converte um pixmap BGRA opaco para RGBA (para gravar PNG).
pub fn bgra_para_rgba(px: &Pixmap) -> Vec<u8> {
    let mut v = px.data().to_vec();
    for p in v.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
        p[3] = 255;
    }
    v
}

#[allow(dead_code)]
pub fn rect_de(area: Area) -> RECT {
    RECT { left: area.x, top: area.y, right: area.x + area.w, bottom: area.y + area.h }
}
