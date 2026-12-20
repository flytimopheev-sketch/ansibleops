# Архитектура AnsibleOps

> Версия 1.4.0 · Rust 1.88+ · egui/eframe 0.29 · Tokio

## Обзор

AnsibleOps — десктопное приложение с тонкой точкой входа (`src/main.rs`)
и всей логикой в библиотеке (`src/lib.rs`). Это позволяет переиспользовать
код в интеграционных тестах и альтернативных фронтендах.

```mermaid
flowchart TB
    CLI[src/main.rs<br/>CLI + panic-hook] --> App[src/app.rs<br/>AnsibleApp · 17 вкладок]
    App --> Tabs[src/ui_tabs.rs<br/>вкладки GUI]
    App --> OpsUI[src/ui_ops.rs<br/>центр операций]
    App --> Models[src/models.rs<br/>конфиг · сессии · хосты]
    App --> Theme[src/theme.rs<br/>6 тем · типографика]
    App --> Validation[src/validation.rs<br/>порты · хосты · пути]
    App --> Ansible[src/ansible/*<br/>движок]
    Ansible --> Runner[runner.rs<br/>ansible-playbook]
    Ansible --> Inventory[inventory.rs<br/>INI/YAML/JSON/CSV/Remmina]
    Ansible --> Graph[graph.rs<br/>petgraph · топосорт]
    Ansible --> WebAPI[webapi.rs<br/>read-only · bearer]
    Ansible --> Ops[ops.rs<br/>Safe/Confirm/Danger]
    Ansible --> Others[adhoc · diff · terraform<br/>vault · zabbix · roles …]
```

## Модули

| Модуль | Ответственность |
|--------|----------------|
| `src/main.rs` | CLI (`--theme/--mock/--config/--help/--version`), Tokio runtime, запуск eframe |
| `src/lib.rs` | Публичный API библиотеки, crate-docs |
| `src/app.rs` | Главное окно, боковая навигация (4 группы), палитра команд, горячие клавиши, настройки, About |
| `src/ui_tabs.rs` | 17 вкладок: Запуск, Редактор, Конструктор, Администрирование, Ad-Hoc, Библиотека, Роли, Diff, Граф, Terraform, Инструменты, История, Домен, Профили, Workflow, Центр операций, Compliance |
| `src/ui_ops.rs` | Центр операций, карточки, подтверждения опасных действий |
| `src/models.rs` | `AppConfig`, `RunSession`, `Host`, `TaskDef`, `Tab` и др. |
| `src/theme.rs` | 6 палитр (Graphite, Violet, Lavender, Sand, Midnight, Tokyo Night), `primary_button`, типографика, тесты контраста WCAG |
| `src/validation.rs` | Валидация портов/хостов/путей/extra-vars, защита от shell-инъекций |
| `src/ansible/runner.rs` | Запуск `ansible-playbook` с потоковым выводом, отменой, маскированием секретов |
| `src/ansible/inventory.rs` | Импорт/экспорт инвентаря: INI, YAML, JSON, CSV/TSV, SSH config, Remmina |
| `src/ansible/graph.rs` | Граф зависимостей задач (`petgraph`), топологическая сортировка |
| `src/ansible/webapi.rs` | Read-only HTTP API на `127.0.0.1`, bearer-токен (24 байта, `rand`), сравнение без раннего выхода |
| `src/ansible/ops.rs` | Каталог типовых операций с уровнями безопасности |
| `src/ansible/adhoc.rs` | Разовые команды Ansible |
| `src/ansible/diff.rs` | `--check --diff`, версии файлов, восстановление |
| `src/ansible/terraform.rs` | `init/plan/apply/destroy` с потоковым выводом |
| `src/ansible/vault.rs` | Работа с Ansible Vault |
| `src/ansible/zabbix.rs` | Уведомления Zabbix sender |
| `src/ansible/history.rs` | Журнал запусков, аудит, экспорт |
| `src/ansible/report.rs` | HTML/CSV-отчёты с экранированием |
| `src/ansible/roles.rs` | Карточки ролей: версия, совместимость, риск, rollback |
| `src/ansible/library.rs` | Готовые playbook-шаблоны |
| `src/ansible/gitops.rs` | Git-операции для GitOps |
| `src/ansible/rpmrepo.rs` | Локальный RPM-репозиторий (`createrepo_c`) |
| `src/ansible/diagnostics.rs` | Диагностика хостов |
| `src/ansible/editor.rs` | YAML-редактор |

## Поток данных

1. **Запуск playbook**: UI → `AnsibleRunner` → Tokio-процесс `ansible-playbook` →
   потоковые события (`mpsc`) → живой журнал с цветами OK/CHANGED/FAILED →
   `RunSession` → история.
2. **Конструктор**: выбор модуля → YAML (`serde_yaml` с экранированием) →
   сохранение в `generated/` → загрузка в граф/запуск.
3. **Web API**: отдельный поток, слушает `127.0.0.1`, только GET,
   проверка `Authorization: Bearer <token>` без раннего выхода.
4. **Конфиг**: `~/.local/share/ansibleops/config.json`
   (Windows: `%LOCALAPPDATA%\ansibleops\config.json`),
   переопределяется `ANSIBLEOPS_CONFIG`.

## Безопасность

- Bearer-токен: 24 случайных байта, hex, `rand::thread_rng()`.
- Санитизация параметров в shell-командах (службы, пакеты, домен, compliance).
- Маскирование секретов в логах.
- Опасные действия требуют подтверждения и причины.
- `unsafe_code = "forbid"` в `Cargo.toml` (lints).

## Темы

6 палитр с проверкой контраста в тестах (`src/theme.rs`):
Graphite (по умолчанию), Violet, Lavender, Sand, **Midnight** (Slate/Nord),
**Tokyo Night** (совпадает с логотипом). Выбор: Настройки → Тема
или `ansibleops --theme "Tokyo Night"`.

## Сборка и CI

- `cargo build --release` — бинарь `target/release/ansibleops`.
- CI: fmt → clippy → check → test → MSRV 1.88 → audit → deny → build + smoke (`--help/--version`).
- Release: RPM (РЕДОС 7/EL7) + Windows EXE + tarball + `SHA256SUMS`.
- Dev: `just ci` (см. `justfile`), pre-commit (см. `.pre-commit-config.yaml`).
