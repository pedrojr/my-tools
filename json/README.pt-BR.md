# JSON Formatter

Português (Brasil) | [English](README.md)

Aplicativo desktop para formatar JSON. Você cola o JSON no painel da esquerda e a versão formatada aparece na direita enquanto digita.

![JSON Formatter](docs/screenshot-pt-BR.png)

## Funções

Painel da esquerda (entrada):

- Compactar: remove espaços, tabs e quebras de linha fora das strings.
- Abrir: carrega um arquivo `.json`. Também dá para arrastar o arquivo para a janela ou passar o caminho na linha de comando.
- Limpar, Copiar e Salvar.

Painel da direita (saída formatada): Limpar, Copiar e Salvar.

Na barra superior você escolhe a indentação (2 espaços, 4 espaços ou Tab), o tamanho da fonte do editor, o tema claro ou escuro e o idioma da interface (português ou inglês).

A divisória entre os painéis pode ser arrastada. Um duplo clique nela volta para 50/50.

Quando o JSON é inválido, a barra de status mostra a linha, a coluna e o motivo do erro. A saída anterior continua na tela até a entrada ficar válida de novo.

A ordem das chaves é mantida e números grandes não perdem precisão (`123456789012345678901234567890` sai igual).

## Configuração

As opções ficam em `json.config.json`, na mesma pasta do executável, e são gravadas ao fechar a janela.

| Chave | Padrão | Significado |
|---|---|---|
| `language` | `"pt-BR"` | Idioma da interface: `"pt-BR"` ou `"en"`. |
| `dark` | `null` | Tema escuro. `null` segue o sistema. |
| `font_size` | `14.0` | Tamanho da fonte do editor (9 a 28). |
| `indent` | `"spaces2"` | `"spaces2"`, `"spaces4"` ou `"tab"`. |
| `split` | `0.5` | Fração da largura ocupada pelo painel da esquerda. |
| `window` | `null` | Última posição e tamanho da janela, e se estava maximizada. Se esse lugar não estiver mais em nenhum monitor, a janela abre centralizada. |

Se a pasta não aceitar escrita, o arquivo vai para `%APPDATA%\my-tools\json\json.config.json`.

## Compilar

Precisa do Rust (https://rustup.rs). Na raiz do repositório:

```powershell
cargo run --release -p json-formatter
```

```powershell
cargo test -p json-formatter
```

O executável fica em `target/release/json-formatter.exe`.

## Dependências

| Crate | Uso | Licença |
|---|---|---|
| [eframe / egui](https://github.com/emilk/egui) | Interface gráfica (OpenGL) | MIT ou Apache-2.0 |
| [serde_json](https://github.com/serde-rs/json) | Leitura e formatação | MIT ou Apache-2.0 |
| [rfd](https://github.com/PolyMeilleur/rfd) | Janelas nativas de abrir e salvar | MIT |

## Estrutura

- `src/main.rs`: cria a janela.
- `src/app.rs`: interface, painéis, divisória e ações dos botões.
- `src/config.rs`: arquivo de configuração.
- `src/json.rs`: formatar, compactar e tradução das mensagens de erro.
- `src/highlight.rs`: realce de sintaxe. Acima de 2 MB o realce é desligado para a edição continuar fluida.
