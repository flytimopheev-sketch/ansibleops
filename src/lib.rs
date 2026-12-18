//! AnsibleOps — desktop control center for Ansible.
//!
//! The binary in `src/main.rs` is intentionally thin; all application logic
//! lives in this library so it can be reused by tests and alternative front-ends.

pub mod ansible;
pub mod app;
pub mod models;
pub mod theme;
pub mod ui_ops;
pub mod ui_tabs;
pub mod validation;
