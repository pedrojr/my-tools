//! JSON operations: pretty print and compact.

use common::{Lang, tr};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use serde_json::ser::{PrettyFormatter, Serializer};

/// Indentation used by the formatted output.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Indent {
    #[default]
    Spaces2,
    Spaces4,
    Tab,
}

impl Indent {
    pub const ALL: [Indent; 3] = [Indent::Spaces2, Indent::Spaces4, Indent::Tab];

    pub fn label(self) -> &'static str {
        match self {
            Indent::Spaces2 => tr("2 espaços", "2 spaces"),
            Indent::Spaces4 => tr("4 espaços", "4 spaces"),
            Indent::Tab => "Tab",
        }
    }

    fn bytes(self) -> &'static [u8] {
        match self {
            Indent::Spaces2 => b"  ",
            Indent::Spaces4 => b"    ",
            Indent::Tab => b"\t",
        }
    }
}

/// Parse error with its position (line and column start at 1).
/// `message` keeps serde_json's English text; it is translated when shown.
#[derive(Debug, Clone, PartialEq)]
pub struct ParseError {
    pub message: String,
    pub line: usize,
    pub column: usize,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let msg = match Lang::current() {
            Lang::PtBr => translate(&self.message),
            Lang::En => self.message.clone(),
        };
        write!(f, "{} {}, {} {}: {}", tr("Linha", "Line"), self.line, tr("coluna", "column"), self.column, msg)
    }
}

fn parse(input: &str) -> Result<Value, ParseError> {
    // Notepad and other editors start UTF-8 files with a BOM, which is not JSON.
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    serde_json::from_str(input).map_err(|e| {
        // serde_json ends the message with " at line X column Y"; that part is dropped.
        let full = e.to_string();
        let message = full.rsplit_once(" at line ").map(|(msg, _)| msg.to_string()).unwrap_or(full);
        ParseError { message, line: e.line(), column: e.column() }
    })
}

/// Translates the most common serde_json errors to Portuguese. Others stay in English.
fn translate(msg: &str) -> String {
    const TABLE: &[(&str, &str)] = &[
        ("EOF while parsing an object", "o JSON terminou antes de fechar um objeto"),
        ("EOF while parsing a list", "o JSON terminou antes de fechar uma lista"),
        ("EOF while parsing a string", "o JSON terminou antes de fechar uma string"),
        ("EOF while parsing a value", "o JSON terminou antes de um valor"),
        ("expected `:`", "esperado `:`"),
        ("expected `,` or `}`", "esperado `,` ou `}`"),
        ("expected `,` or `]`", "esperado `,` ou `]`"),
        ("expected value", "valor esperado"),
        ("expected ident", "palavra inválida (use true, false ou null)"),
        ("key must be a string", "a chave precisa ser uma string entre aspas"),
        ("trailing comma", "vírgula sobrando no final"),
        ("trailing characters", "há caracteres depois do fim do JSON"),
        ("invalid number", "número inválido"),
        ("invalid escape", "sequência de escape inválida"),
        (
            "control character (\\u0000-\\u001F) found while parsing a string",
            "caractere de controle dentro de uma string",
        ),
    ];
    TABLE.iter().find(|(en, _)| *en == msg).map(|(_, pt)| pt.to_string()).unwrap_or_else(|| msg.to_string())
}

/// Formata o JSON com a indentação escolhida. A ordem das chaves é preservada.
pub fn format(input: &str, indent: Indent) -> Result<String, ParseError> {
    let value = parse(input)?;
    let mut out = Vec::with_capacity(input.len() * 2);
    let formatter = PrettyFormatter::with_indent(indent.bytes());
    let mut ser = Serializer::with_formatter(&mut out, formatter);
    value.serialize(&mut ser).expect("serializar um Value em memória não falha");
    Ok(String::from_utf8(out).expect("serde_json sempre gera UTF-8"))
}

/// Remove espaços, tabs e quebras de linha fora das strings.
pub fn compact(input: &str) -> Result<String, ParseError> {
    let value = parse(input)?;
    Ok(serde_json::to_string(&value).expect("serializar um Value em memória não falha"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_a_leading_bom() {
        assert_eq!(compact("\u{feff}{ \"a\": 1 }").unwrap(), r#"{"a":1}"#);
    }

    #[test]
    fn formata_com_dois_espacos() {
        let out = format(r#"{"a":1,"b":[true,null]}"#, Indent::Spaces2).unwrap();
        assert_eq!(out, "{\n  \"a\": 1,\n  \"b\": [\n    true,\n    null\n  ]\n}");
    }

    #[test]
    fn formata_com_tab() {
        let out = format(r#"{"a":1}"#, Indent::Tab).unwrap();
        assert_eq!(out, "{\n\t\"a\": 1\n}");
    }

    #[test]
    fn preserva_ordem_das_chaves() {
        let out = compact(r#"{"z":1,"a":2,"m":3}"#).unwrap();
        assert_eq!(out, r#"{"z":1,"a":2,"m":3}"#);
    }

    #[test]
    fn compacta_mantendo_espacos_dentro_de_strings() {
        let input = "{\n  \"nome\" :  \"João  da Silva\",\n\t\"x\": [ 1 , 2 ]\n}";
        assert_eq!(compact(input).unwrap(), r#"{"nome":"João  da Silva","x":[1,2]}"#);
    }

    #[test]
    fn preserva_numeros_grandes() {
        let input = r#"{"id": 123456789012345678901234567890, "pi": 3.14159265358979323846}"#;
        assert_eq!(compact(input).unwrap(), r#"{"id":123456789012345678901234567890,"pi":3.14159265358979323846}"#);
    }

    #[test]
    fn erro_informa_linha_e_coluna() {
        let err = format("{\n  \"a\": 1,\n  \"b\" 2\n}", Indent::Spaces2).unwrap_err();
        assert_eq!(err.line, 3);
        assert_eq!(err.column, 7);
        assert_eq!(err.message, "expected `:`");
        assert_eq!(translate(&err.message), "esperado `:`");
    }
}
