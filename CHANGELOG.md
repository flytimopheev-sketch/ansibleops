# CHANGELOG

Все заметные изменения в проекте AnsibleOps задокументированы в этом файле.

Формат следует принципам [Keep a Changelog](https://keepachangelog.com/ru/1.0.0/), и проект придерживается [Semantic Versioning](https://semver.org/lang/ru/).

## [Не выпущено]

## [1.4.0] — 2026-12-20

### Добавлено
- **2 новые темы оформления**: Midnight (Slate/Nord) и Tokyo Night (совпадает с логотипом) — всего 6 тем
- **Современный CLI**: `ansibleops --theme "Tokyo Night"`, `--mock`, `--config`, `--inventory`, `--playbook`, `--help`, `--version` (без новых зависимостей, только std)
- Хелперы тем: `theme_name()`, `theme_index_by_name()`, `is_dark()`, `THEME_COUNT`
- `justfile` — задачи `just run / ci / build / rpm / tarball`
- Pre-commit хуки (`.pre-commit-config.yaml`): fmt, clippy, test, whitespace, YAML/TOML
- `rustfmt.toml`, `clippy.toml`, `.cargo/config.toml` с алиасами cargo
- `deny.toml` для cargo-deny (лицензии, источники, дубликаты)
- Документация: `docs/ARCHITECTURE.md` (mermaid-диаграмма, модули, безопасность), `docs/DEVELOPMENT.md`, `examples/README.md`
- Пример `examples/playbooks/09-k8s-baseline.yml` (containerd, kubelet, sysctl, swap)
- AppStream-метаданные `packaging/ansibleops.metainfo.xml`
- Desktop-действие «Демо-режим»
- CI: MSRV 1.88, cargo-audit, cargo-deny, concurrency, timeouts, smoke `--help/--version`
- Dependabot: группы egui/tokio, github-actions, commit-prefix
- Release Drafter (`.github/release-drafter.yml`), FUNDING
- Cargo: `[lints]` (`unsafe_code = "forbid"`), `[profile.release]` (thin LTO, strip), docs.rs-метаданные

### Изменено
- Дизайн-полировка: единая типографическая шкала (минимум 12 px), крупнее основной текст (15 px) и моноширинный журнал (14 px)
- Главные действия («▶ Выполнить», запуск Web API) — акцентная primary-кнопка с контрастной подписью во всех темах
- Граф задач берёт цвета из палитры: корректные тени и обводки рёбер в светлых темах Lavender/Sand
- Открытые состояния виджетов (комбобоксы) окрашены в цвета темы
- Release-workflow публикует Windows EXE (`ansibleops-<version>-windows-x64.exe`) вместе с RPM и tarball
- Логотип: градиент bg + glow, кольцо статуса, aria-label
- README: hero, TOC, «Почему AnsibleOps?», CLI-таблица, Roadmap, just-команды
- RPM spec: версия 1.4.0, `--locked`, проверка `--help/--version` в `%check`, CHANGELOG в пакете

### Исправлено
- Dependabot: конфигурация перенесена из `.github/workflows/dependabot.yml` в `.github/dependabot.yml` — больше не создаётся падающий «workflow» на каждый push
- Тесты тем теперь итерируются по `THEME_COUNT` вместо хардкода `0..4` — новые темы покрыты контрастными тестами WCAG

## [1.3.0] — 2026-11-15

### Добавлено
- Современная тема Graphite: светлее рабочая область, контрастнее текст и карточки
- Полноценная боковая панель: подписи, группы разделов, активный пункт, подсказки и ширина 244 px
- Окно «Настройки»: темы, уведомления, автопрокрутка, проверка обновлений и пути по умолчанию
- Улучшенное окно «О программе»: разработчик и связь `flytimopheev@gmail.com`, без ссылки на репозиторий
- Адаптивная вкладка «Запуск»: панель конфигурации 372 px, живой журнал с временем, цветами и авто-прокруткой
- Кнопка «Запустить playbook» закреплена внизу панели «Запуск» и всегда видна без прокрутки
- Импорт хостов на вкладке «Запуск»: Ansible INI/YAML/JSON, CSV/TSV, SSH config, простой список и Remmina (`.remmina`, в том числе всей папкой)
- Экспорт хостов в INI, YAML, JSON, CSV, TSV и TXT; импорт сохраняет объединённый список в `generated/imported_inventory.ini`
- Проверка обновлений выполняется в фоне через `curl` и больше не подвешивает интерфейс
- Горячие клавиши F5 (запуск), Esc (остановка), Ctrl+P (палитра), Ctrl+S (сохранение)
- Потоковый вывод stderr для playbook и ad-hoc; отмена процесса проверяется каждые 250 мс
- Проверка портов Zabbix/Web API/диагностики через `validation`
- Примеры перенесены в `examples/`; при первом запуске они подхватываются автоматически
- Новые тесты: темы и контраст, YAML-конструктор, настройки конфигурации, inventory, webapi, ops
- `ANSIBLEOPS_CONFIG` теперь действительно учитывается

### Исправлено
- Кракозябры (UTF-8 → CP1251) в `app.rs` и `ui_tabs.rs` — весь интерфейс снова читается
- Темы оформления применяются явно вместе с палитрой виджетов: в Editor, Constructor и остальных вкладках больше нет белого текста на белом фоне
- Панели и поля ввода не прозрачные и не обрезаются по ширине; на вкладке Ad-Hoc кнопка «Выполнить» и поля умещаются в окне
- `extract_bearer_token` принимает `bearer`/`Bearer` в любом регистре и корректно обрабатывает пустой токен
- Инвентарь передаётся во все ad-hoc/ops/workflow/compliance-команды (раньше использовался системный inventory)
- `diagnostics` работает с именами хостов, а не только с IP-адресами
- Zabbix sender: корректный JSON, таймауты, разрешение имён
- HTML/CSV-отчёты экранируют пользовательские данные
- Устранены паники `unwrap()` на мьютексах, `Instant`, парсинге адресов и сортировке
- `serde_yaml`-экранирование значений в конструкторе playbook
- Защита от shell-инъекций в операциях домена, compliance, workflow и восстановлении файлов
- Исправлены битые ссылки README, `dependabot.yml` перенесён в `.github/`
- Добавлен `src/lib.rs`: интеграционные тесты снова собираются

### Удалено
- Неиспользуемые зависимости `syntect` и `ureq` (и системная `oniguruma`)
- Фиктивный `ansible-playbook.cmd`, имитировавший вывод Ansible
- `package.json`, `PROGRESS.md`, `packaging/env-check.sh`
- Systemd-unit для GUI-приложения
- Заглушка переключателя RU/EN, которая не меняла язык интерфейса
- Сгенерированные `dist/`, `target/` и CI-лог из рабочей папки


## [1.2.0] — 2026-10-21

### Добавлено
- Ребрендинг в AnsibleOps, версия 1.2.0
- RPM-упаковка для РЕДОС 7 / EL7 (spec, скрипт сборки, desktop-файл, systemd-unit)
- GitHub Actions: CI (fmt/clippy/check/test/build) и release (RPM + Release)
- Лицензия MIT, обновлённый README
- Новые модули: `diff.rs` (diff-сканирование), `ops.rs` (каталог операций Safety), `roles.rs` (карточки ролей)
- Playbook `docker-ce-install.yml`
- 4 темы оформления, RU/EN, палитра команд (Ctrl+P), планировщик задач
- Маскирование секретов в логах, read-only Web API с bearer-токеном

### Исправлено
- Все предупреждения `cargo check` (dead_code) устранены
- 16 замечаний `clippy -D warnings` устранены
- Мок-режим теперь только через явный флаг `ANSIBLEOPS_MOCK=1`

### Безопасность
- Токен веб-API: замена нестойкого `DefaultHasher` на криптографически стойкий `rand::thread_rng()`
- Авторизация веб-API: замена `substring contains` на строгую проверку `Authorization: Bearer`
- Санитайзинг аргументов shell-команд в `check_rule` (`systemctl is-active`)

## [1.1.0] — 2026-09-15

### Добавлено
- Начальная версия AnsibleOps Studio (предыдущее название)
- Базовый запуск playbook, ad-hoc, инвентарь, редактор YAML

---

### Типы изменений
- `Добавлено` — новые функции
- `Исправлено` — исправления багов
- `Безопасность` — изменения, связанные с безопасностью
- `Удалено` — удалённые функции