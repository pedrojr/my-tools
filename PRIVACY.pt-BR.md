# Privacidade

Português (Brasil) | [English](PRIVACY.md)

Os apps do my-tools não têm servidor próprio e não coletam telemetria. As opções ficam no seu computador, no `<app>.config.json` de cada app.

JSON Formatter, Leitor de QR Code, prtscn e wclear não fazem conexões de rede.

## claude-use

O claude-use lê o login do Claude Code em `%USERPROFILE%\.claude\.credentials.json` e envia esse token só para a Anthropic:

- `api.anthropic.com`, para ler os limites de uso;
- `console.anthropic.com` ou `platform.claude.com`, para renovar um token vencido. O token renovado é gravado de volta no mesmo arquivo.

## gmeet

O gmeet conversa só com o Google, depois que você entra com a sua conta Google:

- `accounts.google.com` e `oauth2.googleapis.com`, para entrar e renovar o token de acesso;
- `openidconnect.googleapis.com`, para ler o seu email, usado para escolher o perfil do Chrome dessa conta;
- `www.googleapis.com/calendar/v3`, para ler os eventos das próximas 24 horas da agenda principal (só leitura).

O token fica no Gerenciador de Credenciais do Windows. Os eventos da agenda ficam só na memória. Em disco, o `gmeet.config.json` guarda o seu email, e o log ao lado registra o ID do evento e o horário de início de cada reunião que o gmeet abre. Nada é compartilhado com terceiros. Sair pelo menu da bandeja apaga o token, e você pode revogar o acesso a qualquer momento em <https://myaccount.google.com/permissions>.

O uso que o gmeet faz das informações recebidas das APIs do Google segue a [Política de dados do usuário dos serviços de API do Google](https://developers.google.com/terms/api-services-user-data-policy), incluindo os requisitos de uso limitado.
