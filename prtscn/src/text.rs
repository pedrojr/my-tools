//! Renderização de texto com fontdue usando a fonte Segoe UI do sistema.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use fontdue::{Font, FontSettings, Metrics};
use tiny_skia::{Pixmap, PremultipliedColorU8};

use crate::render::Cor;

pub struct Fontes {
    pub normal: Font,
    pub negrito: Font,
    cache: RefCell<HashMap<(bool, char, u32), (Metrics, Rc<[u8]>)>>,
}

fn carregar(nomes: &[&str]) -> Option<Font> {
    let dir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    for nome in nomes {
        if let Ok(bytes) = std::fs::read(format!("{dir}\\Fonts\\{nome}")) {
            if let Ok(f) = Font::from_bytes(bytes, FontSettings::default()) {
                return Some(f);
            }
        }
    }
    None
}

impl Fontes {
    pub fn novas() -> Option<Self> {
        let normal = carregar(&["segoeui.ttf", "arial.ttf", "tahoma.ttf"])?;
        let negrito = carregar(&["segoeuisb.ttf", "segoeuib.ttf", "arialbd.ttf"])
            .or_else(|| carregar(&["segoeui.ttf", "arial.ttf"]))?;
        Some(Self { normal, negrito, cache: RefCell::new(HashMap::new()) })
    }

    fn fonte(&self, negrito: bool) -> &Font {
        if negrito {
            &self.negrito
        } else {
            &self.normal
        }
    }

    fn glifo(&self, negrito: bool, c: char, tamanho: f32) -> (Metrics, Rc<[u8]>) {
        let chave = (negrito, c, (tamanho * 4.0).round() as u32);
        if let Some(g) = self.cache.borrow().get(&chave) {
            return g.clone();
        }
        let (m, bmp) = self.fonte(negrito).rasterize(c, tamanho);
        let g = (m, Rc::<[u8]>::from(bmp));
        let mut cache = self.cache.borrow_mut();
        if cache.len() > 4000 {
            cache.clear();
        }
        cache.insert(chave, g.clone());
        g
    }

    /// Altura de uma linha.
    pub fn altura_linha(&self, tamanho: f32) -> f32 {
        self.fonte(false)
            .horizontal_line_metrics(tamanho)
            .map(|m| m.new_line_size)
            .unwrap_or(tamanho * 1.3)
    }

    fn ascendente(&self, negrito: bool, tamanho: f32) -> f32 {
        self.fonte(negrito)
            .horizontal_line_metrics(tamanho)
            .map(|m| m.ascent)
            .unwrap_or(tamanho)
    }

    /// Largura de uma linha de texto (sem quebras).
    pub fn largura(&self, texto: &str, tamanho: f32, negrito: bool) -> f32 {
        texto
            .chars()
            .map(|c| self.fonte(negrito).metrics(c, tamanho).advance_width)
            .sum()
    }

    /// Largura e altura de um texto com várias linhas.
    pub fn medir(&self, texto: &str, tamanho: f32, negrito: bool) -> (f32, f32) {
        let linhas: Vec<&str> = texto.split('\n').collect();
        let w = linhas
            .iter()
            .map(|l| self.largura(l, tamanho, negrito))
            .fold(0.0, f32::max);
        (w, linhas.len() as f32 * self.altura_linha(tamanho))
    }

    /// Desenha texto (pode ter `\n`). `(x, y)` é o canto superior esquerdo.
    /// O recorte opcional limita onde os pixels são escritos.
    pub fn desenhar(
        &self,
        px: &mut Pixmap,
        texto: &str,
        x: f32,
        y: f32,
        tamanho: f32,
        cor: Cor,
        negrito: bool,
        recorte: Option<(i32, i32, i32, i32)>,
    ) {
        let asc = self.ascendente(negrito, tamanho);
        let lh = self.altura_linha(tamanho);
        let (pw, ph) = (px.width() as i32, px.height() as i32);
        let (rx0, ry0, rx1, ry1) = recorte.unwrap_or((0, 0, pw, ph));
        let (rx0, ry0, rx1, ry1) = (rx0.max(0), ry0.max(0), rx1.min(pw), ry1.min(ph));
        let largura = pw as usize;
        let dados = px.pixels_mut();
        for (i, linha) in texto.split('\n').enumerate() {
            let base = y + asc + i as f32 * lh;
            let mut cx = x;
            for c in linha.chars() {
                let (m, bmp) = self.glifo(negrito, c, tamanho);
                let gx = (cx + m.xmin as f32).round() as i32;
                let gy = (base - m.height as f32 - m.ymin as f32).round() as i32;
                for row in 0..m.height as i32 {
                    let py = gy + row;
                    if py < ry0 || py >= ry1 {
                        continue;
                    }
                    for col in 0..m.width as i32 {
                        let pxx = gx + col;
                        if pxx < rx0 || pxx >= rx1 {
                            continue;
                        }
                        let cobertura = bmp[(row * m.width as i32 + col) as usize];
                        if cobertura == 0 {
                            continue;
                        }
                        let idx = py as usize * largura + pxx as usize;
                        dados[idx] = misturar(dados[idx], cor, cobertura);
                    }
                }
                cx += m.advance_width;
            }
        }
    }
}

/// Mistura "source over" de uma cor com cobertura sobre um pixel pré-multiplicado.
/// A cor já está na ordem do pixmap (BGRA).
fn misturar(dst: PremultipliedColorU8, cor: Cor, cobertura: u8) -> PremultipliedColorU8 {
    let a = (cor.a as u32 * cobertura as u32) / 255;
    let inv = 255 - a;
    let c = |s: u8, d: u8| ((s as u32 * a + d as u32 * inv) / 255) as u8;
    let out_a = (a + dst.alpha() as u32 * inv / 255) as u8;
    let r = c(cor.canal0(), dst.red()).min(out_a);
    let g = c(cor.g, dst.green()).min(out_a);
    let b = c(cor.canal2(), dst.blue()).min(out_a);
    PremultipliedColorU8::from_rgba(r, g, b, out_a).unwrap_or(dst)
}
