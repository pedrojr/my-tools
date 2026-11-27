//! Geração de QR Codes com a crate `qrcode`.

use image::{GrayImage, Luma};
use qrcode::{Color, EcLevel, QrCode};

const QUIET_ZONE: usize = 4;

/// Matriz de módulos (true = escuro), já com a zona de silêncio em volta.
pub struct Matrix {
    pub size: usize,
    pub dark: Vec<bool>,
}

pub fn matrix(text: &str) -> Result<Matrix, String> {
    let code = QrCode::with_error_correction_level(text.as_bytes(), EcLevel::M).map_err(|e| {
        format!("{} ({e})", common::tr("texto não cabe em um QR Code", "the text does not fit in a QR code"))
    })?;
    let w = code.width();
    let colors = code.to_colors();
    let size = w + QUIET_ZONE * 2;
    let mut dark = vec![false; size * size];
    for y in 0..w {
        for x in 0..w {
            dark[(y + QUIET_ZONE) * size + x + QUIET_ZONE] = colors[y * w + x] == Color::Dark;
        }
    }
    Ok(Matrix { size, dark })
}

pub fn to_gray_image(m: &Matrix, scale: u32) -> GrayImage {
    let px = m.size as u32 * scale;
    GrayImage::from_fn(px, px, |x, y| {
        let i = (y / scale) as usize * m.size + (x / scale) as usize;
        Luma([if m.dark[i] { 0 } else { 255 }])
    })
}
