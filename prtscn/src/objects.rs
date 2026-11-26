//! Objetos de system design: ícones vetoriais leves sobre um cartão branco.

use std::f32::consts::PI;

use tiny_skia::*;

use crate::render::{self, Cor};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tipo {
    Usuario,
    Navegador,
    Mobile,
    Servidor,
    BancoDeDados,
    Cache,
    Fila,
    LoadBalancer,
    ApiGateway,
    Nuvem,
    Storage,
    Funcao,
    Container,
    Cdn,
    Microsservico,
    Firewall,
    Monitoramento,
    Evento,
}

pub const TODOS: [Tipo; 18] = [
    Tipo::Usuario,
    Tipo::Navegador,
    Tipo::Mobile,
    Tipo::Cdn,
    Tipo::Firewall,
    Tipo::LoadBalancer,
    Tipo::ApiGateway,
    Tipo::Servidor,
    Tipo::Microsservico,
    Tipo::Funcao,
    Tipo::Container,
    Tipo::Nuvem,
    Tipo::BancoDeDados,
    Tipo::Cache,
    Tipo::Storage,
    Tipo::Fila,
    Tipo::Evento,
    Tipo::Monitoramento,
];

impl Tipo {
    pub fn nome(self) -> &'static str {
        match self {
            Tipo::Usuario => common::tr("Usuário", "User"),
            Tipo::Navegador => common::tr("Navegador", "Browser"),
            Tipo::Mobile => "Mobile",
            Tipo::Servidor => common::tr("Servidor", "Server"),
            Tipo::BancoDeDados => common::tr("Banco de dados", "Database"),
            Tipo::Cache => "Cache",
            Tipo::Fila => common::tr("Fila", "Queue"),
            Tipo::LoadBalancer => "Load balancer",
            Tipo::ApiGateway => "API Gateway",
            Tipo::Nuvem => common::tr("Nuvem", "Cloud"),
            Tipo::Storage => "Storage",
            Tipo::Funcao => common::tr("Função", "Function"),
            Tipo::Container => "Container",
            Tipo::Cdn => "CDN",
            Tipo::Microsservico => common::tr("Serviço", "Service"),
            Tipo::Firewall => "Firewall",
            Tipo::Monitoramento => common::tr("Monitoramento", "Monitoring"),
            Tipo::Evento => common::tr("Eventos", "Events"),
        }
    }

    /// Cor de destaque do ícone.
    pub fn cor(self) -> Cor {
        match self {
            Tipo::Usuario => Cor::hex(0x6366F1),
            Tipo::Navegador => Cor::hex(0x0EA5E9),
            Tipo::Mobile => Cor::hex(0x0EA5E9),
            Tipo::Servidor => Cor::hex(0x3B82F6),
            Tipo::BancoDeDados => Cor::hex(0x10B981),
            Tipo::Cache => Cor::hex(0xEF4444),
            Tipo::Fila => Cor::hex(0xF59E0B),
            Tipo::LoadBalancer => Cor::hex(0x8B5CF6),
            Tipo::ApiGateway => Cor::hex(0xEC4899),
            Tipo::Nuvem => Cor::hex(0x38BDF8),
            Tipo::Storage => Cor::hex(0x14B8A6),
            Tipo::Funcao => Cor::hex(0xF97316),
            Tipo::Container => Cor::hex(0x2563EB),
            Tipo::Cdn => Cor::hex(0x06B6D4),
            Tipo::Microsservico => Cor::hex(0x64748B),
            Tipo::Firewall => Cor::hex(0xDC2626),
            Tipo::Monitoramento => Cor::hex(0x22C55E),
            Tipo::Evento => Cor::hex(0xD946EF),
        }
    }
}

/// Desenha só o ícone dentro do quadrado (x, y, lado).
pub fn icone(px: &mut Pixmap, tipo: Tipo, x: f32, y: f32, lado: f32) {
    let cor = tipo.cor();
    let claro = cor.com_alfa(46);
    let lw = (lado * 0.07).max(1.4);
    // Converte coordenadas unitárias para a tela.
    let p = |u: f32, v: f32| (x + u * lado, y + v * lado);
    let s = |u: f32| u * lado;

    let traco = |px: &mut Pixmap, path: Option<Path>| {
        if let Some(path) = path {
            render::contornar(px, &path, cor, lw, None);
        }
    };

    match tipo {
        Tipo::Usuario => {
            let (cx, cy) = p(0.5, 0.33);
            if let Some(c) = render::circulo(cx, cy, s(0.15)) {
                render::preencher(px, &c, claro, None);
                traco(px, Some(c));
            }
            let mut pb = PathBuilder::new();
            let (a, b) = (p(0.18, 0.84), p(0.82, 0.84));
            pb.move_to(a.0, a.1);
            let (c1, c2) = (p(0.2, 0.56), p(0.8, 0.56));
            pb.cubic_to(c1.0, c1.1, c2.0, c2.1, b.0, b.1);
            pb.close();
            if let Some(path) = pb.finish() {
                render::preencher(px, &path, claro, None);
                traco(px, Some(path));
            }
        }
        Tipo::Navegador => {
            let (x0, y0) = p(0.12, 0.2);
            if let Some(r) = render::retangulo_arredondado(x0, y0, s(0.76), s(0.6), s(0.08)) {
                render::preencher(px, &r, claro, None);
                traco(px, Some(r));
            }
            let (a, b) = (p(0.12, 0.36), p(0.88, 0.36));
            render::linha(px, a.0, a.1, b.0, b.1, cor, lw, None);
            for u in [0.22, 0.31, 0.40] {
                let (cx, cy) = p(u, 0.28);
                if let Some(c) = render::circulo(cx, cy, s(0.028)) {
                    render::preencher(px, &c, cor, None);
                }
            }
        }
        Tipo::Mobile => {
            let (x0, y0) = p(0.3, 0.12);
            if let Some(r) = render::retangulo_arredondado(x0, y0, s(0.4), s(0.76), s(0.08)) {
                render::preencher(px, &r, claro, None);
                traco(px, Some(r));
            }
            let (a, b) = (p(0.44, 0.78), p(0.56, 0.78));
            render::linha(px, a.0, a.1, b.0, b.1, cor, lw, None);
        }
        Tipo::Servidor => {
            for v in [0.16, 0.41, 0.66] {
                let (x0, y0) = p(0.14, v);
                if let Some(r) = render::retangulo_arredondado(x0, y0, s(0.72), s(0.19), s(0.05)) {
                    render::preencher(px, &r, claro, None);
                    traco(px, Some(r));
                }
                let (cx, cy) = p(0.27, v + 0.095);
                if let Some(c) = render::circulo(cx, cy, s(0.03)) {
                    render::preencher(px, &c, cor, None);
                }
                let (a, b) = (p(0.58, v + 0.095), p(0.74, v + 0.095));
                render::linha(px, a.0, a.1, b.0, b.1, cor, lw, None);
            }
        }
        Tipo::BancoDeDados | Tipo::Cache => {
            let (cx, _) = p(0.5, 0.0);
            let (rx, ry) = (s(0.3), s(0.09));
            let (top, base) = (y + s(0.22), y + s(0.78));
            // corpo
            let mut pb = PathBuilder::new();
            pb.move_to(cx - rx, top);
            pb.line_to(cx - rx, base);
            render::arco(&mut pb, cx, base, rx, ry, PI, 0.0, false);
            pb.line_to(cx + rx, top);
            render::arco(&mut pb, cx, top, rx, ry, 0.0, -PI, false);
            pb.close();
            if let Some(path) = pb.finish() {
                render::preencher(px, &path, claro, None);
                traco(px, Some(path));
            }
            traco(px, render::oval(cx, top, rx, ry));
            if tipo == Tipo::BancoDeDados {
                let mut pb = PathBuilder::new();
                render::arco(&mut pb, cx, (top + base) / 2.0, rx, ry, PI, 0.0, true);
                traco(px, pb.finish());
            } else {
                // raio
                let pts = [(0.54, 0.36), (0.40, 0.56), (0.50, 0.56), (0.46, 0.72), (0.61, 0.5), (0.51, 0.5)];
                let mut pb = PathBuilder::new();
                for (i, &(u, v)) in pts.iter().enumerate() {
                    let (a, b) = p(u, v);
                    if i == 0 {
                        pb.move_to(a, b);
                    } else {
                        pb.line_to(a, b);
                    }
                }
                pb.close();
                if let Some(path) = pb.finish() {
                    render::preencher(px, &path, cor, None);
                }
            }
        }
        Tipo::Fila => {
            let (x0, y0) = p(0.08, 0.3);
            traco(px, render::retangulo_arredondado(x0, y0, s(0.84), s(0.4), s(0.08)));
            for (i, u) in [0.17, 0.35, 0.53].iter().enumerate() {
                let (bx, by) = p(*u, 0.38);
                let alfa = [90, 160, 255][i];
                if let Some(r) = render::retangulo_arredondado(bx, by, s(0.13), s(0.24), s(0.03)) {
                    render::preencher(px, &r, cor.com_alfa(alfa), None);
                }
            }
            let (a, b) = (p(0.72, 0.5), p(0.86, 0.5));
            render::seta(px, a.0, a.1, b.0 + s(0.02), b.1, cor, lw * 0.8, None);
        }
        Tipo::LoadBalancer => {
            let topo = p(0.5, 0.22);
            let baixo = [p(0.2, 0.78), p(0.5, 0.78), p(0.8, 0.78)];
            for b in baixo {
                render::linha(px, topo.0, topo.1, b.0, b.1, cor, lw * 0.85, None);
            }
            if let Some(c) = render::circulo(topo.0, topo.1, s(0.13)) {
                render::preencher(px, &c, Cor::rgb(255, 255, 255), None);
                render::preencher(px, &c, claro, None);
                traco(px, Some(c));
            }
            for b in baixo {
                if let Some(c) = render::circulo(b.0, b.1, s(0.09)) {
                    render::preencher(px, &c, Cor::rgb(255, 255, 255), None);
                    render::preencher(px, &c, cor, None);
                }
            }
        }
        Tipo::ApiGateway => {
            let (cx, cy) = p(0.5, 0.5);
            let r = s(0.36);
            let mut pb = PathBuilder::new();
            for i in 0..6 {
                let a = PI / 6.0 + i as f32 * PI / 3.0;
                let (hx, hy) = (cx + r * a.cos(), cy + r * a.sin());
                if i == 0 {
                    pb.move_to(hx, hy);
                } else {
                    pb.line_to(hx, hy);
                }
            }
            pb.close();
            if let Some(path) = pb.finish() {
                render::preencher(px, &path, claro, None);
                traco(px, Some(path));
            }
            let mut pb = PathBuilder::new();
            let (a, b, c) = (p(0.42, 0.38), p(0.32, 0.5), p(0.42, 0.62));
            pb.move_to(a.0, a.1);
            pb.line_to(b.0, b.1);
            pb.line_to(c.0, c.1);
            let (a, b, c) = (p(0.58, 0.38), p(0.68, 0.5), p(0.58, 0.62));
            pb.move_to(a.0, a.1);
            pb.line_to(b.0, b.1);
            pb.line_to(c.0, c.1);
            traco(px, pb.finish());
        }
        Tipo::Nuvem => {
            let partes = [
                render::circulo(x + s(0.36), y + s(0.52), s(0.17)),
                render::circulo(x + s(0.55), y + s(0.42), s(0.2)),
                render::circulo(x + s(0.72), y + s(0.56), s(0.14)),
                render::retangulo_arredondado(x + s(0.2), y + s(0.5), s(0.64), s(0.2), s(0.1)),
            ];
            for parte in partes.into_iter().flatten() {
                render::preencher(px, &parte, cor, None);
            }
        }
        Tipo::Storage => {
            let (cx, _) = p(0.5, 0.0);
            let (top, base) = (y + s(0.26), y + s(0.8));
            let (rt, rb, ry) = (s(0.32), s(0.22), s(0.08));
            let mut pb = PathBuilder::new();
            pb.move_to(cx - rt, top);
            pb.line_to(cx - rb, base);
            render::arco(&mut pb, cx, base, rb, ry * 0.8, PI, 0.0, false);
            pb.line_to(cx + rt, top);
            render::arco(&mut pb, cx, top, rt, ry, 0.0, -PI, false);
            pb.close();
            if let Some(path) = pb.finish() {
                render::preencher(px, &path, claro, None);
                traco(px, Some(path));
            }
            traco(px, render::oval(cx, top, rt, ry));
        }
        Tipo::Funcao => {
            let (x0, y0) = p(0.14, 0.14);
            if let Some(r) = render::retangulo_arredondado(x0, y0, s(0.72), s(0.72), s(0.16)) {
                render::preencher(px, &r, claro, None);
            }
            let mut pb = PathBuilder::new();
            let pts = [p(0.32, 0.26), p(0.44, 0.26), p(0.7, 0.76)];
            pb.move_to(pts[0].0, pts[0].1);
            pb.line_to(pts[1].0, pts[1].1);
            pb.line_to(pts[2].0, pts[2].1);
            let (a, b) = (p(0.5, 0.48), p(0.3, 0.76));
            pb.move_to(a.0, a.1);
            pb.line_to(b.0, b.1);
            if let Some(path) = pb.finish() {
                render::contornar(px, &path, cor, lw * 1.25, None);
            }
        }
        Tipo::Container => {
            let (cx, cy) = p(0.5, 0.5);
            let r = s(0.36);
            let v: Vec<(f32, f32)> = (0..6)
                .map(|i| {
                    let a = -PI / 2.0 + i as f32 * PI / 3.0;
                    (cx + r * a.cos(), cy + r * a.sin())
                })
                .collect();
            // face superior mais escura
            let mut pb = PathBuilder::new();
            pb.move_to(v[0].0, v[0].1);
            pb.line_to(v[1].0, v[1].1);
            pb.line_to(cx, cy);
            pb.line_to(v[5].0, v[5].1);
            pb.close();
            if let Some(path) = pb.finish() {
                render::preencher(px, &path, cor.com_alfa(90), None);
            }
            let mut pb = PathBuilder::new();
            pb.move_to(v[0].0, v[0].1);
            for q in &v[1..] {
                pb.line_to(q.0, q.1);
            }
            pb.close();
            pb.move_to(cx, cy);
            pb.line_to(v[1].0, v[1].1);
            pb.move_to(cx, cy);
            pb.line_to(v[5].0, v[5].1);
            pb.move_to(cx, cy);
            pb.line_to(v[3].0, v[3].1);
            traco(px, pb.finish());
        }
        Tipo::Cdn => {
            let (cx, cy) = p(0.5, 0.5);
            let r = s(0.34);
            if let Some(c) = render::circulo(cx, cy, r) {
                render::preencher(px, &c, claro, None);
                traco(px, Some(c));
            }
            traco(px, render::oval(cx, cy, r * 0.42, r));
            render::linha(px, cx - r, cy, cx + r, cy, cor, lw * 0.8, None);
            for dy in [-0.5f32, 0.5] {
                let yy = cy + dy * r;
                let meia = (r * r - (dy * r) * (dy * r)).sqrt();
                render::linha(px, cx - meia, yy, cx + meia, yy, cor, lw * 0.7, None);
            }
        }
        Tipo::Microsservico => {
            let (cx, cy) = p(0.5, 0.5);
            let (re, ri) = (s(0.36), s(0.27));
            let dentes = 8;
            let mut pb = PathBuilder::new();
            for i in 0..dentes * 4 {
                let a = i as f32 * 2.0 * PI / (dentes * 4) as f32;
                let rr = if (i / 2) % 2 == 0 { re } else { ri };
                let (gx, gy) = (cx + rr * a.cos(), cy + rr * a.sin());
                if i == 0 {
                    pb.move_to(gx, gy);
                } else {
                    pb.line_to(gx, gy);
                }
            }
            pb.close();
            if let Some(path) = pb.finish() {
                render::preencher(px, &path, claro, None);
                traco(px, Some(path));
            }
            traco(px, render::circulo(cx, cy, s(0.1)));
        }
        Tipo::Firewall => {
            let (x0, y0) = p(0.14, 0.2);
            let (w, h) = (s(0.72), s(0.6));
            if let Some(r) = render::retangulo_arredondado(x0, y0, w, h, s(0.05)) {
                render::preencher(px, &r, claro, None);
                traco(px, Some(r));
            }
            let fileiras = 3;
            for i in 1..fileiras {
                let yy = y0 + h * i as f32 / fileiras as f32;
                render::linha(px, x0, yy, x0 + w, yy, cor, lw * 0.8, None);
            }
            for i in 0..fileiras {
                let ya = y0 + h * i as f32 / fileiras as f32;
                let yb = y0 + h * (i + 1) as f32 / fileiras as f32;
                let cols: &[f32] = if i % 2 == 0 { &[0.5] } else { &[0.25, 0.75] };
                for c in cols {
                    let xx = x0 + w * c;
                    render::linha(px, xx, ya, xx, yb, cor, lw * 0.8, None);
                }
            }
        }
        Tipo::Monitoramento => {
            let (x0, y0) = p(0.12, 0.18);
            if let Some(r) = render::retangulo_arredondado(x0, y0, s(0.76), s(0.64), s(0.08)) {
                render::preencher(px, &r, claro, None);
                traco(px, Some(r));
            }
            let pts = [p(0.22, 0.64), p(0.38, 0.48), p(0.5, 0.58), p(0.64, 0.36), p(0.78, 0.44)];
            let mut pb = PathBuilder::new();
            pb.move_to(pts[0].0, pts[0].1);
            for q in &pts[1..] {
                pb.line_to(q.0, q.1);
            }
            traco(px, pb.finish());
        }
        Tipo::Evento => {
            let (cx, cy) = p(0.5, 0.5);
            if let Some(c) = render::circulo(cx, cy, s(0.09)) {
                render::preencher(px, &c, cor, None);
            }
            for (i, r) in [0.2f32, 0.32].iter().enumerate() {
                let alfa = [255, 150][i];
                for lado in [0.0, PI] {
                    let mut pb = PathBuilder::new();
                    render::arco(&mut pb, cx, cy, s(*r), s(*r), lado - 0.75, lado + 0.75, true);
                    if let Some(path) = pb.finish() {
                        render::contornar(px, &path, cor.com_alfa(alfa), lw, None);
                    }
                }
            }
        }
    }
}

/// Cartão completo do objeto (fundo, ícone e rótulo), centrado em (cx, cy).
pub fn desenhar(
    px: &mut Pixmap,
    fontes: &crate::text::Fontes,
    tipo: Tipo,
    cx: f32,
    cy: f32,
    lado: f32,
    rotulo: &str,
    tamanho_rotulo: f32,
    destaque: bool,
) -> RetanguloObjeto {
    let (x, y) = (cx - lado / 2.0, cy - lado / 2.0);
    let raio = lado * 0.22;
    render::sombra(px, x, y, lado, lado, raio, lado * 0.08, 60);
    render::rr_preenchido(px, x, y, lado, lado, raio, Cor::rgb(255, 255, 255));
    let borda = if destaque { Cor::hex(0x3B82F6) } else { Cor::hex(0xE2E8F0) };
    render::rr_contorno(px, x, y, lado, lado, raio, borda, if destaque { 2.0 } else { 1.0 });
    let m = lado * 0.16;
    icone(px, tipo, x + m, y + m, lado - 2.0 * m);

    let mut limites = RetanguloObjeto { x, y, w: lado, h: lado };
    if !rotulo.is_empty() {
        let (tw, th) = fontes.medir(rotulo, tamanho_rotulo, true);
        let pad = tamanho_rotulo * 0.45;
        let (bx, by) = (cx - tw / 2.0 - pad, y + lado + lado * 0.1);
        let (bw, bh) = (tw + 2.0 * pad, th + pad * 0.8);
        render::rr_preenchido(px, bx, by, bw, bh, bh.min(tamanho_rotulo) * 0.45, Cor::rgba(255, 255, 255, 235));
        render::rr_contorno(px, bx, by, bw, bh, bh.min(tamanho_rotulo) * 0.45, Cor::hex(0xE2E8F0), 1.0);
        fontes.desenhar(
            px,
            rotulo,
            cx - tw / 2.0,
            by + pad * 0.4,
            tamanho_rotulo,
            Cor::hex(0x1E293B),
            true,
            None,
        );
        limites = limites.unir(bx, by, bw, bh);
    }
    limites
}

#[derive(Clone, Copy, Debug)]
pub struct RetanguloObjeto {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RetanguloObjeto {
    pub fn unir(self, x: f32, y: f32, w: f32, h: f32) -> Self {
        let x0 = self.x.min(x);
        let y0 = self.y.min(y);
        let x1 = (self.x + self.w).max(x + w);
        let y1 = (self.y + self.h).max(y + h);
        Self { x: x0, y: y0, w: x1 - x0, h: y1 - y0 }
    }
}
