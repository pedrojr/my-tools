//! Gravação em PNG, área de transferência e diálogos de arquivo/pasta.

use std::path::{Path, PathBuf};

use tiny_skia::Pixmap;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::{BITMAPINFOHEADER, BI_RGB};
use windows_sys::Win32::System::Com::*;
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::Memory::*;
use windows_sys::Win32::System::Ole::CF_DIB;
use windows_sys::Win32::UI::Controls::Dialogs::*;
use windows_sys::Win32::UI::Shell::*;

use crate::win::{from_wide, wide};

/// Recorta um pedaço do pixmap (BGRA).
pub fn recortar(px: &Pixmap, x: i32, y: i32, w: i32, h: i32) -> Option<Pixmap> {
    let (pw, ph) = (px.width() as i32, px.height() as i32);
    let (x0, y0) = (x.clamp(0, pw), y.clamp(0, ph));
    let (x1, y1) = ((x + w).clamp(0, pw), (y + h).clamp(0, ph));
    let (x, y, w, h) = (x0, y0, x1 - x0, y1 - y0);
    if w <= 0 || h <= 0 {
        return None;
    }
    let mut out = Pixmap::new(w as u32, h as u32)?;
    let src = px.data();
    let dst = out.data_mut();
    let ls = px.width() as usize * 4;
    let ld = w as usize * 4;
    for row in 0..h as usize {
        let o = (y as usize + row) * ls + x as usize * 4;
        dst[row * ld..row * ld + ld].copy_from_slice(&src[o..o + ld]);
    }
    Some(out)
}

pub fn gravar_png(px: &Pixmap, caminho: &Path) -> Result<(), String> {
    if let Some(pai) = caminho.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(pai).map_err(|e| {
            format!(
                "{} {}: {e}",
                common::tr("Não foi possível criar a pasta", "Could not create the folder"),
                pai.display()
            )
        })?;
    }
    let arquivo = std::fs::File::create(caminho).map_err(|e| {
        format!("{} {}: {e}", common::tr("Não foi possível criar", "Could not create"), caminho.display())
    })?;
    let resultado = (|| {
        let mut enc = png::Encoder::new(std::io::BufWriter::new(arquivo), px.width(), px.height());
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        let mut w = enc.write_header()?;
        w.write_image_data(&crate::capture::bgra_para_rgba(px))?;
        w.finish()
    })();
    resultado.map_err(|e| {
        // Não deixa um PNG pela metade na pasta (disco cheio, por exemplo).
        let _ = std::fs::remove_file(caminho);
        format!("{} {}: {e}", common::tr("Falha ao gravar", "Could not write"), caminho.display())
    })
}

/// Nome de arquivo livre na pasta, baseado em data e hora.
pub fn proximo_nome(pasta: &Path, prefixo: &str) -> PathBuf {
    let base = format!("{prefixo}_{}", crate::win::carimbo_de_tempo());
    let mut caminho = pasta.join(format!("{base}.png"));
    let mut n = 2;
    while caminho.exists() {
        caminho = pasta.join(format!("{base}_{n}.png"));
        n += 1;
    }
    caminho
}

/// Copia a imagem como CF_DIB.
pub fn copiar_para_area_de_transferencia(janela: HWND, px: &Pixmap) -> bool {
    unsafe {
        let (w, h) = (px.width() as i32, px.height() as i32);
        let cab = std::mem::size_of::<BITMAPINFOHEADER>();
        let tamanho = cab + (w * h * 4) as usize;
        let mem = GlobalAlloc(GMEM_MOVEABLE, tamanho);
        if mem.is_null() {
            return false;
        }
        let ptr = GlobalLock(mem) as *mut u8;
        if ptr.is_null() {
            GlobalFree(mem);
            return false;
        }
        let mut bih: BITMAPINFOHEADER = std::mem::zeroed();
        bih.biSize = cab as u32;
        bih.biWidth = w;
        bih.biHeight = h; // DIB de baixo para cima
        bih.biPlanes = 1;
        bih.biBitCount = 32;
        bih.biCompression = BI_RGB;
        bih.biSizeImage = (w * h * 4) as u32;
        std::ptr::copy_nonoverlapping(&bih as *const _ as *const u8, ptr, cab);
        let dados = px.data();
        let linha = w as usize * 4;
        for row in 0..h as usize {
            let src = &dados[(h as usize - 1 - row) * linha..][..linha];
            let dst = ptr.add(cab + row * linha);
            std::ptr::copy_nonoverlapping(src.as_ptr(), dst, linha);
            // alfa opaco
            for i in 0..w as usize {
                *dst.add(i * 4 + 3) = 255;
            }
        }
        GlobalUnlock(mem);
        // Outro programa pode estar com a área de transferência aberta.
        let mut aberta = false;
        for _ in 0..5 {
            if OpenClipboard(janela) != 0 {
                aberta = true;
                break;
            }
            windows_sys::Win32::System::Threading::Sleep(15);
        }
        if !aberta {
            GlobalFree(mem);
            return false;
        }
        EmptyClipboard();
        let ok = !SetClipboardData(CF_DIB as u32, mem).is_null();
        CloseClipboard();
        if !ok {
            GlobalFree(mem);
        }
        ok
    }
}

/// Diálogo "Salvar como". Retorna o caminho escolhido.
pub fn dialogo_salvar_como(dono: HWND, pasta_inicial: &Path, nome: &str) -> Option<PathBuf> {
    let mut buf = [0u16; 1024];
    let nome_w = wide(nome);
    let n = nome_w.len().min(buf.len() - 1);
    buf[..n].copy_from_slice(&nome_w[..n]);
    let filtro: Vec<u16> =
        common::tr("Imagem PNG (*.png)\0*.png\0\0", "PNG image (*.png)\0*.png\0\0").encode_utf16().collect();
    let pasta = wide(pasta_inicial);
    let titulo = wide(common::tr("Salvar print em…", "Save screenshot to…"));
    let ext = wide("png");
    unsafe {
        let mut ofn: OPENFILENAMEW = std::mem::zeroed();
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.hwndOwner = dono;
        ofn.lpstrFilter = filtro.as_ptr();
        ofn.lpstrFile = buf.as_mut_ptr();
        ofn.nMaxFile = buf.len() as u32;
        ofn.lpstrInitialDir = pasta.as_ptr();
        ofn.lpstrTitle = titulo.as_ptr();
        ofn.lpstrDefExt = ext.as_ptr();
        ofn.Flags = OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;
        if GetSaveFileNameW(&mut ofn) == 0 {
            return None;
        }
    }
    Some(PathBuf::from(from_wide(&buf)))
}

/// Diálogo para escolher a pasta padrão.
pub fn dialogo_pasta(dono: HWND, titulo: &str) -> Option<PathBuf> {
    let titulo = wide(titulo);
    // O COM (STA) é inicializado uma vez no `main`.
    unsafe {
        let mut bi: BROWSEINFOW = std::mem::zeroed();
        bi.hwndOwner = dono;
        bi.lpszTitle = titulo.as_ptr();
        bi.ulFlags = BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE;
        let pidl = SHBrowseForFolderW(&bi);
        if pidl.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let ok = SHGetPathFromIDListW(pidl, buf.as_mut_ptr()) != 0;
        CoTaskMemFree(pidl as _);
        ok.then(|| PathBuf::from(from_wide(&buf)))
    }
}
