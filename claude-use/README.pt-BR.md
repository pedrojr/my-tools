# claude-use

Português (Brasil) | [English](README.md)

Widget redondo para Windows que mostra quanto dos limites de uso do Claude você já gastou, com os mesmos dados da tela `/usage` do Claude Code.

![Widget do claude-use](docs/widget.png)

- Anel externo: sessão atual (a janela de 5 horas).
- Anel interno: a semana (todos os modelos).
- Os dois percentuais ficam no centro, cada um na cor do seu anel: sessão em cima, semana embaixo.
- O anel e o percentual ficam âmbar a partir de 70 % e vermelhos a partir de 90 %.
- Um ponto vermelho abaixo dos percentuais indica que a última atualização falhou.

Os detalhes (plano, tempo até cada limite reiniciar, limites semanais de Opus e Sonnet, hora da última atualização e erros) ficam na dica do ícone da bandeja. O ícone da bandeja é uma cópia pequena dos dois anéis.

## Como funciona

O claude-use lê o token OAuth que o Claude Code guarda em `%USERPROFILE%\.claude\.credentials.json` (ou `%CLAUDE_CONFIG_DIR%\.credentials.json`) e chama `https://api.anthropic.com/api/oauth/usage`. O arquivo é lido de novo a cada atualização, então um token renovado pelo Claude Code é usado sem reiniciar. O claude-use só lê esse arquivo. Ele nunca renova o token nem grava no arquivo, porque a Anthropic só permite essas credenciais nos apps dela. Quando o token vence, o widget mostra o erro até o Claude Code renovar: abra o `claude` num terminal (ou use `/login`, se ele pedir). O app Claude Desktop mantém o próprio login e não atualiza esse arquivo.

A atualização acontece a cada 5 minutos, logo depois que um limite reinicia e a cada minuto enquanto não houver conexão. A contagem regressiva na dica muda a cada 30 segundos.

É preciso estar logado no Claude Code com uma assinatura do Claude (Pro, Max, Team ou Enterprise).

## Uso

- Arraste o widget para mudar de lugar. A posição fica salva e sempre dentro da tela.
- Clique duplo atualiza.
- Clique com o botão direito no widget, ou clique no ícone da bandeja, para abrir o menu:

| Item do menu | O que faz |
| --- | --- |
| Atualizar agora | Busca o uso na hora |
| Ignorar cliques | Os cliques passam para a janela de baixo. Use o ícone da bandeja para desligar |
| Ocultar / Mostrar | Esconde o widget; o ícone da bandeja continua |
| Restaurar posição | Volta o widget para a borda direita da tela principal |
| Iniciar com o Windows | Abre o claude-use no logon |
| Abrir arquivo de configuração | Abre o `claude-use.config.json` |
| Idioma | Português (padrão) ou inglês |
| Sair | Fecha o claude-use |

No terminal, `claude-use.exe --print` mostra o uso e sai. `claude-use.exe --autostart on` (ou `off`) muda o início com o Windows e sai; o instalador usa essa opção.

## Configuração

As opções ficam em `claude-use.config.json`, ao lado do `claude-use.exe`. Se a pasta não aceitar escrita, o arquivo vai para `%APPDATA%\my-tools\claude-use\claude-use.config.json`.

| Chave | Padrão | Significado |
| --- | --- | --- |
| `language` | `"pt-BR"` | `"pt-BR"` ou `"en"` |
| `position` | `null` | Canto superior esquerdo em pixels de tela. `null` coloca o widget na borda direita da tela principal |
| `size` | `120` | Diâmetro em escala 100 %, de 80 a 300 |
| `click_through` | `false` | O mesmo que o item do menu |

## Compilar

Precisa do Rust (https://rustup.rs). Na raiz do repositório:

```powershell
cargo run --release -p claude-use
```

```powershell
cargo test -p claude-use
```

## Estrutura

- `src/main.rs`: janela em camadas, timers, ícone e menu da bandeja.
- `src/render.rs`: desenho dos anéis e do texto (tiny-skia e fontdue).
- `src/usage.rs`: credenciais, chamada da API e contagem até o reinício.
- `src/config.rs`: arquivo de configuração.

## Privacidade

O claude-use só fala com `api.anthropic.com`, para ler o uso. Não há telemetria.

## Marcas

O claude-use é uma ferramenta independente, não feita, endossada nem suportada pela Anthropic. Claude e Claude Code são marcas da Anthropic, PBC. O endpoint de uso que ele lê não é uma API pública e pode mudar ou parar de funcionar sem aviso.
