# gmeet

Português (Brasil) | [English](README.md)

O gmeet fica na bandeja do Windows, acompanha o seu Google Agenda e abre cada chamada do Google Meet no Chrome cinco minutos antes do início. A chamada abre no perfil do Chrome em que a conta da agenda está logada, então você entra na reunião já com o usuário certo.

![Menu do gmeet na bandeja](docs/menu-pt-BR.png)

## Como funciona

1. Você entra com o Google uma vez. O gmeet pede acesso somente leitura aos eventos da agenda e ao seu e-mail.
2. A cada dois minutos ele lê os eventos das próximas 24 horas da agenda principal.
3. Cinco minutos antes de um evento com link do Meet, ele abre o link no Chrome e mostra uma notificação.

Convites recusados, eventos cancelados e eventos de dia inteiro são ignorados. Se o gmeet iniciar atrasado (o computador estava em suspensão, por exemplo), ele ainda abre a reunião até 10 minutos depois do início. Cada reunião abre uma vez; uma reunião remarcada abre de novo no novo horário.

### Qual perfil do Chrome é usado

O gmeet lê a lista de perfis no arquivo `Local State` do Chrome, encontra o perfil cuja conta é o e-mail da agenda e abre o Chrome com `--profile-directory`. A página carrega com a sessão que esse perfil já tem. O gmeet não lê, copia nem descriptografa cookies.

O link também recebe o parâmetro `authuser=<email>`, que diz ao Google qual conta usar quando o perfil tem várias logadas.

Se nenhum perfil bater, o Chrome abre o link no último perfil ativo. Se o Chrome não estiver instalado, o link abre no navegador padrão.

## Cliente OAuth do Google

O gmeet do instalador já traz o cliente OAuth do projeto, então entrar leva um clique: "Entrar com o Google" abre a página de consentimento no navegador, você aprova o acesso de leitura à agenda e o gmeet recebe o token sozinho.

Enquanto o Google não verificar o app, a página de consentimento avisa que "o Google não verificou este app". Para seguir, clique em **Avançado** e depois em **Acessar gmeet (não seguro)**. O gmeet só lê os eventos da agenda e o seu email; o [PRIVACY.pt-BR.md](../PRIVACY.pt-BR.md) lista o que ele envia e guarda.

### Seu próprio cliente OAuth (opcional)

Você pode usar um cliente seu, por exemplo num build sem o cliente embutido (ele é definido na compilação pelas variáveis `GMEET_OAUTH_CLIENT_ID` e `GMEET_OAUTH_CLIENT_SECRET`; a configuração do mantenedor está em [docs/google-oauth.md](../docs/google-oauth.md)). Um `credentials.json` na pasta do gmeet tem prioridade sobre o cliente embutido. Sem nenhum dos dois, o primeiro login abre uma janela que explica como adicionar o `credentials.json`. Para criar:

1. Abra o [Google Cloud console](https://console.cloud.google.com/) e crie um projeto.
2. Ative a Google Calendar API no projeto.
3. Configure a tela de consentimento OAuth. Adicione os escopos `calendar.events.readonly` e `userinfo.email`, e inclua a sua conta como usuário de teste.
4. Crie uma credencial do tipo "ID do cliente OAuth", tipo de aplicativo "App para computador".
5. Baixe o JSON e salve como `credentials.json` na pasta do gmeet (o item "Abrir pasta de configuração" do menu abre essa pasta).

## Uso

Abra o gmeet e clique no ícone da bandeja. Passar o mouse sobre o ícone mostra a próxima reunião.

| Item do menu | O que faz |
| --- | --- |
| Linha de status | Mostra a próxima reunião e o horário |
| Abrir a próxima reunião agora | Abre a próxima reunião sem esperar |
| Entrar com o Google | Abre a página de consentimento no navegador. Enquanto espera, clicar de novo cancela. Depois do login vira "Sair da conta" |
| Iniciar com o Windows | Abre o gmeet no logon |
| Pausar abertura automática | Continua sincronizando a agenda, mas não abre nada |
| Abrir pasta de configuração | Abre a pasta com `gmeet.config.json`, `credentials.json` e o log |
| Idioma | Português (padrão) ou inglês |
| Sair do gmeet | Fecha o gmeet |

## Configuração

As opções ficam em `gmeet.config.json`, ao lado do `gmeet.exe`. Se a pasta não aceitar escrita, os arquivos vão para `%APPDATA%\my-tools\gmeet`. Edite o arquivo com o gmeet fechado.

| Chave | Padrão | Significado |
| --- | --- | --- |
| `language` | `"pt-BR"` | `"pt-BR"` ou `"en"` |
| `lead_minutes` | `5` | Minutos antes do início em que a reunião abre |
| `paused` | `false` | O mesmo que "Pausar abertura automática" |
| `email` | vazio | A conta logada. O gmeet preenche |
| `chrome_path` | vazio | Caminho do `chrome.exe`, quando a detecção automática falhar |

O log é o `gmeet.log`, na mesma pasta.

## Privacidade

- O token OAuth fica no Gerenciador de Credenciais do Windows (entrada `my-tools/gmeet/oauth-token`), nunca em arquivo.
- O gmeet só fala com o Google: endpoints de OAuth, userinfo e a Calendar API.
- O acesso é somente leitura. O gmeet não cria nem altera eventos.
- Não há telemetria.

## Compilar

Precisa do Rust (https://rustup.rs). Na raiz do repositório:

```powershell
cargo run --release -p gmeet
```

```powershell
cargo test -p gmeet
```

Para embutir um cliente OAuth no binário, defina `GMEET_OAUTH_CLIENT_ID` e `GMEET_OAUTH_CLIENT_SECRET` antes de compilar.

## Estrutura

- `src/main.rs`: ícone e menu da bandeja, thread de sincronização e notificações.
- `src/auth.rs`: login (redirecionamento local com PKCE), renovação do token, userinfo.
- `src/store.rs`: token no Gerenciador de Credenciais.
- `src/calendar.rs`: Calendar API e detecção do link do Meet.
- `src/scheduler.rs`: quando cada reunião deve abrir.
- `src/browser.rs`: detecção do Chrome, escolha do perfil e abertura.
- `src/config.rs`: arquivo de configuração.

## Limitações

- Uma conta do Google, só a agenda principal.
- Só links do Google Meet são abertos.
- A escolha do perfil funciona com o Google Chrome. Outros navegadores recebem o link pelo navegador padrão.
- Só Windows.

## Marcas

O gmeet é uma ferramenta independente, não feita, endossada nem suportada pelo Google. Google, Google Agenda, Google Meet e Chrome são marcas da Google LLC.
