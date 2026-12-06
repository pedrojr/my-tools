# prtscn

Português (Brasil) | [English](README.md)

Substituto do Print Screen do Windows. Fica na bandeja do sistema, intercepta a tecla PrtScn e abre uma tela de seleção com ferramentas de anotação e objetos para desenhar fluxos de system design.

![Área selecionada com um fluxo de system design desenhado e a lista de objetos aberta na barra do topo](docs/demo-pt-BR.png)

## Atalhos globais

| Tecla | O que faz |
| --- | --- |
| `PrtScn` | Congela o monitor onde está o mouse, escurece a tela e abre a seleção de área |
| `Ctrl + PrtScn` | Salva a tela inteira direto na pasta padrão (e copia para a área de transferência) |

Com mais de um monitor, a seleção abre no monitor em que o mouse está. `Alt + PrtScn` e `Win + PrtScn` também abrem a seleção. Com a seleção já aberta, `PrtScn` e `Ctrl + PrtScn` não capturam de novo: só trazem a seleção para a frente, se ela tiver ficado atrás de outra janela.

## Como usar

1. Aperte `PrtScn` e arraste para marcar a área.
2. Desenhe direto sobre a área ou escolha uma ferramenta na barra do topo.
3. Aperte `Enter` (ou `Ctrl + S`) para salvar na pasta padrão. `Ctrl + C` só copia.

Arrastar fora da área marcada começa uma nova seleção; as anotações continuam no lugar. As bolinhas nas bordas redimensionam a área.

### Esc

- Sem nenhum item da barra ativo, um `Esc` cancela o print.
- Com um item ativo (lápis, seta, um objeto etc.), o primeiro `Esc` desativa o item e volta ao desenho livre. O segundo cancela.
- Se um popup estiver aberto ou um texto estiver em edição, o `Esc` fecha o popup ou termina a edição antes.

## Barra de ferramentas

Fica centralizada no topo do monitor. Aparece por um instante ao abrir e depois recolhe numa alça; passe o mouse no topo para abrir de novo. O alfinete no fim da barra deixa ela fixa. A escolha fica salva e também pode ser trocada pelo menu da bandeja.

Os grupos da barra, da esquerda para a direita: seleção; ferramentas de desenho (lápis a retângulo); espessura da linha; texto e tamanho da fonte; cor; objetos; desfazer e refazer; copiar e salvar; fundo e fixar.

| Item | Atalho | Observação |
| --- | --- | --- |
| Selecionar e mover | `V` | Arraste para mover. `Delete` apaga. A roda do mouse aumenta ou diminui o item |
| Lápis | `P` | Desenho livre. É o modo padrão quando nada está ativo |
| Linha | `L` | `Shift` trava em 0°, 45° e 90° |
| Seta | `A` | `Shift` trava em 0°, 45° e 90° |
| Retângulo arredondado | `R` | `Shift` desenha um quadrado |
| Retângulo | `Q` | Cantos retos |
| Espessura | `[` / `]` | De 1 a 10 px (padrão 2). Vale para traços novos e para o traço selecionado |
| Texto | `T` | Clique e digite. `Enter` termina, `Shift + Enter` quebra linha, `Ctrl + V` cola |
| Tamanho do texto | `+` / `-` | Vale para textos novos e para o texto ou objeto selecionado |
| Cor ativa | | Doze cores, com laranja como padrão. Mudar a cor também recolore o item selecionado |
| Objetos | `O` | Abre a lista de objetos de system design |
| Desfazer / Refazer | `Ctrl + Z` / `Ctrl + Y` | |
| Copiar | `Ctrl + C` | Copia a área e fecha |
| Salvar | `Enter` ou `Ctrl + S` | Pasta padrão |
| Salvar em outra pasta | `Ctrl + Shift + S` | Abre o diálogo "Salvar como" |
| Fundo | `G` | Troca o print dentro da seleção por um fundo cinza liso, para desenhar do zero. A escolha fica salva |
| Fixar | | Mantém a barra aberta. A escolha fica salva |

A roda do mouse também muda a espessura do traço, de 1 a 10 (ou o tamanho do texto com a ferramenta Texto). O botão direito descarta o traço em andamento.

## Objetos de system design

Usuário, Navegador, Mobile, CDN, Firewall, Load balancer, API Gateway, Servidor, Serviço, Função, Container, Nuvem, Banco de dados, Cache, Storage, Fila, Eventos e Monitoramento.

Escolha um objeto na lista e clique na área para colocá-lo. Depois disso a ferramenta Selecionar fica ativa, com o objeto novo selecionado, e você já pode arrastá-lo. Para colocar outro, abra a lista de novo.

Cada objeto entra com o nome do tipo como rótulo. Clique duplo no objeto para trocar o rótulo; o primeiro caractere digitado substitui o nome padrão. Use as setas e linhas para ligar os objetos.

## Bandeja do sistema

Clique no ícone para capturar. O botão direito abre o menu:

- Capturar área / Capturar tela inteira
- Abrir pasta dos prints
- Escolher pasta padrão
- Barra de ferramentas fixa
- Fundo cinza na seleção
- Abrir arquivo de configuração
- Iniciar com o Windows
- Idioma (português ou inglês)
- Sair

## Configuração

O arquivo `prtscn.config.json` fica na mesma pasta do `prtscn.exe` e é criado na primeira execução. Se essa pasta não aceitar escrita (por exemplo, dentro de `Program Files`), o arquivo vai para `%APPDATA%\my-tools\prtscn\prtscn.config.json`.

```json
{
  "language": "pt-BR",
  "pasta_padrao": "C:\\Users\\voce\\Pictures\\Screenshots",
  "copiar_para_area_de_transferencia": true,
  "notificar_ao_salvar": true,
  "barra_fixa": false,
  "fundo_selecao": "transparente",
  "cor": "#F97316",
  "tamanho_texto": 20.0,
  "espessura": 2.0,
  "tela_inteira": "monitor_ativo",
  "prefixo_arquivo": "prtscn"
}
```

- `pasta_padrao` começa em `Imagens\Screenshots`, a mesma pasta que o Windows usa no Win + PrtScn. Dá para trocar pelo menu da bandeja ("Escolher pasta padrão") ou aqui.
- `language` aceita `pt-BR` (padrão) ou `en`. Também muda pelo menu da bandeja.
- `tela_inteira` aceita `monitor_ativo` ou `todos_monitores`.
- `fundo_selecao` aceita `transparente` (o print) ou `cinza`.
- Os arquivos são salvos como `prtscn_AAAA-MM-DD_HH-MM-SS.png`.
- Cor, tamanho do texto, espessura, fundo e barra fixa são atualizados quando você muda esses valores pela barra.
- Valores fora da faixa são corrigidos ao ler o arquivo: espessura de 1 a 10, tamanho do texto de 8 a 120. Caracteres proibidos no prefixo viram `_`.

## Instalação

O prtscn faz parte do instalador do my-tools (veja o [README principal](../README.pt-BR.md)). Também dá para compilar e executar o `prtscn.exe` sozinho. Para abrir junto com o Windows, marque "Iniciar com o Windows" no menu da bandeja.

Sem privilégios de administrador, o prtscn grava o início na chave `Run` do usuário. Se o exe estiver marcado para executar como administrador (assim o PrtScn funciona mesmo com uma janela elevada em primeiro plano), o Windows ignora a chave `Run` no logon. Nesse caso o prtscn cria uma tarefa agendada chamada `prtscn`, que abre o programa elevado no logon sem pedir o UAC. Para desligar a opção depois, abra o prtscn como administrador.

O Windows 11 pode abrir a Ferramenta de Captura com o PrtScn. O prtscn intercepta a tecla antes disso, mas se a ferramenta ainda abrir, desligue em Configurações > Acessibilidade > Teclado > "Usar a tecla Print Screen para abrir a captura de tela".

## Compilar

Precisa do Rust 1.95 ou mais recente (rustup). Compila com o toolchain MSVC ou GNU (`x86_64-pc-windows-gnu`, que não exige o Visual Studio). Na raiz do repositório:

```powershell
cargo build --release -p prtscn
```

O executável sai em `target\release\prtscn.exe` (cerca de 1 MB).

Para desenvolver:

- `cargo run -p prtscn -- --agora` abre a seleção assim que o programa inicia.
- `cargo run -p prtscn -- --demo saida.png` (só no build de debug) gera uma imagem com a barra, o popup de objetos e um diagrama de exemplo, sem abrir janela.

### Estrutura

| Arquivo | Conteúdo |
| --- | --- |
| `src/main.rs` | Janela oculta, laço de mensagens, comandos da bandeja |
| `src/hook.rs` | Hook de teclado de baixo nível que captura o PrtScn |
| `src/capture.rs` | Monitores, DPI e captura via GDI |
| `src/overlay.rs` | Janela de seleção: eventos, ferramentas, Esc, salvar |
| `src/toolbar.rs` | Layout, desenho e cliques da barra e dos popups |
| `src/annotations.rs` | Tipos de anotação, desenho, clique e movimento |
| `src/objects.rs` | Ícones vetoriais dos objetos de system design |
| `src/render.rs` / `src/text.rs` | Primitivas de desenho (tiny-skia) e texto (fontdue + Segoe UI) |
| `src/save.rs` | PNG, área de transferência e diálogos |
| `src/tray.rs` | Ícone e menu da bandeja |
| `src/inicio.rs` | Início com o Windows (chave `Run` ou tarefa agendada) |
| `src/config.rs` | Leitura e gravação do `prtscn.config.json` |

Os pixmaps guardam os bytes em BGRA, a ordem do GDI. Por isso `Cor::paint` troca vermelho e azul ao passar a cor para o tiny-skia, e a conversão para RGBA só acontece na hora de gravar o PNG.

## Licença

MIT. Veja [LICENSE](../LICENSE).
