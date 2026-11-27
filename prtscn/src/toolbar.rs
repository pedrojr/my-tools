//! Barra de ferramentas no topo, centralizada, recolhível.

use std::f32::consts::PI;

use tiny_skia::{PathBuilder, Pixmap};

use crate::objects::{self, Tipo};
use crate::render::{self, Cor};
use crate::text::Fontes;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ferramenta {
    Selecionar,
    Lapis,
    Linha,
    Seta,
    RetanguloArredondado,
    Retangulo,
    Texto,
    Objeto(Tipo),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Ferramenta(Ferramenta),
    Objetos,
    EspessuraMenos,
    EspessuraValor,
    EspessuraMais,
    TextoMenos,
    TextoValor,
    TextoMais,
    Cor,
    Desfazer,
    Refazer,
    Copiar,
    Salvar,
    SalvarComo,
    /// Fundo da seleção: print (transparente) ou cinza para desenhar.
    Fundo,
    Fixar,
    Separador,
}

/// Cor do fundo da seleção no modo "fundo cinza".
pub const FUNDO_CINZA: Cor = Cor::hex(0xE5E7EB);

/// Faixa da espessura do traço (antes da escala do monitor).
pub const ESPESSURA_MIN: f32 = 1.0;
pub const ESPESSURA_MAX: f32 = 10.0;

impl Item {
    pub fn dica(self, fixa: bool, fundo_cinza: bool) -> &'static str {
        match self {
            Item::Ferramenta(f) => match f {
                Ferramenta::Selecionar => common::tr("Selecionar e mover (V)", "Select and move (V)"),
                Ferramenta::Lapis => common::tr("Lápis (P)", "Pencil (P)"),
                Ferramenta::Linha => common::tr("Linha (L)", "Line (L)"),
                Ferramenta::Seta => common::tr("Seta (A)", "Arrow (A)"),
                Ferramenta::RetanguloArredondado => common::tr("Retângulo arredondado (R)", "Rounded rectangle (R)"),
                Ferramenta::Retangulo => common::tr("Retângulo (Q)", "Rectangle (Q)"),
                Ferramenta::Texto => common::tr("Texto (T)", "Text (T)"),
                Ferramenta::Objeto(_) => common::tr("Objeto", "Object"),
            },
            Item::Objetos => common::tr("Objetos de system design (O)", "System design objects (O)"),
            Item::EspessuraMenos => common::tr("Diminuir espessura ([)", "Thinner line ([)"),
            Item::EspessuraValor => common::tr("Espessura da linha", "Line width"),
            Item::EspessuraMais => common::tr("Aumentar espessura (])", "Thicker line (])"),
            Item::Fundo => {
                if fundo_cinza {
                    common::tr(
                        "Fundo cinza ativo: clique para voltar ao print (G)",
                        "Gray background on: click to go back to the screenshot (G)",
                    )
                } else {
                    common::tr("Fundo cinza para desenhar (G)", "Gray background to draw on (G)")
                }
            }
            Item::TextoMenos => common::tr("Diminuir texto (-)", "Smaller text (-)"),
            Item::TextoValor => common::tr("Tamanho do texto", "Text size"),
            Item::TextoMais => common::tr("Aumentar texto (+)", "Larger text (+)"),
            Item::Cor => common::tr("Cor ativa", "Active color"),
            Item::Desfazer => common::tr("Desfazer (Ctrl+Z)", "Undo (Ctrl+Z)"),
            Item::Refazer => common::tr("Refazer (Ctrl+Y)", "Redo (Ctrl+Y)"),
            Item::Copiar => common::tr("Copiar (Ctrl+C)", "Copy (Ctrl+C)"),
            Item::Salvar => {
                common::tr("Salvar na pasta padrão (Ctrl+S ou Enter)", "Save to the default folder (Ctrl+S or Enter)")
            }
            Item::SalvarComo => {
                common::tr("Salvar em outra pasta (Ctrl+Shift+S)", "Save to another folder (Ctrl+Shift+S)")
            }
            Item::Fixar => {
                if fixa {
                    common::tr("Soltar barra (recolhe sozinha)", "Unpin toolbar (hides by itself)")
                } else {
                    common::tr("Fixar barra aberta", "Pin toolbar open")
                }
            }
            Item::Separador => "",
        }
    }
}

const ITENS: &[Item] = &[
    Item::Ferramenta(Ferramenta::Selecionar),
    Item::Separador,
    Item::Ferramenta(Ferramenta::Lapis),
    Item::Ferramenta(Ferramenta::Linha),
    Item::Ferramenta(Ferramenta::Seta),
    Item::Ferramenta(Ferramenta::RetanguloArredondado),
    Item::Ferramenta(Ferramenta::Retangulo),
    Item::Separador,
    Item::EspessuraMenos,
    Item::EspessuraValor,
    Item::EspessuraMais,
    Item::Separador,
    Item::Ferramenta(Ferramenta::Texto),
    Item::TextoMenos,
    Item::TextoValor,
    Item::TextoMais,
    Item::Separador,
    Item::Cor,
    Item::Separador,
    Item::Objetos,
    Item::Separador,
    Item::Desfazer,
    Item::Refazer,
    Item::Separador,
    Item::Copiar,
    Item::Salvar,
    Item::SalvarComo,
    Item::Separador,
    Item::Fundo,
    Item::Fixar,
];

pub const PALETA: [u32; 12] = [
    0xEF4444, 0xF97316, 0xEAB308, 0x22C55E, 0x14B8A6, 0x3B82F6, 0x6366F1, 0xA855F7, 0xEC4899, 0x0F172A, 0x64748B,
    0xFFFFFF,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Popup {
    Cores,
    Objetos,
}

#[derive(Clone, Copy, Debug)]
pub struct Caixa {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Caixa {
    pub fn contem(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
    pub fn expandir(&self, m: f32) -> Caixa {
        Caixa { x: self.x - m, y: self.y - m, w: self.w + 2.0 * m, h: self.h + 2.0 * m }
    }
}

/// Estado visual necessário para desenhar a barra.
pub struct EstadoBarra {
    pub ferramenta: Option<Ferramenta>,
    pub cor: Cor,
    pub tamanho_texto: f32,
    /// Espessura ativa (antes da escala do monitor).
    pub espessura: f32,
    pub fundo_cinza: bool,
    pub pode_desfazer: bool,
    pub pode_refazer: bool,
    pub fixa: bool,
    pub popup: Option<Popup>,
    pub hover: Option<Item>,
    pub hover_popup: Option<usize>,
    /// 0 = recolhida, 1 = aberta.
    pub abertura: f32,
}

pub struct Barra {
    pub escala: f32,
    pub largura_tela: f32,
    pub fundo: Caixa,
    pub itens: Vec<(Item, Caixa)>,
}

impl Barra {
    pub fn nova(largura_tela: f32, escala: f32) -> Self {
        // Reduz a escala em monitores estreitos para a barra caber na tela.
        let escala = escala.min((largura_tela - 16.0) / largura_barra(1.0)).max(0.5);
        let b = 34.0 * escala;
        let gap = 3.0 * escala;
        let pad = 7.0 * escala;
        let w = largura_barra(escala);
        let h = b + 2.0 * pad;
        let x0 = ((largura_tela - w) / 2.0).round();
        let y0 = (10.0 * escala).round();
        let mut itens = Vec::new();
        let mut x = x0 + pad;
        for it in ITENS {
            let iw = largura_item(*it, escala);
            itens.push((*it, Caixa { x, y: y0 + pad, w: iw, h: b }));
            x += iw + if matches!(it, Item::Separador) { 0.0 } else { gap };
        }
        Self { escala, largura_tela, fundo: Caixa { x: x0, y: y0, w, h }, itens }
    }

    /// Deslocamento vertical da barra conforme a abertura (animação).
    fn deslocamento(&self, abertura: f32) -> f32 {
        -(self.fundo.y + self.fundo.h + 4.0) * (1.0 - suavizar(abertura))
    }

    /// Região que, com o mouse em cima, abre a barra recolhida.
    pub fn zona_hover(&self) -> Caixa {
        Caixa { x: self.fundo.x, y: 0.0, w: self.fundo.w, h: self.fundo.y + self.fundo.h * 0.6 }
    }

    /// Região que mantém a barra aberta (a barra com uma folga).
    pub fn zona_manter(&self, popup: Option<Popup>, cor_x: f32, obj_x: f32) -> Caixa {
        let mut c = self.fundo.expandir(18.0 * self.escala);
        c.y = 0.0;
        c.h = self.fundo.y + self.fundo.h + 18.0 * self.escala;
        if let Some(p) = popup {
            let pc = self.caixa_popup(p, cor_x, obj_x).expandir(18.0 * self.escala);
            let x0 = c.x.min(pc.x);
            let x1 = (c.x + c.w).max(pc.x + pc.w);
            let y1 = (c.y + c.h).max(pc.y + pc.h);
            c = Caixa { x: x0, y: 0.0, w: x1 - x0, h: y1 };
        }
        c
    }

    pub fn item_em(&self, x: f32, y: f32, abertura: f32) -> Option<Item> {
        if abertura < 0.99 {
            return None;
        }
        self.itens.iter().find(|(it, c)| !matches!(it, Item::Separador) && c.contem(x, y)).map(|(it, _)| *it)
    }

    pub fn sobre_fundo(&self, x: f32, y: f32, abertura: f32) -> bool {
        abertura > 0.01 && {
            let mut f = self.fundo;
            f.y += self.deslocamento(abertura);
            f.contem(x, y)
        }
    }

    pub fn caixa_item(&self, item: Item) -> Option<Caixa> {
        self.itens.iter().find(|(it, _)| *it == item).map(|(_, c)| *c)
    }

    pub fn caixa_popup(&self, popup: Popup, _cor_x: f32, _obj_x: f32) -> Caixa {
        let s = self.escala;
        let (ancora, w, h) = match popup {
            Popup::Cores => {
                let c = self.caixa_item(Item::Cor).unwrap();
                (c, 6.0 * 30.0 * s + 2.0 * 10.0 * s, 2.0 * 30.0 * s + 2.0 * 10.0 * s)
            }
            Popup::Objetos => {
                let c = self.caixa_item(Item::Objetos).unwrap();
                let (cw, ch) = celula_objeto(s);
                (c, 6.0 * cw + 2.0 * 10.0 * s, 3.0 * ch + 2.0 * 10.0 * s + 22.0 * s)
            }
        };
        let x = (ancora.x + ancora.w / 2.0 - w / 2.0).min(self.largura_tela - w - 8.0 * s).max(8.0 * s);
        Caixa { x, y: self.fundo.y + self.fundo.h + 8.0 * s, w, h }
    }

    /// Índice da cor ou do objeto sob o mouse no popup.
    pub fn indice_popup(&self, popup: Popup, x: f32, y: f32) -> Option<usize> {
        let caixa = self.caixa_popup(popup, 0.0, 0.0);
        if !caixa.contem(x, y) {
            return None;
        }
        let s = self.escala;
        let (cw, ch, cols, n, topo) = match popup {
            Popup::Cores => (30.0 * s, 30.0 * s, 6, PALETA.len(), 10.0 * s),
            Popup::Objetos => {
                let (cw, ch) = celula_objeto(s);
                (cw, ch, 6, objects::TODOS.len(), 10.0 * s + 22.0 * s)
            }
        };
        let cx = ((x - caixa.x - 10.0 * s) / cw).floor();
        let cy = ((y - caixa.y - topo) / ch).floor();
        if cx < 0.0 || cy < 0.0 || cx >= cols as f32 {
            return None;
        }
        let i = cy as usize * cols + cx as usize;
        (i < n).then_some(i)
    }

    pub fn desenhar(&self, px: &mut Pixmap, fontes: &Fontes, e: &EstadoBarra) {
        let s = self.escala;
        let dy = self.deslocamento(e.abertura);

        // Alça visível quando recolhida.
        if e.abertura < 0.999 {
            let alfa = ((1.0 - suavizar(e.abertura)) * 255.0) as u8;
            let (hw, hh) = (58.0 * s, 6.0 * s);
            let hx = self.largura_tela / 2.0 - hw / 2.0;
            render::rr_preenchido(px, hx - 1.0, 5.0 * s - 1.0, hw + 2.0, hh + 2.0, hh, Cor::rgba(15, 23, 42, alfa / 3));
            render::rr_preenchido(
                px,
                hx,
                5.0 * s,
                hw,
                hh,
                hh / 2.0,
                Cor::rgba(255, 255, 255, (alfa as f32 * 0.9) as u8),
            );
        }
        if e.abertura <= 0.001 {
            return;
        }

        let f = self.fundo;
        let raio = 12.0 * s;
        render::sombra(px, f.x, f.y + dy, f.w, f.h, raio, 10.0 * s, 90);
        render::rr_preenchido(px, f.x, f.y + dy, f.w, f.h, raio, Cor::rgba(255, 255, 255, 248));
        render::rr_contorno(px, f.x, f.y + dy, f.w, f.h, raio, Cor::hex(0xE2E8F0), 1.0);

        for (it, c) in &self.itens {
            let c = Caixa { y: c.y + dy, ..*c };
            if let Item::Separador = it {
                let xm = c.x + c.w / 2.0;
                render::linha(px, xm, c.y + 7.0 * s, xm, c.y + c.h - 7.0 * s, Cor::hex(0xE2E8F0), 1.0 * s, None);
                continue;
            }
            let ativo = match it {
                Item::Ferramenta(f) => e.ferramenta == Some(*f),
                Item::Objetos => matches!(e.ferramenta, Some(Ferramenta::Objeto(_))) || e.popup == Some(Popup::Objetos),
                Item::Cor => e.popup == Some(Popup::Cores),
                Item::Fixar => e.fixa,
                Item::Fundo => e.fundo_cinza,
                _ => false,
            };
            let desabilitado = match it {
                Item::Desfazer => !e.pode_desfazer,
                Item::Refazer => !e.pode_refazer,
                Item::EspessuraMenos => e.espessura <= ESPESSURA_MIN,
                Item::EspessuraMais => e.espessura >= ESPESSURA_MAX,
                _ => false,
            };
            let hover = e.hover == Some(*it) && !desabilitado && !matches!(it, Item::TextoValor | Item::EspessuraValor);
            if ativo {
                render::rr_preenchido(px, c.x, c.y, c.w, c.h, 8.0 * s, Cor::hex(0xE0E7FF));
            } else if hover {
                render::rr_preenchido(px, c.x, c.y, c.w, c.h, 8.0 * s, Cor::hex(0xF1F5F9));
            }
            let cor = if desabilitado {
                Cor::hex(0xCBD5E1)
            } else if ativo {
                Cor::hex(0x4F46E5)
            } else {
                Cor::hex(0x334155)
            };
            desenhar_icone(px, fontes, *it, c, cor, e, s);
        }

        // Dica do item sob o mouse.
        if e.popup.is_none() && e.abertura >= 0.999 {
            if let Some(it) = e.hover {
                if let Some(c) = self.caixa_item(it) {
                    let texto = it.dica(e.fixa, e.fundo_cinza);
                    let tam = 12.5 * s;
                    let (tw, th) = fontes.medir(texto, tam, false);
                    let pad = 7.0 * s;
                    let w = tw + 2.0 * pad;
                    let x = (c.x + c.w / 2.0 - w / 2.0).min(self.largura_tela - w - 4.0).max(4.0);
                    let y = f.y + f.h + 6.0 * s;
                    render::rr_preenchido(px, x, y, w, th + pad, 6.0 * s, Cor::rgba(15, 23, 42, 235));
                    fontes.desenhar(px, texto, x + pad, y + pad / 2.0, tam, Cor::rgb(255, 255, 255), false, None);
                }
            }
        }

        if let Some(p) = e.popup {
            self.desenhar_popup(px, fontes, p, e);
        }
    }

    fn desenhar_popup(&self, px: &mut Pixmap, fontes: &Fontes, popup: Popup, e: &EstadoBarra) {
        let s = self.escala;
        let c = self.caixa_popup(popup, 0.0, 0.0);
        let raio = 12.0 * s;
        render::sombra(px, c.x, c.y, c.w, c.h, raio, 10.0 * s, 90);
        render::rr_preenchido(px, c.x, c.y, c.w, c.h, raio, Cor::rgba(255, 255, 255, 250));
        render::rr_contorno(px, c.x, c.y, c.w, c.h, raio, Cor::hex(0xE2E8F0), 1.0);
        match popup {
            Popup::Cores => {
                let cel = 30.0 * s;
                for (i, hex) in PALETA.iter().enumerate() {
                    let (col, lin) = ((i % 6) as f32, (i / 6) as f32);
                    let cx = c.x + 10.0 * s + col * cel + cel / 2.0;
                    let cy = c.y + 10.0 * s + lin * cel + cel / 2.0;
                    let cor = Cor::hex(*hex);
                    let r = if e.hover_popup == Some(i) { 11.0 * s } else { 9.5 * s };
                    if let Some(p) = render::circulo(cx, cy, r) {
                        render::preencher(px, &p, cor, None);
                        render::contornar(px, &p, Cor::rgba(15, 23, 42, 40), 1.0, None);
                    }
                    if cor == e.cor {
                        if let Some(p) = render::circulo(cx, cy, 13.0 * s) {
                            render::contornar(px, &p, Cor::hex(0x4F46E5), 2.0 * s, None);
                        }
                    }
                }
            }
            Popup::Objetos => {
                let (cw, ch) = celula_objeto(s);
                fontes.desenhar(
                    px,
                    common::tr(
                        "Escolha um objeto e clique na área para colocá-lo.",
                        "Pick an object and click the area to place it.",
                    ),
                    c.x + 12.0 * s,
                    c.y + 9.0 * s,
                    11.5 * s,
                    Cor::hex(0x64748B),
                    false,
                    None,
                );
                let topo = c.y + 10.0 * s + 22.0 * s;
                for (i, tipo) in objects::TODOS.iter().enumerate() {
                    let (col, lin) = ((i % 6) as f32, (i / 6) as f32);
                    let x = c.x + 10.0 * s + col * cw;
                    let y = topo + lin * ch;
                    let ativo = e.ferramenta == Some(Ferramenta::Objeto(*tipo));
                    if ativo {
                        render::rr_preenchido(px, x + 2.0, y + 2.0, cw - 4.0, ch - 4.0, 8.0 * s, Cor::hex(0xE0E7FF));
                    } else if e.hover_popup == Some(i) {
                        render::rr_preenchido(px, x + 2.0, y + 2.0, cw - 4.0, ch - 4.0, 8.0 * s, Cor::hex(0xF1F5F9));
                    }
                    let lado = 34.0 * s;
                    objects::icone(px, *tipo, x + cw / 2.0 - lado / 2.0, y + 7.0 * s, lado);
                    let nome = tipo.nome();
                    let tam = 11.0 * s;
                    let tw = fontes.largura(nome, tam, false);
                    fontes.desenhar(
                        px,
                        nome,
                        x + cw / 2.0 - tw / 2.0,
                        y + 7.0 * s + lado + 3.0 * s,
                        tam,
                        Cor::hex(0x334155),
                        false,
                        None,
                    );
                }
            }
        }
    }
}

fn largura_item(it: Item, s: f32) -> f32 {
    match it {
        Item::Separador => 11.0 * s,
        Item::TextoValor | Item::EspessuraValor => 30.0 * s,
        _ => 34.0 * s,
    }
}

/// Largura total da barra na escala dada.
fn largura_barra(s: f32) -> f32 {
    let (gap, pad) = (3.0 * s, 7.0 * s);
    let itens: f32 =
        ITENS.iter().map(|it| largura_item(*it, s) + if matches!(it, Item::Separador) { 0.0 } else { gap }).sum();
    pad + itens + pad - gap
}

pub fn celula_objeto(s: f32) -> (f32, f32) {
    (90.0 * s, 66.0 * s)
}

fn suavizar(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

fn desenhar_icone(px: &mut Pixmap, fontes: &Fontes, it: Item, c: Caixa, cor: Cor, e: &EstadoBarra, s: f32) {
    let lw = 1.7 * s;
    let (cx, cy) = (c.x + c.w / 2.0, c.y + c.h / 2.0);
    let u = 8.0 * s; // meio tamanho do ícone
    let traco = |px: &mut Pixmap, pb: PathBuilder| {
        if let Some(p) = pb.finish() {
            render::contornar(px, &p, cor, lw, None);
        }
    };
    match it {
        Item::Ferramenta(Ferramenta::Selecionar) => {
            let mut pb = PathBuilder::new();
            let pts = [(-0.55, -0.85), (0.6, 0.2), (0.05, 0.25), (0.35, 0.85), (0.1, 0.95), (-0.2, 0.35), (-0.55, 0.7)];
            for (i, (a, b)) in pts.iter().enumerate() {
                let (x, y) = (cx + a * u, cy + b * u);
                if i == 0 {
                    pb.move_to(x, y)
                } else {
                    pb.line_to(x, y)
                }
            }
            pb.close();
            traco(px, pb);
        }
        Item::Ferramenta(Ferramenta::Lapis) => {
            // lápis inclinado
            let mut pb = PathBuilder::new();
            let (a, b) = (0.707f32, 0.707f32);
            let comp = 1.7 * u;
            let larg = 0.42 * u;
            let (tx, ty) = (cx - 0.85 * u, cy + 0.85 * u); // ponta
            let (ex, ey) = (tx + a * comp, ty - b * comp);
            let (nx, ny) = (b * larg / 2.0, a * larg / 2.0);
            let ponta = 0.45 * u;
            let (px0, py0) = (tx + a * ponta, ty - b * ponta);
            pb.move_to(tx, ty);
            pb.line_to(px0 - nx, py0 - ny);
            pb.line_to(ex - nx, ey - ny);
            pb.line_to(ex + nx, ey + ny);
            pb.line_to(px0 + nx, py0 + ny);
            pb.close();
            pb.move_to(px0 - nx, py0 - ny);
            pb.line_to(px0 + nx, py0 + ny);
            traco(px, pb);
        }
        Item::Ferramenta(Ferramenta::Linha) => {
            render::linha(px, cx - u * 0.85, cy + u * 0.85, cx + u * 0.85, cy - u * 0.85, cor, lw, None);
        }
        Item::Ferramenta(Ferramenta::Seta) => {
            render::seta(px, cx - u * 0.85, cy + u * 0.85, cx + u * 0.95, cy - u * 0.95, cor, lw, None);
        }
        Item::Ferramenta(Ferramenta::RetanguloArredondado) => {
            render::rr_contorno(px, cx - u, cy - u * 0.75, 2.0 * u, 1.5 * u, u * 0.45, cor, lw);
        }
        Item::Ferramenta(Ferramenta::Retangulo) => {
            render::rr_contorno(px, cx - u, cy - u * 0.75, 2.0 * u, 1.5 * u, 0.0, cor, lw);
        }
        Item::Ferramenta(Ferramenta::Texto) => {
            let tam = 19.0 * s;
            let w = fontes.largura("T", tam, true);
            let h = fontes.altura_linha(tam);
            fontes.desenhar(px, "T", cx - w / 2.0, cy - h / 2.0, tam, cor, true, None);
        }
        Item::Ferramenta(Ferramenta::Objeto(_)) => {}
        Item::Objetos => {
            // quatro formas pequenas
            let q = u * 0.8;
            render::rr_contorno(px, cx - u, cy - u, q, q, q * 0.3, cor, lw);
            if let Some(p) = render::circulo(cx + u - q / 2.0, cy - u + q / 2.0, q / 2.0) {
                render::contornar(px, &p, cor, lw, None);
            }
            if let Some(p) = render::oval(cx - u + q / 2.0, cy + u - q / 2.0, q / 2.0, q / 2.0) {
                render::contornar(px, &p, cor, lw, None);
            }
            render::rr_preenchido(px, cx + u - q, cy + u - q, q, q, q * 0.3, cor);
        }
        Item::TextoMenos | Item::TextoMais => {
            let tam = if it == Item::TextoMais { 16.0 * s } else { 12.0 * s };
            let w = fontes.largura("A", tam, true);
            let h = fontes.altura_linha(tam);
            fontes.desenhar(px, "A", cx - w / 2.0 - 3.0 * s, cy - h / 2.0, tam, cor, true, None);
            let (sx, sy) = (cx + w / 2.0 + 1.0 * s, cy - 3.5 * s);
            let m = 2.6 * s;
            render::linha(px, sx - m, sy, sx + m, sy, cor, 1.4 * s, None);
            if it == Item::TextoMais {
                render::linha(px, sx, sy - m, sx, sy + m, cor, 1.4 * s, None);
            }
        }
        Item::TextoValor => {
            let t = format!("{}", e.tamanho_texto.round() as i32);
            let tam = 13.0 * s;
            let w = fontes.largura(&t, tam, true);
            let h = fontes.altura_linha(tam);
            fontes.desenhar(px, &t, cx - w / 2.0, cy - h / 2.0, tam, Cor::hex(0x334155), true, None);
        }
        Item::Cor => {
            if let Some(p) = render::circulo(cx, cy, 9.0 * s) {
                render::preencher(px, &p, e.cor, None);
                render::contornar(px, &p, Cor::rgba(15, 23, 42, 60), 1.0, None);
            }
            if let Some(p) = render::circulo(cx, cy, 12.0 * s) {
                render::contornar(px, &p, Cor::hex(0xCBD5E1), 1.2 * s, None);
            }
        }
        Item::Desfazer | Item::Refazer => {
            let dir = if it == Item::Desfazer { 1.0 } else { -1.0 };
            let mut pb = PathBuilder::new();
            // arco em U deitado
            let r = u * 0.6;
            let (ax, ay) = (cx + dir * 0.1 * u, cy + 0.05 * u);
            pb.move_to(ax - dir * 0.75 * u, ay - r);
            pb.line_to(ax, ay - r);
            if dir > 0.0 {
                render::arco(&mut pb, ax, ay, r, r, -PI / 2.0, PI / 2.0, false);
            } else {
                render::arco(&mut pb, ax, ay, r, r, -PI / 2.0, -3.0 * PI / 2.0, false);
            }
            pb.line_to(ax - dir * 0.5 * u, ay + r);
            traco(px, pb);
            let mut pb = PathBuilder::new();
            let (hx, hy) = (ax - dir * 0.75 * u, ay - r);
            pb.move_to(hx + dir * 0.4 * u, hy - 0.4 * u);
            pb.line_to(hx, hy);
            pb.line_to(hx + dir * 0.4 * u, hy + 0.4 * u);
            traco(px, pb);
        }
        Item::Copiar => {
            render::rr_contorno(px, cx - u * 0.45, cy - u * 0.85, u * 1.3, u * 1.4, 2.5 * s, cor, lw);
            render::rr_preenchido(px, cx - u * 0.95, cy - u * 0.35, u * 1.3, u * 1.4, 2.5 * s, Cor::rgb(255, 255, 255));
            render::rr_contorno(px, cx - u * 0.95, cy - u * 0.35, u * 1.3, u * 1.4, 2.5 * s, cor, lw);
        }
        Item::Salvar => {
            // disquete
            render::rr_contorno(px, cx - u * 0.9, cy - u * 0.9, u * 1.8, u * 1.8, 2.5 * s, cor, lw);
            render::rr_contorno(px, cx - u * 0.45, cy - u * 0.9, u * 0.9, u * 0.6, 1.0 * s, cor, lw);
            render::rr_contorno(px, cx - u * 0.55, cy + u * 0.1, u * 1.1, u * 0.8, 1.0 * s, cor, lw);
        }
        Item::SalvarComo => {
            // pasta
            let mut pb = PathBuilder::new();
            let (x0, y0, x1, y1) = (cx - u * 0.95, cy - u * 0.7, cx + u * 0.95, cy + u * 0.75);
            pb.move_to(x0, y1);
            pb.line_to(x0, y0);
            pb.line_to(x0 + u * 0.7, y0);
            pb.line_to(x0 + u * 0.9, y0 + u * 0.3);
            pb.line_to(x1, y0 + u * 0.3);
            pb.line_to(x1, y1);
            pb.close();
            traco(px, pb);
            render::linha(px, cx, cy - u * 0.05, cx, cy + u * 0.5, cor, lw, None);
            render::linha(px, cx - u * 0.28, cy + u * 0.23, cx + u * 0.28, cy + u * 0.23, cor, lw, None);
        }
        Item::EspessuraMenos | Item::EspessuraMais => {
            // Traço curto (fino ou grosso) com o sinal de menos ou mais ao lado.
            let mais = it == Item::EspessuraMais;
            let tw = if mais { 3.2 * s } else { 1.3 * s };
            render::linha(px, cx - u * 0.85, cy + 2.0 * s, cx + u * 0.25, cy + 2.0 * s, cor, tw, None);
            let (sx, sy) = (cx + u * 0.65, cy - 3.5 * s);
            let m = 2.6 * s;
            render::linha(px, sx - m, sy, sx + m, sy, cor, 1.4 * s, None);
            if mais {
                render::linha(px, sx, sy - m, sx, sy + m, cor, 1.4 * s, None);
            }
        }
        Item::EspessuraValor => {
            let t = format!("{}", e.espessura.round() as i32);
            let tam = 13.0 * s;
            let w = fontes.largura(&t, tam, true);
            let h = fontes.altura_linha(tam);
            fontes.desenhar(px, &t, cx - w / 2.0, cy - h / 2.0 - 3.0 * s, tam, Cor::hex(0x334155), true, None);
            // Amostra do traço com a espessura atual, sob o número.
            let lw = (e.espessura * s).min(c.h * 0.2);
            render::linha(px, cx - u * 0.75, cy + 8.5 * s, cx + u * 0.75, cy + 8.5 * s, Cor::hex(0x334155), lw, None);
        }
        Item::Fundo => {
            // Quadro com fundo cinza e um rabisco por cima.
            render::rr_preenchido(px, cx - u, cy - u * 0.75, 2.0 * u, 1.5 * u, 2.5 * s, FUNDO_CINZA);
            render::rr_contorno(px, cx - u, cy - u * 0.75, 2.0 * u, 1.5 * u, 2.5 * s, cor, lw);
            let mut pb = PathBuilder::new();
            pb.move_to(cx - u * 0.55, cy + u * 0.25);
            pb.quad_to(cx - u * 0.2, cy - u * 0.55, cx, cy);
            pb.quad_to(cx + u * 0.2, cy + u * 0.45, cx + u * 0.55, cy - u * 0.3);
            traco(px, pb);
        }
        Item::Fixar => {
            // alfinete
            let mut pb = PathBuilder::new();
            pb.move_to(cx - u * 0.45, cy - u * 0.9);
            pb.line_to(cx + u * 0.45, cy - u * 0.9);
            pb.move_to(cx - u * 0.3, cy - u * 0.9);
            pb.line_to(cx - u * 0.35, cy - u * 0.1);
            pb.line_to(cx - u * 0.75, cy + u * 0.25);
            pb.line_to(cx + u * 0.75, cy + u * 0.25);
            pb.line_to(cx + u * 0.35, cy - u * 0.1);
            pb.line_to(cx + u * 0.3, cy - u * 0.9);
            pb.move_to(cx, cy + u * 0.25);
            pb.line_to(cx, cy + u * 0.95);
            traco(px, pb);
        }
        Item::Separador => {}
    }
}
