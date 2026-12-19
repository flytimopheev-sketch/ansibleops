# AnsibleOps

[![CI](https://github.com/flytimopheev-sketch/ansibleops/actions/workflows/ci.yml/badge.svg)](https://github.com/flytimopheev-sketch/ansibleops/actions/workflows/ci.yml)
[![Release](https://github.com/flytimopheev-sketch/ansibleops/actions/workflows/release.yml/badge.svg)](https://github.com/flytimopheev-sketch/ansibleops/actions/workflows/release.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-1.88+-orange.svg)](https://www.rust-lang.org/)
[![egui](https://img.shields.io/badge/egui-0.29-purple.svg)](https://github.com/emilk/egui)
[![PRs Welcome](https://img.shields.io/badge/PRs-welcome-brightgreen.svg)](.github/CONTRIBUTING.md)
[![Dependabot](https://badgen.net/github/dependabot/flytimopheev-sketch/ansibleops?icon=dependabot)](https://github.com/flytimopheev-sketch/ansibleops/network/updates)

**AnsibleOps** — десктопный центр управления Ansible и Terraform: запуск playbook,
ad-hoc команды, визуальный конструктор, граф задач, инвентарь, роли, GitOps,
compliance, планировщик, отчёты, локальный RPM-репозиторий, Vault, Zabbix и
read-only Web API.

Написано на **Rust (egui/eframe 0.29)**. Работает на **РЕДОС 7/8, CentOS/RHEL 7+,
Fedora, Debian/Ubuntu и Windows** (для Ansible на Windows нужен WSL).

<p align="center">
  <img src="logo.svg" width="200" alt="AnsibleOps logo">
</p>

![AnsibleOps — вкладка «Запуск»](docs/screenshot.png)

## 📋 Возможности

| Раздел | Что делает |
|--------|------------|
| **Запуск** | Playbook с живым журналом, отменой, маскированием секретов и сводкой OK/CHANGED/FAILED; импорт хостов из Ansible INI/YAML/JSON, CSV/TSV, SSH config, Remmina (`.remmina`, в том числе папкой) и экспорт в INI/YAML/JSON/CSV/TSV/TXT |
| **Редактор** | YAML-редактор с открытием, сохранением и загрузкой в граф |
| **Конструктор** | Визуальный конструктор playbook → YAML с подсказками по модулям |
| **Администрирование** | Пакеты, службы, пользователи и файлы через Ansible-модули; фоновые задачи |
| **Ad-Hoc** | Разовые команды Ansible с потоковым выводом и справкой по модулям |
| **Библиотека** | Готовые playbook-шаблоны: обновление, hardening, диагностика |
| **Роли** | Карточки ролей: версия, совместимость, риск, rollback, deploy в один клик |
| **Diff** | Сканирование `--check --diff`, версии файлов до/после, восстановление на хост |
| **Граф задач** | Зависимости задач playbook, топологическая сортировка и перетаскивание |
| **Terraform** | `init/plan/apply/destroy` с потоковым выводом |
| **Инструменты** | Диагностика хостов, Vault, createrepo, Git, планировщик, Zabbix, Web API, отчёты |
| **История** | Журнал запусков, аудит, архивация и экспорт |
| **Домен** | Операции FreeIPA / Samba / realm через Ansible |
| **Профили** | Профили рабочих станций и серверов → готовый playbook |
| **Workflow** | Последовательные шаги с повторами и подтверждением опасных действий |
| **Центр операций** | Типовые операции с уровнями безопасности Safe / Confirm / Danger |
| **Compliance** | Проверки Audit / Enforce по службам, пакетам, портам и файлам |

Дополнительно: **4 темы оформления**, **настройки интерфейса и уведомлений**,
**боковая панель с подписями**, **палитра команд (Ctrl+P)**, **горячие клавиши**,
**планировщик задач**, **маскирование секретов**, **read-only Web API с bearer-токеном**.

## 🚀 Быстрый старт

```bash
git clone https://github.com/flytimopheev-sketch/ansibleops.git
cd ansibleops
cargo run --release
```

При первом запуске подхватываются примеры из `examples/`:
`inventory.ini` и `site.yml`. Их можно заменить своими файлами — укажите пути
на вкладке **Запуск**.

## 📦 Установка

### РЕДОС / CentOS 7+ / RHEL (RPM)

```bash
sudo dnf install ./ansibleops-1.3.0-1.el7.x86_64.rpm
ansibleops
```

### Любой Linux (tarball)

```bash
tar xzf ansibleops-1.3.0-x86_64-linux.tar.gz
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
| `ANSIBLEOPS_CONFIG` | Путь к конфигурации (по умолчанию `~/.local/share/ansibleops/config.json`, на Windows `%LOCALAPPDATA%\\ansibleops\\config.json`) |

## ⌨️ Горячие клавиши

| Клавиши | Действие |
|---------|----------|
| `F5` / `Ctrl+R` | Запустить playbook (вкладка «Запуск») |
| `Ctrl+S` | Сохранить файл в редакторе |
| `Ctrl+P` | Палитра команд |
| `Esc` | Подтвердить остановку текущего запуска |

## 📖 Документация

Полное руководство администратора: [`docs/manual.html`](docs/manual.html)
(версия 1.3.0), PDF — `docs/AnsibleOps_Руководство_v1.2.0.pdf`.

Примеры: [`examples/`](examples/) — inventory, простой playbook и набор типовых
playbook-ов.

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

```bash
# Проверка форматирования
cargo fmt --all -- --check

# Линтинг
cargo clippy --all-targets -- -D warnings

# Тесты
cargo test --all

# Сборка release
cargo build --release
```

## 📦 Упаковка

- **RPM** для РЕДОС 7 / EL7: `packaging/ansibleops.spec`, `packaging/build-rpm.sh`
- **Desktop-файл**: `packaging/ansibleops.desktop`
- **Иконка**: `logo.svg`
- **Примеры** в RPM: `/usr/share/ansibleops/examples`

CI собирает RPM в контейнере РЕДОС 7 и Windows EXE, а затем публикует GitHub
Release с RPM, tarball, `ansibleops-<version>-windows-x64.exe`, `VERSION` и
`SHA256SUMS`.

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

