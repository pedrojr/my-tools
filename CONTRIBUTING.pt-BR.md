# Como contribuir

Português (Brasil) | [English](CONTRIBUTING.md)

Obrigado pela ajuda. Relatos de bugs, ideias e pull requests são bem-vindos.

## Antes de começar

- Para um bug, abra uma issue com o nome do app, a versão e os passos para reproduzir.
- Para uma mudança maior, abra uma issue antes para combinarmos a abordagem.

## Ambiente

Precisa de Windows e Rust estável (https://rustup.rs), com `clippy` e `rustfmt`:

```powershell
rustup component add clippy rustfmt
```

Para rodar um app em modo debug:

```powershell
cargo run -p prtscn
```

## Verificações

A CI roda estes comandos em todo push e pull request. Rode antes de enviar:

```powershell
cargo fmt --all
```

```powershell
cargo clippy --workspace --all-targets -- -D warnings
```

```powershell
cargo test --workspace
```

Se você adicionar, remover ou atualizar uma dependência, gere de novo o `THIRD-PARTY-NOTICES.txt`. O instalador inclui esse arquivo, e a CI falha quando ele não bate com o `Cargo.lock`:

```powershell
python installer/third_party_notices.py
```

## Diretrizes

- Todo texto exibido ao usuário passa por `common::tr("português", "English")`, com as duas versões lado a lado.
- Opções novas vão no `<app>.config.json` do app, com valor padrão, e nos dois READMEs do app.
- Mantenha cada app independente. Código usado por dois ou mais apps fica em `crates/common`.
- Atualize os dois READMEs (`README.md` e `README.pt-BR.md`) quando o comportamento mudar.

## Commits

Use [Conventional Commits](https://www.conventionalcommits.org/) com o app como escopo:

```
feat(prtscn): add a hexagon object
fix(gmeet): keep the last events when the sync fails
docs: explain the installer options
```

Marque mudanças incompatíveis com `!` e um rodapé `BREAKING CHANGE:`.

## Releases

1. Atualize `version` em `[workspace.package]` no `Cargo.toml` da raiz e o `CHANGELOG.md`.
2. Crie a tag `vX.Y.Z` no commit e envie a tag. A CI gera o instalador e publica a release no GitHub.
