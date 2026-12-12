# wclear

Português (Brasil) | [English](README.md)

Libera espaço em disco no Windows. Roda os mesmos módulos da Limpeza de Disco do Windows (`cleanmgr.exe`) e também limpa caches de navegadores e aplicativos, sessões antigas de assistentes de IA e restos de programas desinstalados, inclusive no registro.

![wclear depois da análise, com os itens agrupados por área e a barra de ferramentas no topo](docs/screenshot-pt-BR.png)

## Como usar

Ao abrir, o wclear analisa o computador. A barra fina no topo, à esquerda, mostra o progresso e, logo abaixo, o percentual, a contagem de itens (por exemplo 12/40) e o item que está sendo analisado. A barra anda no ritmo que cada item levou na análise anterior, então um item lento ocupa uma parte maior dela. Na primeira vez o wclear ainda não conhece esses tempos e usa uma estimativa. A lista embaixo mostra cada item com o espaço que ele vai liberar, atualizado durante a análise. Itens sem nada para limpar saem da lista assim que são analisados.

A caixa "Marcar todos", acima da lista, marca ou desmarca todos os itens de uma vez e mostra quantos estão marcados. O título de cada grupo também é uma caixa, que vale só para aquele grupo. Um traço indica que só parte dos itens está marcada.

Itens que precisam de administrador, como `C:\Windows\Temp` ou os logs do Windows, mostram "Precisa de administrador" no lugar do tamanho. Assim a lista só promete o espaço que o wclear consegue liberar de fato.

Os botões da barra superior mostram só ícones; passe o mouse sobre um para ver o que ele faz. O botão de excluir (🗑) só fica ativo quando a análise termina. Ele apaga os itens marcados e usa a mesma barra e o mesmo texto para mostrar o andamento. Durante a exclusão, a barra conta os arquivos processados, não os bytes, porque apagar um arquivo pequeno leva quase o mesmo tempo que apagar um grande. No fim, cada item mostra quanto liberou de verdade. Nos itens da Limpeza de Disco do Windows, o wclear mede de novo depois de limpar, porque alguns dizem que terminaram e deixam arquivos para trás. Dois casos podem deixar algo para trás, e os dois aparecem em laranja, com a explicação ao passar o mouse:

- "em uso ou bloqueados": um programa aberto estava usando os arquivos. Feche o programa e analise de novo.
- "alterados após a análise": o arquivo foi gravado de novo depois da análise, e o wclear o manteve por segurança.

Também na barra superior:

- ⟳ refaz a análise.
- 🕑 N dias: idade mínima das sessões de IA apagadas. O padrão é 15 dias. Mudar o valor refaz a análise.
- 🛡 (abrir como administrador): reabre o wclear com permissão de administrador. Sem ela, alguns itens da Limpeza de Disco (Windows Update, instalações anteriores do Windows, despejos de memória do sistema) e as entradas do registro em `HKLM` ficam de fora.
- ☀/🌙 alterna entre os temas claro e escuro, e 🌐 escolhe o idioma.

A barra inferior mostra o total selecionado e, depois da limpeza, o espaço liberado.

Como os outros apps da pasta raiz do instalador, o wclear está no `PATH`. Dá para abrir com `wclear` em qualquer terminal.

## O que é limpo

| Grupo | Itens |
|---|---|
| Limpeza de Disco do Windows | Todos os manipuladores registrados em `HKLM\...\Explorer\VolumeCaches`, chamados pela mesma interface COM (`IEmptyVolumeCache2`) que o `cleanmgr.exe` usa. A pasta Downloads fica de fora, e também "Arquivos Temporários": ele conta arquivos somente leitura (objetos do Git, por exemplo) sem apagá-los, então o wclear limpa essas pastas por conta própria no grupo Sistema. |
| Sistema | Temporários com mais de 1 dia em `%TEMP%`, `Windows\Temp` e `Windows\SystemTemp` (inclusive os somente leitura), despejos de memória de programas, relatórios de erro do usuário, logs do Windows com mais de 7 dias (inclusive `Windows\Logs` e `System32\LogFiles`), fragmentos do Chkdsk, cache de certificados, temporários de apps da Store, imagens de notificações, instaladores de driver de vídeo extraídos. Desmarcados por padrão: cache de shaders da placa de vídeo e Prefetch com mais de 14 dias. |
| Sessões de IA | Claude Code (`~\.claude`: sessões em `projects`, `file-history`, `session-env`, `todos`, `shell-snapshots`, `debug`; a pasta `memory` é mantida), Codex, Gemini CLI, GitHub Copilot CLI (sessões abertas são puladas) e chats do VS Code. |
| Navegadores | Só o cache de Chrome, Edge, Brave, Vivaldi, Chromium, Opera, Opera GX e Firefox. Cookies, histórico e senhas ficam. |
| Aplicativos | Cache e logs de Claude, Cursor, Windsurf, VS Code, Discord, Slack, Teams, Notion, Postman, Obsidian, WhatsApp, Spotify e Steam. |
| Ferramentas de desenvolvimento | Cache de pacotes de npm, Yarn, pnpm, Bun, pip, uv, NuGet, Go, Cargo, Gradle e TypeScript, e logs antigos do JetBrains. Desmarcados por padrão, porque são baixados de novo no próximo build. |
| Restos de programas desinstalados | Pastas vazias em Program Files, AppData e ProgramData, e atalhos do Menu Iniciar que apontam para programas que não existem mais. Atalhos quebrados da Área de Trabalho ficam desmarcados. |
| Registro do Windows | Entradas de programas desinstalados em "Aplicativos instalados", App Paths, inicialização (`Run`), MuiCache, SharedDLLs e associações em `Classes\Applications` que apontam para arquivos que não existem mais. |

## Segurança

- Links simbólicos e junções nunca são seguidos nem apagados.
- Pastas como a raiz do disco, `C:\Windows`, o perfil do usuário, Documentos e Downloads nunca são varridas inteiras, mesmo que uma regra peça.
- Um arquivo achado por dois itens é contado e apagado só uma vez.
- Uma entrada de registro só é apagada quando o arquivo para o qual ela aponta não existe e o disco desse arquivo está presente. Assim, um programa num pendrive desconectado não é considerado removido. Entradas do Windows Installer (MSI), componentes do sistema e DLLs dentro de `C:\Windows` ficam de fora.
- Antes de apagar, cada chave do registro é exportada com `reg.exe export` para `%LOCALAPPDATA%\my-tools\wclear\backups\<data-hora>`. Se a exportação falhar, a entrada não é apagada. Para desfazer, dê dois cliques no `.reg`.
- Os arquivos apagados não vão para a Lixeira.

## Configuração

As opções ficam em `wclear.config.json`, na mesma pasta do executável, e são gravadas ao fechar a janela.

| Chave | Padrão | Significado |
|---|---|---|
| `language` | `"pt-BR"` | Idioma da interface: `"pt-BR"` ou `"en"`. |
| `dark` | `null` | Tema escuro. `null` segue o sistema. |
| `session_days` | `15` | Sessões de IA sem uso há mais dias que isso são apagadas (1 a 365). |
| `selection` | `{}` | Caixas que você mudou, pelo id do item. Itens fora da lista usam o padrão. |
| `timings` | `{}` | Quanto cada item levou na última análise, em milissegundos. A barra de progresso usa esse valor. |
| `window` | `null` | Última posição e tamanho da janela, e se estava maximizada. Se esse lugar não estiver mais em nenhum monitor, a janela abre centralizada. |

Se a pasta não aceitar escrita, o arquivo vai para `%APPDATA%\my-tools\wclear\wclear.config.json`.

## Compilar

Precisa do Rust (https://rustup.rs). Na raiz do repositório:

```powershell
cargo run --release -p wclear
```

```powershell
cargo test -p wclear
```

Para ver o que seria limpo neste computador, sem apagar nada:

```powershell
cargo test -p wclear -- --ignored --nocapture scan_report
```

O executável fica em `target/release/wclear.exe`.

## Dependências

| Crate | Uso | Licença |
|---|---|---|
| [eframe / egui](https://github.com/emilk/egui) | Interface gráfica (OpenGL) | MIT ou Apache-2.0 |
| [windows](https://github.com/microsoft/windows-rs) | COM da Limpeza de Disco, registro, atalhos e elevação | MIT ou Apache-2.0 |
| [serde_json](https://github.com/serde-rs/json) | Arquivo de configuração | MIT ou Apache-2.0 |

## Estrutura

- `src/main.rs`: cria a janela.
- `src/app.rs`: interface, lista e botões.
- `src/engine.rs`: thread de trabalho que analisa e limpa.
- `src/volcache.rs`: manipuladores da Limpeza de Disco do Windows.
- `src/fsrule.rs`: regras de arquivos, filtro por idade e travas de segurança.
- `src/rules.rs`: itens de sistema, IA, navegadores, aplicativos e ferramentas de desenvolvimento.
- `src/leftovers.rs`: pastas vazias e atalhos quebrados.
- `src/registry.rs`: entradas órfãs do registro e backup.
- `src/elevate.rs`: detecção e pedido de administrador.
- `src/config.rs`: arquivo de configuração.
