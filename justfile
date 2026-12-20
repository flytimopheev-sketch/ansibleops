# AnsibleOps — современные команды разработки (https://just.systems)
# Установка: cargo install just  или  sudo dnf install just
# Использование: just <команда>   (список: just --list)

set dotenv-load := false

# По умолчанию — список команд
default:
    @just --list --unsorted

# --- Запуск и сборка ---

# Запуск в release
run:
    cargo run --release

# Запуск с демо-режимом и темой Tokyo Night
run-mock:
    cargo run --release -- --theme "Tokyo Night" --mock

# Сборка release
build:
    cargo build --release

# Сборка debug (быстрее для итераций)
build-dev:
    cargo build

# --- Проверки ---

# Форматирование
fmt:
    cargo fmt --all

# Проверка форматирования (как в CI)
fmt-check:
    cargo fmt --all -- --check

# Clippy как в CI
clippy:
    cargo clippy --all-targets -- -D warnings

# Проверка без сборки
check:
    cargo check --all-targets

# Тесты
test:
    cargo test --all

# Все проверки одним махом
ci: fmt-check clippy check test

# Аудит зависимостей (cargo-audit)
audit:
    cargo audit

# --- Упаковка ---

# RPM для РЕДОС 7 / EL7
rpm:
    bash packaging/build-rpm.sh "$PWD" "$PWD/dist"

# Tarball для любого Linux
tarball: build
    mkdir -p dist
    tar czf dist/ansibleops-{{ `grep '^version' Cargo.toml | head -1 | cut -d'"' -f2` }}-x86_64-linux.tar.gz -C target/release ansibleops

# --- Прочее ---

# Очистка
clean:
    cargo clean

# Показать справку CLI
help:
    cargo run --release -- --help

# Версия
version:
    cargo run --release -- --version
