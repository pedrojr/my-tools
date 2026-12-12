# Leitor de QR Code

Português (Brasil) | [English](README.md)

Aplicativo desktop que lê QR Codes de um arquivo de imagem, da área de transferência ou da câmera, e gera um novo QR Code a partir de qualquer texto.

![Leitor de QR Code](docs/screenshot-pt-BR.png)

O texto lido fica à esquerda, numa caixa que ocupa toda a altura da janela, e o QR Code gerado fica à direita.

## Funções

Os botões da barra de ferramentas mostram só ícones; passe o mouse sobre um para ver o que ele faz.

- 📂 Carregar arquivo (Ctrl+O): lê imagens PNG, JPEG, BMP, GIF, WebP e TIFF. Também dá para arrastar o arquivo para a janela ou passar o caminho na linha de comando.
- 📷 Câmera: abre a webcam e lê o código assim que ele aparece na imagem.
- 📋 Colar imagem (Ctrl+Shift+V): lê uma imagem copiada para a área de transferência, ou um arquivo copiado no Explorer.
- 🔳 Gerar QR Code (Ctrl+G): cria um QR Code com o texto da caixa. Dá para editar o texto antes de gerar.
- 💾 Salvar QR Code (Ctrl+S): salva o código gerado em PNG.
- ☀/🌙 alterna entre os temas claro e escuro, e 🌐 escolhe o idioma (português ou inglês).

Quando a imagem tem mais de um QR Code, todos são lidos, um por linha.

## Configuração

As opções ficam em `qrcode.config.json`, na mesma pasta do executável, e são gravadas ao fechar a janela.

| Chave | Padrão | Significado |
|---|---|---|
| `language` | `"pt-BR"` | Idioma da interface: `"pt-BR"` ou `"en"`. |
| `dark` | `null` | Tema escuro. `null` segue o sistema. |
| `window` | `null` | Última posição e tamanho da janela, e se estava maximizada. Se esse lugar não estiver mais em nenhum monitor, a janela abre centralizada. |
| `last_dir` | `null` | Última pasta usada para abrir e salvar. |

Se a pasta não aceitar escrita, o arquivo vai para `%APPDATA%\my-tools\qrcode\qrcode.config.json`.

## Compilar

Precisa do Rust (https://rustup.rs). Na raiz do repositório:

```powershell
cargo run --release -p qrcode-reader
```

```powershell
cargo test -p qrcode-reader
```

O executável fica em `target/release/qrcode.exe`.

## Dependências

| Crate | Uso | Licença |
|---|---|---|
| [eframe / egui](https://github.com/emilk/egui) | Interface gráfica | MIT ou Apache-2.0 |
| [rqrr](https://github.com/WanzenBug/rqrr) | Detecção e leitura de QR Code | MIT ou Apache-2.0 |
| [qrcode](https://github.com/kennytm/qrcode-rust) | Geração de QR Code | MIT ou Apache-2.0 |
| [nokhwa](https://github.com/l1npengtul/nokhwa) | Acesso à câmera | Apache-2.0 |
| [image](https://github.com/image-rs/image) | Leitura de imagens | MIT ou Apache-2.0 |
| [arboard](https://github.com/1Password/arboard) | Área de transferência | MIT ou Apache-2.0 |
| [rfd](https://github.com/PolyMeilleur/rfd) | Janelas nativas de arquivo | MIT |

## Estrutura

- `src/main.rs`: janela, barra de ferramentas e ações.
- `src/config.rs`: arquivo de configuração.
- `src/decode.rs`: leitura do QR Code, com alguns tratamentos de imagem para fotos difíceis.
- `src/generate.rs`: geração do QR Code.
- `src/camera.rs`: thread da câmera.

## Marcas

QR Code é marca registrada da DENSO WAVE INCORPORATED. Este app não tem vínculo com a DENSO WAVE.
