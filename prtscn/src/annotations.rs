//! Anotações desenhadas sobre o print.

use tiny_skia::{Mask, Pixmap};

use crate::objects::{self, Tipo};
use crate::render::{self, Cor};
use crate::text::Fontes;

#[derive(Clone, Debug)]
pub enum Anotacao {
    Lapis { pontos: Vec<(f32, f32)>, cor: Cor, espessura: f32 },
    Linha { a: (f32, f32), b: (f32, f32), cor: Cor, espessura: f32 },
    Seta { a: (f32, f32), b: (f32, f32), cor: Cor, espessura: f32 },
    Retangulo { a: (f32, f32), b: (f32, f32), cor: Cor, espessura: f32, arredondado: bool },
    Texto { pos: (f32, f32), texto: String, cor: Cor, tamanho: f32 },
    Objeto { tipo: Tipo, centro: (f32, f32), lado: f32, rotulo: String, tamanho: f32 },
}

impl Anotacao {
    pub fn desenhar(
        &self,
        px: &mut Pixmap,
        fontes: &Fontes,
        clip: Option<&Mask>,
        recorte: Option<(i32, i32, i32, i32)>,
    ) {
        match self {
            Anotacao::Lapis { pontos, cor, espessura } => {
                if let Some(p) = render::caminho_suave(pontos) {
                    render::contornar(px, &p, *cor, *espessura, clip);
                }
            }
            Anotacao::Linha { a, b, cor, espessura } => {
                render::linha(px, a.0, a.1, b.0, b.1, *cor, *espessura, clip);
            }
            Anotacao::Seta { a, b, cor, espessura } => {
                render::seta(px, a.0, a.1, b.0, b.1, *cor, *espessura, clip);
            }
            Anotacao::Retangulo { a, b, cor, espessura, arredondado } => {
                let raio = if *arredondado { 10.0 + espessura * 1.5 } else { 0.0 };
                if let Some(p) = render::retangulo_arredondado(a.0, a.1, b.0 - a.0, b.1 - a.1, raio) {
                    render::contornar(px, &p, *cor, *espessura, clip);
                }
            }
            Anotacao::Texto { pos, texto, cor, tamanho } => {
                // Contorno sutil para ler sobre qualquer fundo.
                let contorno = if cor.clara() { Cor::rgba(15, 23, 42, 150) } else { Cor::rgba(255, 255, 255, 170) };
                let d = (tamanho / 22.0).max(1.0);
                for (dx, dy) in [(-d, 0.0), (d, 0.0), (0.0, -d), (0.0, d)] {
                    fontes.desenhar(px, texto, pos.0 + dx, pos.1 + dy, *tamanho, contorno, true, recorte);
                }
                fontes.desenhar(px, texto, pos.0, pos.1, *tamanho, *cor, true, recorte);
            }
            Anotacao::Objeto { tipo, centro, lado, rotulo, tamanho } => {
                // Objetos desenham sem máscara; o recorte final é feito na composição.
                objects::desenhar(px, fontes, *tipo, centro.0, centro.1, *lado, rotulo, *tamanho, false);
            }
        }
    }

    /// Retângulo que envolve a anotação (x, y, w, h).
    pub fn limites(&self, fontes: &Fontes) -> (f32, f32, f32, f32) {
        let de_pontos = |pts: &[(f32, f32)], folga: f32| {
            let mut x0 = f32::MAX;
            let mut y0 = f32::MAX;
            let mut x1 = f32::MIN;
            let mut y1 = f32::MIN;
            for p in pts {
                x0 = x0.min(p.0);
                y0 = y0.min(p.1);
                x1 = x1.max(p.0);
                y1 = y1.max(p.1);
            }
            (x0 - folga, y0 - folga, x1 - x0 + 2.0 * folga, y1 - y0 + 2.0 * folga)
        };
        match self {
            Anotacao::Lapis { pontos, espessura, .. } => de_pontos(pontos, espessura / 2.0 + 4.0),
            Anotacao::Linha { a, b, espessura, .. } | Anotacao::Seta { a, b, espessura, .. } => {
                de_pontos(&[*a, *b], espessura * 3.0 + 6.0)
            }
            Anotacao::Retangulo { a, b, espessura, .. } => de_pontos(&[*a, *b], espessura / 2.0 + 4.0),
            Anotacao::Texto { pos, texto, tamanho, .. } => {
                let (w, h) = fontes.medir(if texto.is_empty() { " " } else { texto }, *tamanho, true);
                (pos.0 - 3.0, pos.1 - 3.0, w + 6.0, h + 6.0)
            }
            Anotacao::Objeto { centro, lado, rotulo, tamanho, .. } => {
                let mut r = (centro.0 - lado / 2.0, centro.1 - lado / 2.0, *lado, *lado);
                if !rotulo.is_empty() {
                    let (tw, th) = fontes.medir(rotulo, *tamanho, true);
                    let pad = tamanho * 0.45;
                    let bx = centro.0 - tw / 2.0 - pad;
                    let by = centro.1 + lado / 2.0 + lado * 0.1;
                    let bw = tw + 2.0 * pad;
                    let bh = th + pad * 0.8;
                    let x0 = r.0.min(bx);
                    let x1 = (r.0 + r.2).max(bx + bw);
                    r = (x0, r.1, x1 - x0, by + bh - r.1);
                }
                r
            }
        }
    }

    /// Teste de clique: o ponto está "em cima" da anotação?
    pub fn acerta(&self, fontes: &Fontes, x: f32, y: f32) -> bool {
        let tol = 6.0;
        match self {
            Anotacao::Lapis { pontos, espessura, .. } => match pontos.as_slice() {
                // Um clique sem arrastar vira um ponto: também precisa ser selecionável.
                [p] => dist_segmento((x, y), *p, *p) <= espessura / 2.0 + tol,
                _ => pontos.windows(2).any(|w| dist_segmento((x, y), w[0], w[1]) <= espessura / 2.0 + tol),
            },
            Anotacao::Linha { a, b, espessura, .. } | Anotacao::Seta { a, b, espessura, .. } => {
                dist_segmento((x, y), *a, *b) <= espessura / 2.0 + tol
            }
            Anotacao::Retangulo { a, b, espessura, .. } => {
                let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
                let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
                let t = espessura / 2.0 + tol;
                let dentro_externo = x >= x0 - t && x <= x1 + t && y >= y0 - t && y <= y1 + t;
                let dentro_interno = x > x0 + t && x < x1 - t && y > y0 + t && y < y1 - t;
                dentro_externo && !dentro_interno
            }
            Anotacao::Texto { .. } | Anotacao::Objeto { .. } => {
                let (bx, by, bw, bh) = self.limites(fontes);
                x >= bx && x <= bx + bw && y >= by && y <= by + bh
            }
        }
    }

    pub fn mover(&mut self, dx: f32, dy: f32) {
        let m = |p: &mut (f32, f32)| {
            p.0 += dx;
            p.1 += dy;
        };
        match self {
            Anotacao::Lapis { pontos, .. } => pontos.iter_mut().for_each(m),
            Anotacao::Linha { a, b, .. } | Anotacao::Seta { a, b, .. } | Anotacao::Retangulo { a, b, .. } => {
                m(a);
                m(b);
            }
            Anotacao::Texto { pos, .. } => m(pos),
            Anotacao::Objeto { centro, .. } => m(centro),
        }
    }

    /// Aumenta ou diminui texto e objetos (roda do mouse com a ferramenta Selecionar).
    pub fn escalar(&mut self, fator: f32) {
        match self {
            Anotacao::Texto { tamanho, .. } => *tamanho = (*tamanho * fator).clamp(8.0, 200.0),
            Anotacao::Objeto { lado, tamanho, .. } => {
                *lado = (*lado * fator).clamp(24.0, 400.0);
                *tamanho = (*tamanho * fator).clamp(8.0, 80.0);
            }
            Anotacao::Lapis { espessura, .. }
            | Anotacao::Linha { espessura, .. }
            | Anotacao::Seta { espessura, .. }
            | Anotacao::Retangulo { espessura, .. } => *espessura = (*espessura * fator).clamp(1.0, 40.0),
        }
    }

    /// Texto editável (rótulo do objeto ou conteúdo do texto).
    pub fn texto_mut(&mut self) -> Option<&mut String> {
        match self {
            Anotacao::Texto { texto, .. } => Some(texto),
            Anotacao::Objeto { rotulo, .. } => Some(rotulo),
            _ => None,
        }
    }
}

fn dist_segmento(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (vx, vy) = (b.0 - a.0, b.1 - a.1);
    let (wx, wy) = (p.0 - a.0, p.1 - a.1);
    let l2 = vx * vx + vy * vy;
    let t = if l2 > 0.0 { ((wx * vx + wy * vy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    let (cx, cy) = (a.0 + t * vx, a.1 + t * vy);
    ((p.0 - cx).powi(2) + (p.1 - cy).powi(2)).sqrt()
}
