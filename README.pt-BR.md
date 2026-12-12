# my-tools

Português (Brasil) | [English](README.md)

[![CI](https://github.com/pedrojr/my-tools/actions/workflows/ci.yml/badge.svg)](https://github.com/pedrojr/my-tools/actions/workflows/ci.yml)
[![Licença: MIT](https://img.shields.io/badge/licen%C3%A7a-MIT-blue.svg)](LICENSE)

Pequenas ferramentas para o desktop do Windows, escritas em Rust e distribuídas num único instalador. Todos os apps têm interface em português (padrão) e em inglês, e guardam as opções no próprio `<app>.config.json`, ao lado do executável.

## Os apps

| | App | O que faz |
| --- | --- | --- |
| <img src="json/assets/json.png" width="40" alt=""> | [JSON Formatter](json/README.pt-BR.md) | Formata, valida e compacta JSON lado a lado, com realce de sintaxe e posição do erro. |
| <img src="qrcode/assets/qrcode.png" width="40" alt=""> | [Leitor de QR Code](qrcode/README.pt-BR.md) | Lê QR Codes de imagens, da área de transferência ou da câmera, e gera novos a partir de texto. |
| <img src="prtscn/assets/prtscn.png" width="40" alt=""> | [prtscn](prtscn/README.pt-BR.md) | Substituto do Print Screen com anotações e objetos de system design (servidores, bancos, filas e outros). |
| <img src="claude-use/assets/claude-use.png" width="40" alt=""> | [claude-use](claude-use/README.pt-BR.md) | Widget redondo com o seu uso do Claude: sessão no anel externo, semana no anel interno. |
| <img src="wclear/assets/wclear.png" width="40" alt=""> | [wclear](wclear/README.pt-BR.md) | Libera espaço em disco: Limpeza de Disco do Windows, temporários, caches de navegadores e apps, sessões antigas de IA e restos de programas desinstalados. |
| <img src="gmeet/assets/gmeet.png" width="40" alt=""> | [gmeet](gmeet/README.pt-BR.md) | Abre cada chamada do Google Meet da agenda no perfil certo do Chrome, cinco minutos antes do início. |

### JSON Formatter

![JSON Formatter](json/docs/screenshot-pt-BR.png)

### Leitor de QR Code

![Leitor de QR Code](qrcode/docs/screenshot-pt-BR.png)

### prtscn

![prtscn](prtscn/docs/demo-pt-BR.png)

### claude-use

![claude-use](claude-use/docs/widget.png)

### wclear

![wclear](wclear/docs/screenshot-pt-BR.png)

### gmeet

![gmeet](gmeet/docs/menu-pt-BR.png)

## Instalação

Baixe o `my-tools-setup-<versão>.exe` na [página de releases](https://github.com/pedrojr/my-tools/releases) e execute. O instalador:

- instala só para o usuário atual, sem pedir administrador, em `%LOCALAPPDATA%\Programs\my-tools`. JSON Formatter, Leitor de QR Code, claude-use e wclear ficam nessa pasta, que entra no `PATH` para você rodar `jsonf`, `qrcode`, `claude-use` e `wclear` de qualquer terminal; prtscn e gmeet ficam em subpastas próprias;
- deixa escolher quais apps instalar;
- pode iniciar o prtscn, o claude-use e o gmeet com o Windows;
- usa o idioma escolhido no instalador como idioma inicial dos apps.

### Se o Windows bloquear o instalador

O instalador e os apps não têm assinatura digital. O Windows e alguns antivírus desconfiam de arquivos sem assinatura baixados da internet, então pode aparecer uma destas situações:

1. "O Windows protegeu o computador" (SmartScreen): clique em **Mais informações** e depois em **Executar assim mesmo**.
2. O navegador bloqueia o download: mantenha o arquivo pela lista de downloads (no Edge e no Chrome, menu "..." ao lado do arquivo, depois **Manter**).
3. O arquivo não abre ou os apps não iniciam depois de instalar: clique com o botão direito no instalador, abra **Propriedades**, marque **Desbloquear** e clique em **OK**. No PowerShell dá para fazer o mesmo com:

   ```powershell
   Unblock-File .\my-tools-setup-<versão>.exe
   ```

4. O antivírus coloca um arquivo em quarentena: restaure o arquivo pelo antivírus e crie uma exceção para `%LOCALAPPDATA%\Programs\my-tools`.

Se preferir não confiar em um binário pronto, compile os apps a partir do código (veja abaixo). A página de releases mostra o commit de onde cada instalador foi gerado.

Para desinstalar, use "Aplicativos instalados" nas Configurações do Windows. O desinstalador fecha os apps abertos, remove as entradas de início automático e tira a pasta do `PATH`.

## Idioma e configuração

Todos os apps começam em português do Brasil. Para mudar para inglês, use o seletor de idioma na barra (JSON Formatter, Leitor de QR Code, wclear) ou o submenu "Idioma / Language" do ícone da bandeja (prtscn, claude-use, gmeet).

As opções ficam em `<app>.config.json`, ao lado de cada executável, por exemplo `%LOCALAPPDATA%\Programs\my-tools\wclear.config.json` ou `%LOCALAPPDATA%\Programs\my-tools\prtscn\prtscn.config.json`. Como vários apps dividem a pasta raiz, cada arquivo leva o nome do app. Ao atualizar da versão 1.0.0, o instalador renomeia os `config.json` antigos. Se um app rodar de uma pasta sem permissão de escrita, as opções vão para `%APPDATA%\my-tools\<app>`. O README de cada app lista as chaves.

## Compilar

Precisa de Windows e Rust 1.95 ou mais recente (https://rustup.rs). Funciona com o toolchain MSVC ou GNU.

```powershell
git clone https://github.com/pedrojr/my-tools.git
cd my-tools
cargo build --release --workspace
```

Os executáveis ficam em `target\release`. Para gerar o instalador, instale o [Inno Setup 6](https://jrsoftware.org/isinfo.php) e rode:

```powershell
& "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" /DAppVersion=1.3.0 installer\my-tools.iss
```

O instalador é gravado em `dist\`.

## Estrutura do repositório

| Caminho | Conteúdo |
| --- | --- |
| `crates/common` | Código compartilhado: idioma, local da configuração, início com o Windows, instância única, ícone da bandeja |
| `json`, `qrcode`, `prtscn`, `claude-use`, `gmeet`, `wclear` | Um crate por app, cada um com o seu README |
| `installer/my-tools.iss` | Script do Inno Setup |
| `.github/workflows/ci.yml` | Formatação, lint, testes, build de release e instalador a cada push; release no GitHub para tags `v*` |
| `docs` | Guia do mantenedor (em inglês) sobre o cliente OAuth do Google para o gmeet |

## Contribuir

Veja [CONTRIBUTING.pt-BR.md](CONTRIBUTING.pt-BR.md). Relatos de segurança seguem o [SECURITY.md](SECURITY.md).

## Privacidade

Os apps não coletam telemetria. Só o claude-use (com a Anthropic) e o gmeet (com o Google) usam a rede, e só para mostrar os seus próprios dados. Detalhes em [PRIVACY.pt-BR.md](PRIVACY.pt-BR.md).

## Licença

[MIT](LICENSE)

## Marcas

O my-tools é um projeto independente, sem vínculo, endosso ou patrocínio da Anthropic, do Google ou da Microsoft. Claude e Claude Code são marcas da Anthropic, PBC. Google, Google Agenda, Google Meet e Chrome são marcas da Google LLC. Windows é marca da Microsoft Corporation. QR Code é marca registrada da DENSO WAVE INCORPORATED. Outros nomes pertencem aos seus donos e aparecem aqui só para dizer com qual produto cada app funciona.
