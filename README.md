<p align="center">
  <img src="logo.svg" width="160" alt="AnsibleOps logo">
</p>

<h1 align="center">AnsibleOps</h1>

<p align="center">
  <strong>Modern desktop control center for Ansible &amp; Terraform</strong><br>
  Playbooks · Ad-hoc · Inventory · Roles · GitOps · Compliance · Web API
</p>

<p align="center">
  <a href="https://github.com/flytimopheev-sketch/ansibleops/actions/workflows/ci.yml"><img src="https://github.com/flytimopheev-sketch/ansibleops/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/flytimopheev-sketch/ansibleops/actions/workflows/release.yml"><img src="https://github.com/flytimopheev-sketch/ansibleops/actions/workflows/release.yml/badge.svg" alt="Release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="License: MIT"></a>
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/rust-1.88+-orange.svg" alt="Rust 1.88+"></a>
  <a href="https://github.com/emilk/egui"><img src="https://img.shields.io/badge/egui-0.29-purple.svg" alt="egui 0.29"></a>
  <a href=".github/CONTRIBUTING.md"><img src="https://img.shields.io/badge/PRs-welcome-brightgreen.svg" alt="PRs Welcome"></a>
  <a href="https://github.com/flytimopheev-sketch/ansibleops/network/updates"><img src="https://badgen.net/github/dependabot/flytimopheev-sketch/ansibleops?icon=dependabot" alt="Dependabot"></a>
</p>

<p align="center">
  <a href="#-быстрый-старт">Быстрый старт</a> ·
  <a href="#-возможности">Возможности</a> ·
  <a href="#-установка">Установка</a> ·
  <a href="#-cli">CLI</a> ·
  <a href="docs/ARCHITECTURE.md">Архитектура</a> ·
  <a href="docs/DEVELOPMENT.md">Разработка</a> ·
  <a href="#-документация">Документация</a>
</p>

---

**AnsibleOps** — десктопный центр управления Ansible и Terraform на **Rust + egui/eframe**:
запуск playbook с живым журналом, ad-hoc команды, визуальный конструктор, граф задач,
инвентарь, роли, GitOps, compliance, планировщик, отчёты, локальный RPM-репозиторий,
Vault, Zabbix и read-only Web API.

Работает на **РЕДОС 7/8, CentOS/RHEL 7+, Fedora, Debian/Ubuntu и Windows**
(для Ansible на Windows нужен WSL).

![AnsibleOps — вкладка «Запуск»](docs/screenshot.png)

## ✨ Почему AnsibleOps?

- **Всё в одном окне** — 17 вкладок вместо 10 терминалов и 5 скриптов.
- **Безопасно** — маскирование секретов, подтверждения опасных действий,
  read-only Web API с криптографически стойким bearer-токеном.
- **Быстро** — нативный Rust + egui, потоковый вывод, отмена выполнения.
- **Красиво** — 6 тем (Graphite, Violet, Lavender, Sand, **Midnight**, **Tokyo Night**),
  палитра команд `Ctrl+P`, горячие клавиши.
- **Современно** — CLI (`--theme/--mock/--config`), `just`, pre-commit,
  cargo-deny/audit в CI, AppStream-метаданные.

## 🚀 Быстрый старт

```bash
git clone https://github.com/flytimopheev-sketch/ansibleops.git
cd ansibleops
cargo run --release
```

При первом запуске подхватываются примеры из `examples/`:
`inventory.ini` и `site.yml`. Замените своими — укажите пути на вкладке **Запуск**.

Демо-режим без Ansible:

```bash
cargo run --release -- --mock
# или с темой Tokyo Night:
cargo run --release -- --theme "Tokyo Night" --mock
```

## 📋 Возможности

| Раздел | Что делает |
|--------|------------|
| ▶ **Запуск** | Playbook с живым журналом, отменой, маскированием секретов и сводкой OK/CHANGED/FAILED; импорт хостов из Ansible INI/YAML/JSON, CSV/TSV, SSH config, Remmina (`.remmina`, в том числе папкой) и экспорт в INI/YAML/JSON/CSV/TSV/TXT |
| ✎ **Редактор** | YAML-редактор с открытием, сохранением и загрузкой в граф |
| 🏗 **Конструктор** | Визуальный конструктор playbook → YAML с подсказками по модулям |
| 🛠 **Администрирование** | Пакеты, службы, пользователи и файлы через Ansible-модули; фоновые задачи |
| 💻 **Ad-Hoc** | Разовые команды Ansible с потоковым выводом и справкой по модулям |
| 📚 **Библиотека** | Готовые playbook-шаблоны: обновление, hardening, диагностика |
| 📦 **Роли** | Карточки ролей: версия, совместимость, риск, rollback, deploy в один клик |
| 🔍 **Diff** | Сканирование `--check --diff`, версии файлов до/после, восстановление на хост |
| 🕸 **Граф задач** | Зависимости задач playbook, топологическая сортировка и перетаскивание |
| 🌍 **Terraform** | `init/plan/apply/destroy` с потоковым выводом |
| 🧰 **Инструменты** | Диагностика хостов, Vault, createrepo, Git, планировщик, Zabbix, Web API, отчёты |
| 🗂 **История** | Журнал запусков, аудит, архивация и экспорт |
| 🖥 **Домен** | Операции FreeIPA / Samba / realm через Ansible |
| 🧾 **Профили** | Профили рабочих станций и серверов → готовый playbook |
| 🔀 **Workflow** | Последовательные шаги с повторами и подтверждением опасных действий |
| ⚡ **Центр операций** | Типовые операции с уровнями безопасности Safe / Confirm / Danger |
| 🛡 **Compliance** | Проверки Audit / Enforce по службам, пакетам, портам и файлам |

Дополнительно: **6 тем оформления**, **настройки интерфейса и уведомлений**,
**боковая панель с подписями**, **палитра команд (Ctrl+P)**, **горячие клавиши**,
**планировщик задач**, **маскирование секретов**, **read-only Web API с bearer-токеном**.

## 📦 Установка

### РЕДОС / CentOS 7+ / RHEL (RPM)

```bash
sudo dnf install ./ansibleops-1.4.0-1.el7.x86_64.rpm
ansibleops
```

### Любой Linux (tarball)

```bash
tar xzf ansibleops-1.4.0-x86_64-linux.tar.gz
./ansibleops
```

### Windows

```powershell
cargo build --release
.\target\release\ansibleops.exe
```

Ansible не поддерживает Windows как control node. GUI на Windows запускается,
но для реального выполнения playbook нужен **WSL**: указывайте пути, доступные
внутри WSL (`/mnt/c/...` или `\\wsl$\...`), либо запускайте AnsibleOps из
Linux-окружения.

### Из исходников

```bash
git clone https://github.com/flytimopheev-sketch/ansibleops.git
cd ansibleops
cargo build --release
```

Для сборки на Windows без Visual Studio подойдёт GNU-тулчейн:

```powershell
rustup toolchain install stable-x86_64-pc-windows-gnu
cargo +stable-x86_64-pc-windows-gnu build --release
```

## ⌨️ CLI

```bash
ansibleops --help
ansibleops --version
ansibleops --theme "Tokyo Night"
ansibleops --theme 4 --mock
ansibleops --config ~/.config/ansibleops/config.json
ansibleops --inventory examples/inventory.ini --playbook examples/site.yml
```

| Флаг | Назначение |
|------|------------|
| `--theme <NAME\|INDEX>` | Тема: Graphite, Violet, Lavender, Sand, Midnight, Tokyo Night или `0..5` |
| `--mock` | Демо-режим без `ansible-playbook` (= `ANSIBLEOPS_MOCK=1`) |
| `--config <PATH>` | Путь к `config.json` (= `ANSIBLEOPS_CONFIG`) |
| `--inventory <PATH>` | Инвентарь по умолчанию |
| `--playbook <PATH>` | Playbook по умолчанию |
| `-h, --help` / `-V, --version` | Справка / версия |

## 🔧 Требования

| Компонент | Версия | Примечание |
|-----------|--------|------------|
| Ansible Core | 2.9+ | Для запуска playbook и ad-hoc; GUI работает и без него |
| git | — | Для вкладки «Инструменты → Git» |
| terraform | — | Для вкладки Terraform |
| createrepo_c | — | Для локального RPM-репозитория |
| curl | — | Только для проверки обновлений (необязательно) |
| Графическое окружение | X11 / Wayland | XDG portal для диалогов выбора файлов |

## 🌍 Переменные окружения

| Переменная | Назначение |
|------------|------------|
| `ANSIBLEOPS_MOCK=1` | Демо-режим: если `ansible-playbook` не найден, показывать фиктивный вывод (явный opt-in) |
| `ANSIBLEOPS_CONFIG` | Путь к конфигурации (по умолчанию `~/.local/share/ansibleops/config.json`, на Windows `%LOCALAPPDATA%\ansibleops\config.json`) |
| `ANSIBLEOPS_INVENTORY` / `ANSIBLEOPS_PLAYBOOK` | Пути по умолчанию (выставляются флагами `--inventory` / `--playbook`) |

## ⌨️ Горячие клавиши

| Клавиши | Действие |
|---------|----------|
| `F5` / `Ctrl+R` | Запустить playbook (вкладка «Запуск») |
| `Ctrl+S` | Сохранить файл в редакторе |
| `Ctrl+P` | Палитра команд |
| `Esc` | Подтвердить остановку текущего запуска |

## 📖 Документация

- Полное руководство администратора: [`docs/manual.html`](docs/manual.html) (1.4.0),
  PDF — `docs/AnsibleOps_Руководство_v1.2.0.pdf`.
- Архитектура: [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)
- Разработка: [`docs/DEVELOPMENT.md`](docs/DEVELOPMENT.md)
- Примеры: [`examples/`](examples/) — inventory, playbook-ы, K8s baseline.

## 🔒 Безопасность

Веб-API использует **криптографически стойкий bearer-токен** (24 случайных байта,
hex-кодировка), сравнение токена — без раннего выхода. Авторизация проверяется
строго по заголовку `Authorization: Bearer <token>`.

> ⚠️ Не открывайте веб-API на `0.0.0.0` без понимания рисков. По умолчанию сервер
> слушает `127.0.0.1` и доступен только для GET-запросов.

Параметры, подставляемые в shell-команды (службы, пакеты, доменные операции),
санитизируются; произвольные команды требуют явного подтверждения и причины.

Если вы нашли уязвимость, пожалуйста, сообщите через
[GitHub Issues](https://github.com/flytimopheev-sketch/ansibleops/issues) с пометкой
`[SECURITY]`. См. также [SECURITY.md](.github/SECURITY.md).

## 🛠 Сборка и разработка

Современные команды — через [`just`](https://just.systems):

```bash
just --list     # список задач
just run        # запуск в release
just ci         # fmt + clippy + check + test
just build      # release-сборка
just rpm        # RPM для РЕДОС 7 / EL7
```

Без `just`:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all
cargo build --release
```

CI: fmt → clippy → check → test → MSRV 1.88 → audit → deny → build + smoke.
Подробнее — [`docs/DEVELOPMENT.md`](docs/DEVELOPMENT.md).

## 📦 Упаковка

- **RPM** для РЕДОС 7 / EL7: `packaging/ansibleops.spec`, `packaging/build-rpm.sh`
- **Desktop-файл**: `packaging/ansibleops.desktop` (с действием «Демо-режим»)
- **AppStream**: `packaging/ansibleops.metainfo.xml`
- **Иконка**: `logo.svg`
- **Примеры** в RPM: `/usr/share/ansibleops/examples`

CI собирает RPM в контейнере РЕДОС 7 и Windows EXE, а затем публикует GitHub
Release с RPM, tarball, `ansibleops-<version>-windows-x64.exe`, `VERSION` и
`SHA256SUMS`.

## 🗺 Roadmap

- [ ] Flatpak / AppImage
- [ ] Подпись RPM (GPG) и SLSA provenance
- [ ] Тёмная/светлая тема по системной настройке ОС
- [ ] Экспорт истории в Prometheus / Grafana
- [ ] Плагины ролей (WASM)

## 🤝 Contributing

Мы приветствуем Pull Requests! Пожалуйста, ознакомьтесь с
[руководством по участию](.github/CONTRIBUTING.md) и
[Кодексом поведения](CODE_OF_CONDUCT.md).

## 📄 Лицензия

Лицензировано под [MIT License](LICENSE).

---

**Автор:** flytimopheev &lt;flytimopheev@gmail.com&gt;  
**Репозиторий:** https://github.com/flytimopheev-sketch/ansibleops  
**Issues и Pull Requests:** https://github.com/flytimopheev-sketch/ansibleops/issues
