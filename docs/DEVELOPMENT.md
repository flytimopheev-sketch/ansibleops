# Разработка AnsibleOps

> Современный dev-процесс: Rust 1.88+, just, pre-commit, cargo-deny/audit.

## Требования

| Компонент | Версия | Зачем |
|-----------|--------|-------|
| Rust | 1.88+ (MSRV) | Сборка, тесты, clippy |
| `just` | 1.x | Задачи разработки (`cargo install just`) |
| `pre-commit` | 3.x | Хуки перед коммитом (`pip install pre-commit`) |
| `cargo-audit` | — | Аудит уязвимостей (`cargo install cargo-audit`) |
| `cargo-deny` | — | Лицензии/источники (`cargo install cargo-deny`) |
| Системные либы | — | `libx11-dev libxcb1-dev libgl1-mesa-dev libxkbcommon-dev` (Linux) |

## Быстрый старт

```bash
git clone https://github.com/flytimopheev-sketch/ansibleops.git
cd ansibleops

# Все команды — через just
just --list          # список задач
just run             # запуск в release
just run-mock        # демо-режим + тема Tokyo Night
just ci              # fmt + clippy + check + test
just build           # release-сборка
just rpm             # RPM для РЕДОС 7 / EL7
```

Без `just` — обычными cargo-командами:

```bash
cargo run --release
cargo run --release -- --theme "Tokyo Night" --mock
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all
```

## CLI

```bash
ansibleops --help
ansibleops --version
ansibleops --theme "Midnight"
ansibleops --theme 4 --mock
ansibleops --config ~/.config/ansibleops/config.json
ansibleops --inventory examples/inventory.ini --playbook examples/site.yml
```

## Структура

```
src/
  main.rs       # CLI + Tokio + eframe (тонкий)
  lib.rs        # публичный API
  app.rs        # главное окно, навигация, палитра, настройки
  ui_tabs.rs    # 17 вкладок
  ui_ops.rs     # центр операций
  models.rs     # конфиг, сессии, хосты
  theme.rs      # 6 тем, типографика, тесты контраста
  validation.rs # валидация и защита от инъекций
  ansible/      # движок: runner, inventory, graph, webapi, ops, …
tests/          # интеграционные тесты (validation, webapi)
examples/       # inventory.ini, site.yml, playbooks/
packaging/      # RPM spec, desktop, AppStream, build-rpm.sh
docs/           # manual.html, ARCHITECTURE.md, DEVELOPMENT.md
.github/        # CI, release, dependabot, release-drafter
```

## Стиль кода

- `rustfmt.toml`: max_width 100, Unix LF, wrap_comments.
- `clippy.toml`: пороги для GUI-кода.
- `Cargo.toml` `[lints]`: `unsafe_code = "forbid"`, clippy `all = "warn"`.
- `.editorconfig`: UTF-8, LF, 4 пробела (2 для YAML/JSON/TOML).
- Комментарии и UI — на русском, идентификаторы — на английском.

## Тесты

```bash
cargo test --all
cargo test --all -- --nocapture
```

Покрытие тем: контраст WCAG (≥7 для текста, ≥4.5 для muted/primary),
уникальность имён тем, lookup `theme_name`/`theme_index_by_name`.

## Pre-commit

```bash
pip install pre-commit
pre-commit install
pre-commit run --all-files
```

Хуки: trailing-whitespace, end-of-file, YAML/TOML/JSON, large-files,
`cargo fmt`, `cargo clippy -D warnings`, `cargo test`.

## CI

`.github/workflows/ci.yml`: fmt → clippy → check → test → MSRV 1.88 →
audit → deny → build + smoke (`--help/--version`).

Release: `.github/workflows/release.yml` — RPM + Windows EXE + tarball +
`SHA256SUMS` + `VERSION`. Черновики релизов — release-drafter.

## Упаковка

```bash
just rpm        # RPM (РЕДОС 7 / EL7)
just tarball    # tarball для любого Linux
```

AppStream: `packaging/ansibleops.metainfo.xml`,
desktop: `packaging/ansibleops.desktop`.

## Contributing

См. `.github/CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`.
PR: ветка от `main`, `just ci` зелёный, CHANGELOG обновлён.
