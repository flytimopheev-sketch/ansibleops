<p align="center">
  <img src="logo.svg" width="104" alt="AnsibleOps logo">
</p>

<h1 align="center">AnsibleOps</h1>

<p align="center">
  <b>Десктопный центр управления Ansible и Terraform</b><br>
  Playbooks, ad-hoc, инвентарь, граф задач, GitOps, compliance и Web API — в одном окне.
</p>

<p align="center">
  <a href="https://github.com/flytimopheev-sketch/ansibleops/actions/workflows/ci.yml"><img src="https://github.com/flytimopheev-sketch/ansibleops/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/flytimopheev-sketch/ansibleops/actions/workflows/release.yml"><img src="https://github.com/flytimopheev-sketch/ansibleops/actions/workflows/release.yml/badge.svg" alt="Release"></a>
  <a href="https://github.com/flytimopheev-sketch/ansibleops/releases/latest"><img src="https://img.shields.io/github/v/release/flytimopheev-sketch/ansibleops?color=7aa2f7&label=release" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="MIT License"></a>
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/rust-1.88%2B-orange.svg" alt="Rust 1.88+"></a>
  <a href="https://github.com/emilk/egui"><img src="https://img.shields.io/badge/egui-0.29-purple.svg" alt="egui 0.29"></a>
</p>

<p align="center">
  <a href="https://github.com/flytimopheev-sketch/ansibleops/releases/latest"><b>⬇ Скачать AnsibleOps 1.3.0</b></a>
  &nbsp;·&nbsp;
  <a href="docs/manual.html">Руководство администратора</a>
  &nbsp;·&nbsp;
  <a href="CHANGELOG.md">История изменений</a>
</p>

**AnsibleOps** — настольное приложение для повседневной работы с Ansible и Terraform.
Запускайте playbook с живым журналом, выполняйте ad-hoc команды, редактируйте YAML,
стройте граф задач и управляйте инвентарём — без переключения между терминалами и
десятком разрозненных утилит.

Приложение работает на **РЕДОС 7/8, CentOS/RHEL 7+, Fedora, Debian/Ubuntu и Windows**.
Для выполнения Ansible-задач на Windows используется **WSL** (Ansible не поддерживает
Windows как control node).

![AnsibleOps — вкладка «Запуск»](docs/screenshots/run.png)

<p align="center"><sub>Запуск playbook: живой журнал, инвентарь и закреплённая кнопка запуска</sub></p>

## ✨ Что нового в 1.3.0

- **Windows EXE в GitHub Releases** — можно запустить приложение без сборки из исходников.
- **Четыре темы** — Graphite, Violet, Lavender и Sand, с аккуратной типографикой и контрастом.
- **Импорт и экспорт инвентаря** — Ansible INI/YAML/JSON, CSV/TSV, SSH config, Remmina и простой список.
- **Граф задач в палитре темы** — корректные цвета узлов и рёбер в тёмных и светлых темах.
- **Закреплённая кнопка запуска** и обновлённая вёрстка вкладки «Запуск».
- **117 тестов** и исправления надёжности: фоновые операции, таймауты, безопасность Web API.

Подробности — в [CHANGELOG.md](CHANGELOG.md).

## 🖼 Интерфейс

| <img src="docs/screenshots/editor.png" alt="Редактор playbook"> | <img src="docs/screenshots/graph.png" alt="Граф задач"> |
|:---:|:---:|
| **Редактор playbook** — YAML с открытием, сохранением и загрузкой в граф | **Граф задач** — зависимости, топологическая сортировка и перетаскивание |
| <img src="docs/screenshots/adhoc.png" alt="Ad-Hoc команды"> | <img src="docs/screenshots/library.png" alt="Библиотека решений"> |
| **Ad-Hoc** — разовые команды Ansible с потоковым выводом | **Библиотека** — готовые playbook-шаблоны для типовых задач |
| <img src="docs/screenshots/ops-center.png" alt="Центр операций"> | <img src="docs/screenshots/admin.png" alt="Администрирование"> |
| **Центр операций** — типовые действия с уровнями Safe / Confirm / Danger | **Администрирование** — пакеты, службы, пользователи и файлы через модули Ansible |

## 📋 Возможности

| Раздел | Что делает |
|--------|------------|
| **Запуск** | Playbook с живым журналом, отменой, маскированием секретов и сводкой OK/CHANGED/FAILED; импорт хостов из Ansible INI/YAML/JSON, CSV/TSV, SSH config, Remmina (`.remmina`, в том числе папкой) и экспорт в INI/YAML/JSON/CSV/TSV/TXT |
| **Редактор** | YAML-редактор с открытием, сохранением и загрузкой playbook в граф |
| **Конструктор** | Визуальный конструктор playbook → YAML с подсказками по модулям |
| **Ad-Hoc** | Разовые команды Ansible с потоковым выводом и справкой по модулям |
| **Администрирование** | Пакеты, службы, пользователи и файлы через Ansible-модули; фоновые задачи |
| **Библиотека** | Готовые playbook-шаблоны: обновление, hardening, диагностика |
| **Роли** | Карточки ролей: версия, совместимость, риск, rollback, deploy в один клик |
| **Terraform** | `init/plan/apply/destroy` с потоковым выводом |
| **Инструменты** | Диагностика хостов, Vault, createrepo, Git, планировщик, Zabbix, Web API, отчёты |
| **История** | Журнал запусков, аудит, архивация и экспорт |
| **Diff** | Сканирование `--check --diff`, версии файлов до/после, восстановление на хост |
| **Граф задач** | Зависимости задач playbook, топологическая сортировка и перетаскивание |
| **Compliance** | Проверки Audit / Enforce по службам, пакетам, портам и файлам |
| **Центр операций** | Типовые операции с уровнями безопасности Safe / Confirm / Danger |
| **Профили** | Профили рабочих станций и серверов → готовый playbook |
| **Workflow** | Последовательные шаги с повторами и подтверждением опасных действий |
| **Домен** | Операции FreeIPA / Samba / realm через Ansible |

Дополнительно: **4 темы оформления**, **настройки интерфейса и уведомлений**,
**боковая панель с подписями**, **палитра команд (Ctrl+P)**, **горячие клавиши**,
**планировщик задач**, **маскирование секретов** и **read-only Web API с bearer-токеном**.

## 🚀 Быстрый старт

1. Откройте [последний релиз](https://github.com/flytimopheev-sketch/ansibleops/releases/latest).
2. Скачайте файл для своей платформы:

| Платформа | Файл |
|-----------|------|
| **Windows x64** | `ansibleops-1.3.0-windows-x64.exe` |
| **РЕДОС 7 / EL7 x86_64** | `ansibleops-1.3.0-1.el7.x86_64.rpm` |
| **Linux x86_64 (исходники)** | `ansibleops-1.3.0.tar.gz` |

3. Установите и запустите приложение — инструкции ниже.
4. Для реального выполнения playbook установите `ansible-core` (на Windows — внутри WSL).

При первом запуске подхватываются примеры из `examples/`: `inventory.ini` и `site.yml`.
Их можно заменить своими файлами — укажите пути на вкладке **Запуск**.

## 📦 Установка

### Windows x64

1. Скачайте [`ansibleops-1.3.0-windows-x64.exe`](https://github.com/flytimopheev-sketch/ansibleops/releases/download/v1.3.0/ansibleops-1.3.0-windows-x64.exe).
2. Запустите файл — установка не требуется.
3. Если Windows SmartScreen показывает предупреждение, выберите **Подробнее → Выполнить в любом случае**.

Ansible не поддерживает Windows как control node. GUI на Windows запускается,
но для выполнения playbook нужен **WSL**: указывайте пути, доступные внутри WSL
(`/mnt/c/...` или `\\wsl$\...`), либо запускайте AnsibleOps из Linux-окружения.

### РЕДОС / CentOS 7+ / RHEL (RPM)

```bash
sudo dnf install ./ansibleops-1.3.0-1.el7.x86_64.rpm
ansibleops
```

Для запуска playbook дополнительно установите Ansible:

```bash
sudo dnf install ansible-core
```

### Linux (исходники)

Tarball в релизе содержит исходный код, а не готовый бинарник. Для сборки нужен
Rust 1.88+ и системные зависимости GTK/X11:

```bash
tar xzf ansibleops-1.3.0.tar.gz
cd ansibleops-1.3.0
cargo build --release
./target/release/ansibleops
```

Готовый бинарник появится в `target/release/ansibleops`.

### Из исходников

```bash
git clone https://github.com/flytimopheev-sketch/ansibleops.git
cd ansibleops
cargo run --release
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
| Rust | 1.88+ | Только для сборки из исходников |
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

- [Руководство администратора](docs/manual.html) — версия 1.3.0.
- [Примеры](examples/) — inventory, простой playbook и набор типовых playbook-ов.
- [История изменений](CHANGELOG.md).
- [Участие в проекте](.github/CONTRIBUTING.md) и [Кодекс поведения](CODE_OF_CONDUCT.md).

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

Проверка контрольных сумм после скачивания:

```bash
sha256sum -c SHA256SUMS
```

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
