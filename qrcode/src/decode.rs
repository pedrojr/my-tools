//! Leitura de QR Codes em imagens com `rqrr`.

use image::{DynamicImage, GrayImage, Luma, imageops};

/// Procura QR Codes na imagem e devolve os textos encontrados.
/// Com `thorough`, tenta variações (escala, inversão, borda) quando a primeira passada falha.
pub fn decode(img: &DynamicImage, thorough: bool) -> Vec<String> {
    let mut gray = img.to_luma8();
    let largest = gray.width().max(gray.height());
    if largest > 2000 {
        let f = 1600.0 / largest as f32;
        gray = imageops::resize(
            &gray,
            (gray.width() as f32 * f) as u32,
            (gray.height() as f32 * f) as u32,
            imageops::FilterType::Triangle,
        );
    }

    let found = try_gray(gray.clone());
    if !found.is_empty() || !thorough {
        return found;
    }

    let mut variants = vec![with_border(&gray)];
    if gray.width().max(gray.height()) < 800 {
        variants.push(with_border(&imageops::resize(
            &gray,
            gray.width() * 2,
            gray.height() * 2,
            imageops::FilterType::CatmullRom,
        )));
    }
    let mut inverted = gray.clone();
    imageops::invert(&mut inverted);
    variants.push(with_border(&inverted));

    for v in variants {
        let found = try_gray(v);
        if !found.is_empty() {
            return found;
        }
    }
    Vec::new()
}

fn try_gray(gray: GrayImage) -> Vec<String> {
    let mut prepared = rqrr::PreparedImage::prepare(gray);
    let mut out = Vec::new();
    for grid in prepared.detect_grids() {
        if let Ok((_, content)) = grid.decode() {
            if !content.is_empty() && !out.contains(&content) {
                out.push(content);
            }
        }
    }
    out
}

/// Borda branca ajuda quando o código encosta na margem da imagem.
fn with_border(gray: &GrayImage) -> GrayImage {
    let pad = 24;
    let mut out = GrayImage::from_pixel(gray.width() + pad * 2, gray.height() + pad * 2, Luma([255]));
    imageops::replace(&mut out, gray, pad as i64, pad as i64);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_o_que_gera() {
        for text in ["https://exemplo.com.br/ç?a=1", "Olá mundo\nlinha 2", &"x".repeat(500)] {
            let img = crate::generate::to_gray_image(&crate::generate::matrix(text).unwrap(), 4);
            assert_eq!(decode(&DynamicImage::ImageLuma8(img), true), vec![text.to_string()]);
        }
    }

    #[test]
    fn imagem_sem_qr() {
        let blank = GrayImage::from_pixel(300, 300, Luma([255]));
        assert!(decode(&DynamicImage::ImageLuma8(blank), true).is_empty());
    }
}
