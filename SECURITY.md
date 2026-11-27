# Security policy / Política de segurança

## Supported versions

Only the latest release receives security fixes.

## Reporting a vulnerability

Do not open a public issue for a security problem. Use GitHub's [private vulnerability reporting](https://github.com/pedrojr/my-tools/security/advisories/new) instead. Include the app, its version, your Windows version and the steps to reproduce. You should get a reply within a week.

## What the apps handle

- gmeet: an OAuth token with read-only access to your calendar events and your email address, stored in the Windows Credential Manager. It also reads the list of Chrome profiles from Chrome's `Local State` file; it does not read cookies or saved passwords.
- claude-use: reads the OAuth token that Claude Code stores in `.credentials.json` and sends it only to `api.anthropic.com`. It never writes to that file.
- prtscn: installs a low-level keyboard hook that only reacts to the Print Screen key.

Reports about any of these are especially useful.

---

## Versões com suporte

Só a última release recebe correções de segurança.

## Como relatar uma vulnerabilidade

Não abra uma issue pública para um problema de segurança. Use o [relato privado de vulnerabilidades](https://github.com/pedrojr/my-tools/security/advisories/new) do GitHub. Informe o app, a versão, a versão do Windows e os passos para reproduzir. A resposta deve chegar em até uma semana.

## O que os apps manipulam

- gmeet: um token OAuth com acesso somente leitura aos eventos da agenda e ao seu e-mail, guardado no Gerenciador de Credenciais do Windows. Ele também lê a lista de perfis do Chrome no arquivo `Local State`; não lê cookies nem senhas salvas.
- claude-use: lê o token OAuth que o Claude Code guarda em `.credentials.json` e o envia só para `api.anthropic.com`. Nunca grava nesse arquivo.
- prtscn: instala um hook de teclado de baixo nível que só reage à tecla Print Screen.

Relatos sobre qualquer um desses pontos são especialmente úteis.
