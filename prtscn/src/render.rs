//! Primitivas de desenho sobre tiny-skia.
//!
//! Atenção: os pixmaps do programa guardam bytes em BGRA (ordem do GDI).
//! Por isso `Cor::paint` entrega ao tiny-skia a cor com R e B trocados.

use tiny_skia::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Cor {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
    pub const fn hex(v: u32) -> Self {
        Self::rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
    }
    pub fn com_alfa(self, a: u8) -> Self {
        Self { a, ..self }
    }
    /// Byte 0 do pixel no pixmap (azul).
    pub fn canal0(&self) -> u8 {
        self.b
    }
    /// Byte 2 do pixel no pixmap (vermelho).
    pub fn canal2(&self) -> u8 {
        self.r
    }
    pub fn skia(&self) -> Color {
        Color::from_rgba8(self.b, self.g, self.r, self.a)
    }
    pub fn paint(&self) -> Paint<'static> {
        let mut p = Paint::default();
        p.set_color(self.skia());
        p.anti_alias = true;
        p
    }
    /// Luminância aproximada, para escolher texto claro ou escuro por cima.
    pub fn clara(&self) -> bool {
        (self.r as u32 * 299 + self.g as u32 * 587 + self.b as u32 * 114) / 1000 > 160
    }
}

pub fn traco(largura: f32) -> Stroke {
    Stroke { width: largura, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() }
}

pub fn retangulo_arredondado(x: f32, y: f32, w: f32, h: f32, raio: f32) -> Option<Path> {
    let (x, w) = if w < 0.0 { (x + w, -w) } else { (x, w) };
    let (y, h) = if h < 0.0 { (y + h, -h) } else { (y, h) };
    if w < 0.5 || h < 0.5 {
        return None;
    }
    let r = raio.min(w / 2.0).min(h / 2.0).max(0.0);
    if r < 0.01 {
        return Some(PathBuilder::from_rect(Rect::from_xywh(x, y, w, h)?));
    }
    // Constante para aproximar quarto de círculo com cúbica.
    let k = 0.552_284_8 * r;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

pub fn preencher(px: &mut Pixmap, path: &Path, cor: Cor, clip: Option<&Mask>) {
    px.fill_path(path, &cor.paint(), FillRule::Winding, Transform::identity(), clip);
}

pub fn contornar(px: &mut Pixmap, path: &Path, cor: Cor, largura: f32, clip: Option<&Mask>) {
    px.stroke_path(path, &cor.paint(), &traco(largura), Transform::identity(), clip);
}

pub fn rr_preenchido(px: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, cor: Cor) {
    if let Some(p) = retangulo_arredondado(x, y, w, h, r) {
        preencher(px, &p, cor, None);
    }
}

pub fn rr_contorno(px: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, cor: Cor, lw: f32) {
    if let Some(p) = retangulo_arredondado(x, y, w, h, r) {
        contornar(px, &p, cor, lw, None);
    }
}

/// Sombra suave aproximada com camadas concêntricas.
pub fn sombra(px: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, tamanho: f32, alfa: u8) {
    let passos = 6;
    for i in 0..passos {
        let t = (passos - i) as f32 / passos as f32;
        let e = tamanho * t;
        let a = (alfa as f32 * (1.0 - t) / passos as f32 * 2.2) as u8;
        rr_preenchido(px, x - e, y - e + tamanho * 0.35, w + 2.0 * e, h + 2.0 * e, r + e, Cor::rgba(15, 23, 42, a));
    }
}

pub fn circulo(cx: f32, cy: f32, r: f32) -> Option<Path> {
    PathBuilder::from_circle(cx, cy, r)
}

pub fn oval(cx: f32, cy: f32, rx: f32, ry: f32) -> Option<Path> {
    PathBuilder::from_oval(Rect::from_xywh(cx - rx, cy - ry, rx * 2.0, ry * 2.0)?)
}

/// Adiciona um arco de elipse (ângulos em radianos, sentido horário na tela).
pub fn arco(pb: &mut PathBuilder, cx: f32, cy: f32, rx: f32, ry: f32, ini: f32, fim: f32, mover: bool) {
    let n = 32;
    for i in 0..=n {
        let a = ini + (fim - ini) * i as f32 / n as f32;
        let (x, y) = (cx + rx * a.cos(), cy + ry * a.sin());
        if i == 0 && mover {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
}

pub fn linha(px: &mut Pixmap, x0: f32, y0: f32, x1: f32, y1: f32, cor: Cor, lw: f32, clip: Option<&Mask>) {
    let mut pb = PathBuilder::new();
    pb.move_to(x0, y0);
    pb.line_to(x1, y1);
    if let Some(p) = pb.finish() {
        contornar(px, &p, cor, lw, clip);
    }
}

/// Seta: haste com ponta triangular preenchida.
pub fn seta(px: &mut Pixmap, x0: f32, y0: f32, x1: f32, y1: f32, cor: Cor, lw: f32, clip: Option<&Mask>) {
    let (dx, dy) = (x1 - x0, y1 - y0);
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1.0 {
        return;
    }
    let (ux, uy) = (dx / len, dy / len);
    let cabeca = (lw * 3.2 + 8.0).min(len * 0.6);
    let meia = cabeca * 0.55;
    let (bx, by) = (x1 - ux * cabeca, y1 - uy * cabeca);
    linha(px, x0, y0, x1 - ux * cabeca * 0.6, y1 - uy * cabeca * 0.6, cor, lw, clip);
    let mut pb = PathBuilder::new();
    pb.move_to(x1, y1);
    pb.line_to(bx - uy * meia, by + ux * meia);
    pb.line_to(bx + uy * meia, by - ux * meia);
    pb.close();
    if let Some(p) = pb.finish() {
        preencher(px, &p, cor, clip);
        // Cantos levemente arredondados na ponta.
        px.stroke_path(
            &p,
            &cor.paint(),
            &Stroke { width: lw.min(4.0) * 0.6, line_join: LineJoin::Round, ..Stroke::default() },
            Transform::identity(),
            clip,
        );
    }
}

/// Polilinha suavizada (traço do lápis).
pub fn caminho_suave(pontos: &[(f32, f32)]) -> Option<Path> {
    let mut pb = PathBuilder::new();
    match pontos.len() {
        0 => return None,
        1 => {
            let (x, y) = pontos[0];
            pb.move_to(x, y);
            pb.line_to(x + 0.01, y + 0.01);
        }
        _ => {
            pb.move_to(pontos[0].0, pontos[0].1);
            for w in pontos.windows(2).skip(1) {
                let (a, b) = (w[0], w[1]);
                pb.quad_to(a.0, a.1, (a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
            }
            let ult = pontos[pontos.len() - 1];
            pb.line_to(ult.0, ult.1);
        }
    }
    pb.finish()
}

/// Máscara retangular, usada para limitar o desenho à área selecionada.
pub fn mascara_retangulo(w: u32, h: u32, x: f32, y: f32, rw: f32, rh: f32) -> Option<Mask> {
    let mut m = Mask::new(w, h)?;
    let r = Rect::from_xywh(x, y, rw.max(1.0), rh.max(1.0))?;
    m.fill_path(&PathBuilder::from_rect(r), FillRule::Winding, false, Transform::identity());
    Some(m)
}
