# my-tools

Português (Brasil) | [English](README.md)

[![CI](https://github.com/pedrojr/my-tools/actions/workflows/ci.yml/badge.svg)](https://github.com/pedrojr/my-tools/actions/workflows/ci.yml)
[![Licença: MIT](https://img.shields.io/badge/licen%C3%A7a-MIT-blue.svg)](LICENSE)

Pequenas ferramentas para o desktop do Windows, escritas em Rust e distribuídas num único instalador. Todos os apps têm interface em português (padrão) e em inglês, e guardam as opções num `config.json` dentro da própria pasta.

## Os apps

| | App | O que faz |
| --- | --- | --- |
| <img src="json/assets/json.png" width="40" alt=""> | [JSON Formatter](json/README.pt-BR.md) | Formata, valida e compacta JSON lado a lado, com realce de sintaxe e posição do erro. |
| <img src="qrcode/assets/qrcode.png" width="40" alt=""> | [Leitor de QR Code](qrcode/README.pt-BR.md) | Lê QR Codes de imagens, da área de transferência ou da câmera, e gera novos a partir de texto. |
| <img src="prtscn/assets/prtscn.png" width="40" alt=""> | [prtscn](prtscn/README.pt-BR.md) | Substituto do Print Screen com anotações e objetos de system design (servidores, bancos, filas e outros). |
| <img src="claude-use/assets/claude-use.png" width="40" alt=""> | [claude-use](claude-use/README.pt-BR.md) | Widget redondo com o seu uso do Claude: sessão no anel externo, semana no anel interno. |
| <img src="gmeet/assets/gmeet.png" width="40" alt=""> | [gmeet](gmeet/README.pt-BR.md) | Abre cada chamada do Google Meet da agenda no perfil certo do Chrome, cinco minutos antes do início. |

### JSON Formatter

![JSON Formatter](json/docs/screenshot.png)

### Leitor de QR Code

![Leitor de QR Code](qrcode/docs/screenshot.png)

### prtscn

![prtscn](prtscn/docs/demo.png)

### claude-use

![claude-use](claude-use/docs/widget-pt-BR.png)

### gmeet

![gmeet](gmeet/docs/menu-pt-BR.png)

## Instalação

Baixe o `my-tools-setup-<versão>.exe` na [página de releases](https://github.com/pedrojr/my-tools/releases) e execute. O instalador:

- instala só para o usuário atual, sem pedir administrador, em `%LOCALAPPDATA%\Programs\my-tools`, uma pasta por app;
- deixa escolher quais apps instalar;
- pode iniciar o prtscn, o claude-use e o gmeet com o Windows;
- usa o idioma escolhido no instalador como idioma inicial dos apps.

Os executáveis não são assinados, então o SmartScreen do Windows pede confirmação na primeira vez.

Para desinstalar, use "Aplicativos instalados" nas Configurações do Windows. O desinstalador fecha os apps abertos e remove as entradas de início automático.

## Idioma e configuração

Todos os apps começam em português do Brasil. Para mudar para inglês, use o seletor de idioma na barra (JSON Formatter, Leitor de QR Code) ou o submenu "Idioma / Language" do ícone da bandeja (prtscn, claude-use, gmeet).

As opções ficam em `config.json`, ao lado de cada executável, por exemplo `%LOCALAPPDATA%\Programs\my-tools\prtscn\config.json`. Se um app rodar de uma pasta sem permissão de escrita, as opções vão para `%APPDATA%\my-tools\<app>`. O README de cada app lista as chaves.

## Compilar

Precisa de Windows e Rust (https://rustup.rs). Funciona com o toolchain MSVC ou GNU.

```powershell
git clone https://github.com/pedrojr/my-tools.git
cd my-tools
cargo build --release --workspace
```

Os executáveis ficam em `target\release`. Para gerar o instalador, instale o [Inno Setup 6](https://jrsoftware.org/isinfo.php) e rode:

```powershell
& "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" /DAppVersion=1.0.0 installer\my-tools.iss
```

O instalador é gravado em `dist\`.

## Estrutura do repositório

| Caminho | Conteúdo |
| --- | --- |
| `crates/common` | Código compartilhado: idioma, local da configuração, início com o Windows, instância única, ícone da bandeja |
| `json`, `qrcode`, `prtscn`, `claude-use`, `gmeet` | Um crate por app, cada um com o seu README |
| `installer/my-tools.iss` | Script do Inno Setup |
| `.github/workflows/ci.yml` | Formatação, lint, testes, build de release e instalador a cada push; release no GitHub para tags `v*` |

## Contribuir

Veja [CONTRIBUTING.pt-BR.md](CONTRIBUTING.pt-BR.md). Relatos de segurança seguem o [SECURITY.md](SECURITY.md).

## Licença

[MIT](LICENSE)
