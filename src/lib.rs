//! AnsibleOps — modern desktop control center for Ansible & Terraform.
//!
//! # Обзор
//!
//! AnsibleOps — десктопное приложение на **Rust + egui/eframe**, которое
//! объединяет запуск playbook, ad-hoc команды, визуальный конструктор,
//! граф задач, инвентарь, роли, GitOps, compliance, планировщик, отчёты,
//! локальный RPM-репозиторий, Vault, Zabbix и read-only Web API.
//!
//! # Структура
//!
//! - [`ansible`] — движок: runner, inventory, graph, ops, webapi и др.
//! - [`app`] — главное окно и навигация (17 вкладок).
//! - [`models`] — конфиг, сессии запусков, хосты, задачи.
//! - [`theme`] — 6 тем оформления (Graphite, Violet, Lavender, Sand,
//!   Midnight, Tokyo Night) и типографическая шкала.
//! - [`ui_tabs`] / [`ui_ops`] — вкладки и центр операций.
//! - [`validation`] — валидация портов, хостов, путей и extra-vars.
//!
//! Бинарь в `src/main.rs` намеренно тонкий: вся логика живёт в этой
//! библиотеке, чтобы её можно было переиспользовать в тестах и
//! альтернативных фронтендах.
//!
//! # Быстрый старт
//!
//! ```bash
//! cargo run --release
//! cargo run --release -- --theme "Tokyo Night" --mock
//! ```
//!
//! # Переменные окружения
//!
//! - `ANSIBLEOPS_MOCK=1` — демо-режим без `ansible-playbook`.
//! - `ANSIBLEOPS_CONFIG=/path/to/config.json` — путь к конфигурации.
//! - `ANSIBLEOPS_INVENTORY` / `ANSIBLEOPS_PLAYBOOK` — пути по умолчанию.

#![warn(missing_debug_implementations)]
#![warn(rust_2018_idioms)]

pub mod ansible;
pub mod app;
pub mod models;
pub mod theme;
pub mod ui_ops;
pub mod ui_tabs;
pub mod validation;
