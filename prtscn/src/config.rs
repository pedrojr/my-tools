//! Configuração persistida em `prtscn.config.json`, na mesma pasta do executável.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Laranja da paleta da barra.
pub const COR_PADRAO: &str = "#F97316";

/// O que o Ctrl + PrtScn captura.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TelaInteira {
    /// Só o monitor onde o mouse está.
    MonitorAtivo,
    /// Todos os monitores juntos.
    TodosMonitores,
}

/// O que aparece dentro da área selecionada.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FundoSelecao {
    /// O print da tela.
    Transparente,
    /// Fundo cinza liso, para desenhar do zero.
    Cinza,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Idioma da interface (`"pt-BR"` ou `"en"`).
    pub language: common::Lang,
    /// Pasta onde os prints são salvos.
    pub pasta_padrao: PathBuf,
    /// Copia a imagem para a área de transferência ao salvar.
    pub copiar_para_area_de_transferencia: bool,
    /// Mostra uma notificação na bandeja depois de salvar.
    pub notificar_ao_salvar: bool,
    /// Barra de ferramentas sempre aberta (fixa). Guarda o último estado do botão.
    pub barra_fixa: bool,
    /// Fundo da área selecionada. Guarda o último estado do botão.
    pub fundo_selecao: FundoSelecao,
    /// Cor ativa no formato `#RRGGBB`.
    pub cor: String,
    /// Tamanho do texto em pixels (antes da escala do monitor).
    pub tamanho_texto: f32,
    /// Espessura do traço em pixels (antes da escala do monitor).
    pub espessura: f32,
    /// Comportamento do Ctrl + PrtScn.
    pub tela_inteira: TelaInteira,
    /// Prefixo do nome dos arquivos.
    pub prefixo_arquivo: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            language: common::Lang::default(),
            pasta_padrao: pasta_screenshots(),
            copiar_para_area_de_transferencia: true,
            notificar_ao_salvar: true,
            barra_fixa: false,
            fundo_selecao: FundoSelecao::Transparente,
            cor: COR_PADRAO.into(),
            tamanho_texto: 20.0,
            espessura: 2.0,
            tela_inteira: TelaInteira::MonitorAtivo,
            prefixo_arquivo: "prtscn".into(),
        }
    }
}

impl Config {
    /// `prtscn.config.json` ao lado do executável. Se a pasta do executável não
    /// aceitar escrita, usa `%APPDATA%\my-tools\prtscn`.
    pub fn caminho() -> PathBuf {
        common::paths::config_file("prtscn")
    }

    /// Lê a configuração. Se o arquivo não existir, cria um com os valores padrão.
    /// Se o JSON estiver inválido, usa os padrões sem sobrescrever o arquivo.
    pub fn carregar() -> Self {
        match std::fs::read_to_string(Self::caminho()) {
            Ok(texto) => serde_json::from_str::<Self>(&texto).unwrap_or_default().validada(),
            Err(_) => {
                let cfg = Self::default();
                cfg.salvar();
                cfg
            }
        }
    }

    /// Lê a configuração só se o arquivo existir e for válido.
    pub fn carregar_existente() -> Option<Self> {
        match std::fs::read_to_string(Self::caminho()) {
            Ok(texto) => serde_json::from_str::<Self>(&texto).ok().map(Self::validada),
            Err(_) => Some(Self::default()),
        }
    }

    /// Corrige valores editados à mão que quebrariam o desenho ou o nome do arquivo.
    /// Usa os mesmos limites da barra de ferramentas.
    fn validada(mut self) -> Self {
        let padrao = Self::default();
        if !self.espessura.is_finite() {
            self.espessura = padrao.espessura;
        }
        self.espessura = self.espessura.round().clamp(1.0, 10.0);
        if !self.tamanho_texto.is_finite() {
            self.tamanho_texto = padrao.tamanho_texto;
        }
        self.tamanho_texto = self.tamanho_texto.clamp(8.0, 120.0);
        if self.pasta_padrao.as_os_str().is_empty() {
            self.pasta_padrao = padrao.pasta_padrao;
        }
        // Caracteres proibidos em nomes de arquivo do Windows viram "_".
        let prefixo: String = self
            .prefixo_arquivo
            .trim()
            .chars()
            .map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '_' } else { c })
            .collect();
        self.prefixo_arquivo = if prefixo.is_empty() { padrao.prefixo_arquivo } else { prefixo };
        if parse_hex(&self.cor).is_none() {
            self.cor = padrao.cor;
        }
        self
    }

    pub fn salvar(&self) {
        let caminho = Self::caminho();
        if let Some(pai) = caminho.parent() {
            let _ = std::fs::create_dir_all(pai);
        }
        if let Ok(texto) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(caminho, texto);
        }
    }

    /// Cor ativa como (r, g, b).
    pub fn cor_rgb(&self) -> (u8, u8, u8) {
        parse_hex(&self.cor).or_else(|| parse_hex(COR_PADRAO)).unwrap_or((0xF9, 0x73, 0x16))
    }

    pub fn fundo_cinza(&self) -> bool {
        self.fundo_selecao == FundoSelecao::Cinza
    }

    pub fn definir_cor(&mut self, (r, g, b): (u8, u8, u8)) {
        self.cor = format!("#{r:02X}{g:02X}{b:02X}");
    }
}

pub fn parse_hex(s: &str) -> Option<(u8, u8, u8)> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    Some(((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

/// Pasta padrão dos prints: `Imagens\Screenshots` do usuário, a mesma do
/// Win + PrtScn. Respeita redirecionamento (OneDrive, por exemplo). O usuário
/// pode trocar depois pelo menu da bandeja ou no `prtscn.config.json`.
fn pasta_screenshots() -> PathBuf {
    crate::win::known_folder_screenshots()
        .or_else(|| crate::win::known_folder_pictures().map(|p| p.join("Screenshots")))
        .or_else(|| std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("Pictures").join("Screenshots")))
        .unwrap_or_else(|| PathBuf::from("."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pasta_padrao_e_screenshots() {
        let cfg = Config::default();
        assert!(cfg.pasta_padrao.ends_with("Screenshots"), "{}", cfg.pasta_padrao.display());
    }

    #[test]
    fn idioma_padrao_e_portugues() {
        assert_eq!(Config::default().language, common::Lang::PtBr);
        let cfg: Config = serde_json::from_str(r#"{"language":"en"}"#).unwrap();
        assert_eq!(cfg.language, common::Lang::En);
    }
}
