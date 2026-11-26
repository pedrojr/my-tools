//! Realce de sintaxe para JSON. Funciona também com JSON inválido ou incompleto,
//! já que o painel de entrada mostra o texto enquanto o usuário digita.

use eframe::egui::{
    Color32, FontId, TextFormat,
    text::{LayoutJob, TextWrapping},
};

#[derive(Clone, Copy)]
pub struct Palette {
    pub key: Color32,
    pub string: Color32,
    pub number: Color32,
    pub keyword: Color32,
    pub punct: Color32,
    pub plain: Color32,
}

impl Palette {
    pub fn for_theme(dark: bool) -> Self {
        if dark {
            Self {
                key: Color32::from_rgb(0x7d, 0xc4, 0xf5),
                string: Color32::from_rgb(0xa5, 0xd6, 0x8a),
                number: Color32::from_rgb(0xf5, 0xb3, 0x6c),
                keyword: Color32::from_rgb(0xd1, 0x9a, 0xf5),
                punct: Color32::from_rgb(0x8b, 0x93, 0xa1),
                plain: Color32::from_rgb(0xdc, 0xe1, 0xe8),
            }
        } else {
            Self {
                key: Color32::from_rgb(0x0b, 0x5c, 0xad),
                string: Color32::from_rgb(0x2f, 0x7d, 0x32),
                number: Color32::from_rgb(0xb3, 0x52, 0x00),
                keyword: Color32::from_rgb(0x8e, 0x24, 0xaa),
                punct: Color32::from_rgb(0x6b, 0x72, 0x80),
                plain: Color32::from_rgb(0x1f, 0x29, 0x37),
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Key,
    Str,
    Number,
    Keyword,
    Punct,
    Plain,
}

/// Divide o texto em trechos (início, fim, tipo).
fn tokenize(text: &str) -> Vec<(usize, usize, Kind)> {
    let bytes = text.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let start = i;
        let kind = match bytes[i] {
            b'"' => {
                i += 1;
                while i < bytes.len() {
                    match bytes[i] {
                        b'\\' => i += 2,
                        b'"' => {
                            i += 1;
                            break;
                        }
                        b'\n' => break, // string sem fechamento: para na quebra de linha
                        _ => i += 1,
                    }
                }
                i = i.min(bytes.len());
                // É chave se o próximo caractere não-branco for ':'
                let next = bytes[i..].iter().find(|b| !b.is_ascii_whitespace());
                if next == Some(&b':') { Kind::Key } else { Kind::Str }
            }
            b'-' | b'0'..=b'9' => {
                i += 1;
                while i < bytes.len()
                    && matches!(bytes[i], b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-')
                {
                    i += 1;
                }
                Kind::Number
            }
            b'{' | b'}' | b'[' | b']' | b':' | b',' => {
                i += 1;
                Kind::Punct
            }
            c if c.is_ascii_alphabetic() => {
                while i < bytes.len() && bytes[i].is_ascii_alphanumeric() {
                    i += 1;
                }
                match &text[start..i] {
                    "true" | "false" | "null" => Kind::Keyword,
                    _ => Kind::Plain,
                }
            }
            _ => {
                // Espaços e qualquer outro caractere (inclusive UTF-8 multibyte)
                i += 1;
                while i < bytes.len() && !text.is_char_boundary(i) {
                    i += 1;
                }
                Kind::Plain
            }
        };
        match tokens.last_mut() {
            Some((_, end, k)) if *k == kind && kind == Kind::Plain => *end = i,
            _ => tokens.push((start, i, kind)),
        }
    }
    tokens
}

/// Acima desse tamanho o realce é desligado para manter a edição fluida.
const MAX_HIGHLIGHT_BYTES: usize = 2 * 1024 * 1024;

pub fn layout_job(text: &str, font: FontId, palette: Palette) -> LayoutJob {
    let mut job = LayoutJob {
        wrap: TextWrapping::no_max_width(),
        ..Default::default()
    };
    let fmt = |color| TextFormat::simple(font.clone(), color);

    if text.len() > MAX_HIGHLIGHT_BYTES {
        job.append(text, 0.0, fmt(palette.plain));
        return job;
    }

    for (start, end, kind) in tokenize(text) {
        let color = match kind {
            Kind::Key => palette.key,
            Kind::Str => palette.string,
            Kind::Number => palette.number,
            Kind::Keyword => palette.keyword,
            Kind::Punct => palette.punct,
            Kind::Plain => palette.plain,
        };
        job.append(&text[start..end], 0.0, fmt(color));
    }
    job
}

/// Guarda o último resultado para não refazer o realce a cada frame.
#[derive(Default)]
pub struct Memo {
    key: Option<(u64, bool, u32)>,
    job: Option<LayoutJob>,
}

impl Memo {
    pub fn get(&mut self, text: &str, font: FontId, dark: bool) -> LayoutJob {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut h = DefaultHasher::new();
        text.hash(&mut h);
        let key = (h.finish(), dark, font.size.to_bits());
        if self.key != Some(key) || self.job.is_none() {
            self.job = Some(layout_job(text, font, Palette::for_theme(dark)));
            self.key = Some(key);
        }
        self.job.clone().unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(text: &str) -> Vec<(&str, Kind)> {
        tokenize(text)
            .into_iter()
            .map(|(s, e, k)| (&text[s..e], k))
            .collect()
    }

    #[test]
    fn distingue_chave_de_valor() {
        let t = kinds(r#"{"a": "b", "n": -1.5e3, "ok": true}"#);
        assert!(t.contains(&(r#""a""#, Kind::Key)));
        assert!(t.contains(&(r#""b""#, Kind::Str)));
        assert!(t.contains(&("-1.5e3", Kind::Number)));
        assert!(t.contains(&("true", Kind::Keyword)));
    }

    #[test]
    fn cobre_o_texto_inteiro_mesmo_invalido() {
        for text in [r#"{"a": "sem fim"#, "ção ☃ {", r#""esc\"#, "{\"x\n: 1"] {
            let joined: String = tokenize(text)
                .into_iter()
                .map(|(s, e, _)| &text[s..e])
                .collect();
            assert_eq!(joined, text);
        }
    }
}
