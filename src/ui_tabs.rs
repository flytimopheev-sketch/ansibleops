use crate::ansible::adhoc::AdHocRunner;
use crate::ansible::graph::draw_graph;
use crate::ansible::inventory::{
    export_hosts_to_string, load_hosts_file, load_remmina_folder, parse_inventory,
};
use crate::ansible::library::get_builtin_library;
use crate::ansible::{diagnostics, gitops, ops, report, rpmrepo, vault, webapi, zabbix};
use crate::ansible::{diff as diff_mod, roles as roles_mod};
use crate::app::{write_generated_inventory, write_generated_playbook, AnsibleApp};
use crate::models::*;
use crate::theme::*;
use crate::validation;
use base64::{engine::general_purpose, Engine};
use egui::{Align, Color32, Frame, Layout, Margin, RichText, Rounding, Stroke, Vec2};
use std::path::PathBuf;

fn badge(ui: &mut egui::Ui, label: &str, count: usize, color: Color32) {
    Frame::none()
        .fill(color.gamma_multiply(0.15))
        .rounding(Rounding::same(6.0))
        .inner_margin(Margin::symmetric(10.0, 5.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(label).color(color).strong().size(12.0));
                ui.label(RichText::new(count.to_string()).color(c_tx()).strong());
            });
        });
}

/// Строка «поле пути + кнопка выбора файла», которая всегда помещается в
/// доступную ширину панели (поле сжимается, кнопка не уезжает за край).
fn path_input_row(ui: &mut egui::Ui, value: &mut String, hint: &str, hover: &str) -> bool {
    let mut clicked = false;
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let height = ui.spacing().interact_size.y.max(24.0);
            if ui
                .add_sized([32.0, height], egui::Button::new("📂"))
                .on_hover_text(hover)
                .clicked()
            {
                clicked = true;
            }
            let edit_w = ui.available_width().max(80.0);
            ui.add_sized(
                [edit_w, height],
                egui::TextEdit::singleline(value)
                    .hint_text(hint)
                    .horizontal_align(Align::LEFT),
            );
        });
    });
    clicked
}

impl AnsibleApp {
    fn apply_imported_hosts(&mut self, imported: Vec<Host>, errors: Vec<String>, source: &str) {
        if imported.is_empty() {
            let msg = if errors.is_empty() {
                format!("в источнике ({source}) не найдено хостов")
            } else {
                format!("не удалось импортировать хосты: {}", errors.join("; "))
            };
            self.ui.error_message = Some(msg.clone());
            self.toast(format!("⚠ {msg}"));
            return;
        }
        let mut hosts: Vec<Host> = Vec::new();
        for mut host in imported {
            let base = host.name.clone();
            let mut suffix = 2usize;
            while hosts.iter().any(|h| h.name == host.name) {
                host.name = format!("{base}_{suffix}");
                suffix += 1;
            }
            hosts.push(host);
        }
        let count = hosts.len();
        self.hosts = hosts;
        let mut note = String::new();
        match export_hosts_to_string(&self.hosts, "ini") {
            Ok(content) => match write_generated_inventory("imported_inventory", &content) {
                Ok(path) => self.inventory_path = path.to_string_lossy().into_owned(),
                Err(e) => note = format!("; инвентарь не сохранён: {e}"),
            },
            Err(e) => note = format!("; ошибка экспорта INI: {e}"),
        }
        if errors.is_empty() && note.is_empty() {
            self.ui.error_message = None;
        } else {
            let mut parts = errors;
            if !note.is_empty() {
                parts.push(note.trim_start_matches("; ").to_string());
            }
            self.ui.error_message = Some(format!(
                "Импорт завершён с замечаниями: {}",
                parts.join("; ")
            ));
        }
        self.toast(format!("📥 Импортировано хостов: {count} ({source}){note}"));
    }

    fn import_hosts_from_paths(&mut self, paths: &[PathBuf]) {
        let mut imported = Vec::new();
        let mut errors = Vec::new();
        for path in paths {
            match load_hosts_file(path) {
                Ok(mut hosts) => {
                    if hosts.is_empty() {
                        errors.push(format!("{}: хосты не найдены", path.display()));
                    } else {
                        imported.append(&mut hosts);
                    }
                }
                Err(e) => errors.push(e),
            }
        }
        let source = if paths.len() == 1 {
            paths[0]
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("файл")
                .to_string()
        } else {
            format!("файлов: {}", paths.len())
        };
        self.apply_imported_hosts(imported, errors, &source);
    }

    fn import_remmina_folder_dialog(&mut self) {
        let Some(dir) = rfd::FileDialog::new()
            .set_title("Папка с подключениями Remmina (.remmina)")
            .pick_folder()
        else {
            return;
        };
        match load_remmina_folder(&dir) {
            Ok(imported) => self.apply_imported_hosts(imported, Vec::new(), "папка Remmina"),
            Err(e) => {
                self.ui.error_message = Some(e.clone());
                self.toast(format!("⚠ {e}"));
            }
        }
    }

    fn export_hosts_dialog(&mut self) {
        if self.hosts.is_empty() {
            let msg = "нет хостов для экспорта".to_string();
            self.ui.error_message = Some(msg.clone());
            self.toast(format!("⚠ {msg}"));
            return;
        }
        let Some(mut path) = rfd::FileDialog::new()
            .set_file_name("ansible-inventory.ini")
            .add_filter("Ansible INI", &["ini"])
            .add_filter("Ansible YAML", &["yml", "yaml"])
            .add_filter("Ansible JSON", &["json"])
            .add_filter("CSV", &["csv"])
            .add_filter("TSV", &["tsv"])
            .add_filter("Список хостов (TXT)", &["txt"])
            .save_file()
        else {
            return;
        };
        if path.extension().is_none() {
            path.set_extension("ini");
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("ini")
            .to_ascii_lowercase();
        match export_hosts_to_string(&self.hosts, &ext) {
            Ok(content) => match std::fs::write(&path, content) {
                Ok(()) => {
                    self.ui.error_message = None;
                    self.toast(format!(
                        "📤 Экспортировано хостов: {} → {}",
                        self.hosts.len(),
                        path.display()
                    ));
                }
                Err(e) => {
                    let msg = format!("не удалось сохранить {}: {e}", path.display());
                    self.ui.error_message = Some(msg.clone());
                    self.toast(format!("⚠ {msg}"));
                }
            },
            Err(e) => {
                self.ui.error_message = Some(e.clone());
                self.toast(format!("⚠ {e}"));
            }
        }
    }

    pub fn show_run(&mut self, ctx: &egui::Context) {
        let running = self.is_running();
        let state = self.session().state.clone();

        egui::SidePanel::left("run_config")
            .resizable(true)
            .default_width(372.0)
            .min_width(320.0)
            .max_width(460.0)
            .frame(Frame::none().fill(c_bg()).inner_margin(Margin::same(14.0)))
            .show(ctx, |ui| {
                let footer_h = if running { 100.0 } else { 56.0 };
                let scroll_h = (ui.available_height() - footer_h).max(160.0);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .max_height(scroll_h)
                    .show(ui, |ui| {
                        ui.heading(RichText::new("⚙ Конфигурация запуска").color(c_purple()));
                        ui.label(
                            RichText::new("Playbook, инвентарь и параметры SSH")
                                .color(c_tm())
                                .size(12.0),
                        );
                        ui.add_space(10.0);

                        ui.label(RichText::new("Инвентарь").color(c_tm()));
                        if path_input_row(
                            ui,
                            &mut self.inventory_path,
                            "inventory.ini",
                            "Выбрать инвентарь",
                        ) {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter(
                                    "Ansible Inventory",
                                    &["ini", "yml", "yaml", "json", "toml"],
                                )
                                .pick_file()
                            {
                                self.inventory_path = path.to_string_lossy().into_owned();
                                self.ui.error_message = None;
                            }
                        }

                        ui.add_space(6.0);
                        ui.label(RichText::new("Playbook").color(c_tm()));
                        if path_input_row(
                            ui,
                            &mut self.playbook_path,
                            "site.yml",
                            "Выбрать playbook",
                        ) {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("YAML Files", &["yml", "yaml"])
                                .pick_file()
                            {
                                self.playbook_path = path.to_string_lossy().into_owned();
                                self.ui.error_message = None;
                            }
                        }

                        ui.add_space(6.0);
                        ui.label(RichText::new("Extra vars (-e)").color(c_tm()));
                        ui.add(
                            egui::TextEdit::multiline(&mut self.extra_vars)
                                .desired_width(f32::INFINITY)
                                .desired_rows(2)
                                .hint_text("key=value или YAML"),
                        );

                        if let Some(err) = &self.ui.error_message {
                            ui.add_space(6.0);
                            Frame::none()
                                .fill(c_red().gamma_multiply(0.12))
                                .rounding(Rounding::same(8.0))
                                .inner_margin(Margin::same(8.0))
                                .show(ui, |ui| {
                                    ui.colored_label(
                                        c_red(),
                                        RichText::new(format!("⚠ {err}")).strong().size(12.0),
                                    );
                                });
                        }

                        ui.add_space(8.0);
                        ui.scope(|ui| {
                            ui.spacing_mut().button_padding.x = 8.0;
                            ui.horizontal_wrapped(|ui| {
                                if ui.button("📥 Загрузить инвентарь").clicked() {
                                    match parse_inventory(std::path::Path::new(&self.inventory_path))
                                    {
                                        Ok(h) => {
                                            self.hosts = h;
                                            self.ui.error_message = None;
                                            self.toast(format!(
                                                "📥 Загружено хостов: {}",
                                                self.hosts.len()
                                            ));
                                        }
                                        Err(e) => {
                                            self.hosts.clear();
                                            self.ui.error_message =
                                                Some(format!("Ошибка разбора инвентаря: {e}"));
                                        }
                                    }
                                }
                                if ui.button("📝 Разобрать playbook").clicked() {
                                    self.load_playbook_graph();
                                }
                            });
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                if ui
                                    .button("📥 Импорт хостов")
                                    .on_hover_text(
                                        "INI/YAML/JSON, CSV/TSV, SSH config, простой список, Remmina (.remmina)",
                                    )
                                    .clicked()
                                {
                                    if let Some(paths) = rfd::FileDialog::new()
                                        .set_title("Импорт хостов")
                                        .add_filter(
                                            "Все поддерживаемые",
                                            &[
                                                "ini", "yml", "yaml", "json", "csv", "tsv", "txt",
                                                "conf", "cfg", "remmina",
                                            ],
                                        )
                                        .add_filter(
                                            "Ansible Inventory",
                                            &["ini", "yml", "yaml", "json"],
                                        )
                                        .add_filter("Remmina", &["remmina"])
                                        .add_filter("CSV / TSV", &["csv", "tsv"])
                                        .add_filter("SSH config / список", &["conf", "cfg", "txt"])
                                        .pick_files()
                                    {
                                        self.import_hosts_from_paths(&paths);
                                    }
                                }
                                if ui
                                    .button("📤 Экспорт хостов")
                                    .on_hover_text(
                                        "Сохранить хосты в INI, YAML, JSON, CSV, TSV или TXT",
                                    )
                                    .clicked()
                                {
                                    self.export_hosts_dialog();
                                }
                            });
                        });

                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("SSH / VAULT")
                                .color(c_tm())
                                .size(12.0)
                                .strong(),
                        );
                        ui.label(RichText::new("Приватный ключ").color(c_tm()).size(12.0));
                        let mut kp = self
                            .ssh
                            .private_key
                            .as_ref()
                            .map(|p| p.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        if path_input_row(
                            ui,
                            &mut kp,
                            "~/.ssh/id_ed25519",
                            "Выбрать SSH-ключ",
                        ) {
                            if let Some(path) = rfd::FileDialog::new().pick_file() {
                                kp = path.to_string_lossy().into_owned();
                            }
                        }
                        self.ssh.private_key = if kp.is_empty() {
                            None
                        } else {
                            Some(PathBuf::from(kp))
                        };
                        ui.checkbox(&mut self.ssh.use_become, "Использовать sudo (become)");
                        if self.ssh.use_become {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Пользователь:").color(c_tm()));
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.ssh.become_user)
                                        .desired_width(ui.available_width()),
                                );
                            });
                        }
                        ui.add_space(4.0);
                        ui.label(RichText::new("Файл пароля Vault").color(c_tm()).size(12.0));
                        let mut vp = self
                            .ssh
                            .vault_password_file
                            .as_ref()
                            .map(|p| p.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        if path_input_row(
                            ui,
                            &mut vp,
                            "~/.ansible/vault-pass",
                            "Выбрать файл пароля Vault",
                        ) {
                            if let Some(path) = rfd::FileDialog::new().pick_file() {
                                vp = path.to_string_lossy().into_owned();
                            }
                        }
                        self.ssh.vault_password_file = if vp.is_empty() {
                            None
                        } else {
                            Some(PathBuf::from(vp))
                        };
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Параллельных процессов:").color(c_tm()));
                            ui.add(
                                egui::DragValue::new(&mut self.ssh.forks)
                                    .range(1..=100)
                                    .speed(1.0),
                            );
                        });

                        ui.add_space(10.0);
                        let mock_mode = std::env::var("ANSIBLEOPS_MOCK").as_deref() == Ok("1");
                        if self.ui.ansible_version.contains("not installed") && !mock_mode {
                            Frame::none()
                                .fill(c_orange().gamma_multiply(0.12))
                                .rounding(Rounding::same(8.0))
                                .inner_margin(Margin::same(8.0))
                                .show(ui, |ui| {
                                    ui.colored_label(
                                        c_orange(),
                                        RichText::new("Ansible не найден в PATH.").size(12.0),
                                    );
                                    ui.label(
                                        RichText::new("Установите ansible-core или включите")
                                            .size(12.0)
                                            .color(c_tm()),
                                    );
                                    ui.label(
                                        RichText::new("ANSIBLEOPS_MOCK=1 для демо-режима.")
                                            .size(12.0)
                                            .color(c_tm()),
                                    );
                                });
                            ui.add_space(6.0);
                        }
                        ui.add_space(14.0);
                        ui.separator();
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("ХОСТЫ").color(c_tm()).size(12.0).strong());
                            ui.label(
                                RichText::new(format!("{}", self.hosts.len()))
                                    .color(c_cyan())
                                    .size(12.0),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.small_button("Обновить").clicked() {
                                    if let Ok(h) =
                                        parse_inventory(std::path::Path::new(&self.inventory_path))
                                    {
                                        self.hosts = h;
                                    }
                                }
                                if ui
                                    .small_button("📁 Remmina")
                                    .on_hover_text("Импортировать все .remmina из папки")
                                    .clicked()
                                {
                                    self.import_remmina_folder_dialog();
                                }
                            });
                        });
                        if self.hosts.is_empty() {
                            ui.colored_label(c_tm(), "Список пуст — загрузите инвентарь выше.");
                        }
                        for h in &self.hosts {
                            Frame::none()
                                .fill(c_surf())
                                .rounding(Rounding::same(8.0))
                                .inner_margin(Margin::symmetric(9.0, 6.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(&h.name).strong().color(c_tx()));
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                ui.colored_label(c_cyan(), &h.group);
                                            },
                                        );
                                    });
                                    if let Some(ah) = &h.ansible_host {
                                        ui.label(
                                            RichText::new(format!("→ {ah}"))
                                                .color(c_tm())
                                                .size(12.0),
                                        );
                                    }
                                });
                            ui.add_space(3.0);
                        }
                    });
                ui.add_space(6.0);
                let run_button = ui.add_enabled(
                    !running,
                    egui::Button::new(
                        RichText::new(if running {
                            "⏳ Выполняется…"
                        } else {
                            "▶  Запустить playbook  (F5)"
                        })
                        .color(on_accent())
                        .strong(),
                    )
                    .fill(if running { c_surfh() } else { c_green() })
                    .min_size(Vec2::new(ui.available_width(), 42.0))
                    .rounding(Rounding::same(10.0)),
                );
                if run_button
                    .on_hover_text("Запустить playbook с текущими параметрами")
                    .clicked()
                {
                    self.start_run();
                }
                if running {
                    ui.add_space(4.0);
                    let stop_button = ui.add_enabled(
                        true,
                        egui::Button::new(
                            RichText::new("⏹  Остановить")
                                .color(on_accent())
                                .strong(),
                        )
                        .fill(c_red())
                        .min_size(Vec2::new(ui.available_width(), 32.0))
                        .rounding(Rounding::same(10.0)),
                    );
                    if stop_button
                        .on_hover_text("Остановить выполнение (Esc)")
                        .clicked()
                    {
                        self.stop_confirm = true;
                    }
                }
            });

        egui::CentralPanel::default()
            .frame(Frame::none().fill(c_bg()).inner_margin(Margin::same(14.0)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(RichText::new("📜 Журнал выполнения").color(c_purple()));
                    if running {
                        ui.spinner();
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (text, color) = match &state {
                            RunState::Idle => ("Ожидание", c_tm()),
                            RunState::Running => ("Выполняется", c_orange()),
                            RunState::Finished { success: true } => ("Успешно", c_green()),
                            RunState::Finished { success: false } => ("Ошибка", c_red()),
                        };
                        ui.colored_label(color, RichText::new(format!("● {text}")).strong());
                        if let Some(started) = self.session().started_at {
                            let elapsed = chrono::Local::now()
                                .signed_duration_since(started)
                                .num_seconds()
                                .max(0);
                            let mins = elapsed / 60;
                            let secs = elapsed % 60;
                            ui.label(
                                RichText::new(format!("{mins:02}:{secs:02}"))
                                    .monospace()
                                    .color(c_tm()),
                            );
                        }
                    });
                });
                ui.add_space(4.0);

                let auto_scroll = self.ui.auto_scroll;
                let sess = self.session();
                ui.horizontal(|ui| {
                    badge(ui, "OK", sess.summary.ok, c_green());
                    badge(ui, "CHANGED", sess.summary.changed, c_blue());
                    badge(ui, "FAILED", sess.summary.failed, c_red());
                    badge(ui, "SKIPPED", sess.summary.skipped, c_tm());
                });
                ui.add_space(6.0);

                let log_height = (ui.available_height() - 64.0).max(180.0);
                Frame::none()
                    .fill(c_surf())
                    .rounding(Rounding::same(10.0))
                    .stroke(Stroke::new(1.0_f32, c_surfh()))
                    .inner_margin(Margin::same(10.0))
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .stick_to_bottom(auto_scroll)
                            .max_height(log_height)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                if sess.events.is_empty() {
                                    ui.vertical_centered(|ui| {
                                        ui.add_space(log_height / 3.0);
                                        ui.label(
                                            RichText::new("Журнал пуст").color(c_tm()).size(15.0),
                                        );
                                        ui.label(
                                            RichText::new("Нажмите «▶ Запустить playbook» или F5.")
                                                .color(c_tm())
                                                .size(12.0),
                                        );
                                    });
                                }
                                let start = sess.events.len().saturating_sub(2000);
                                if start > 0 {
                                    ui.colored_label(
                                        c_tm(),
                                        format!(
                                            "… показаны последние 2000 из {} событий",
                                            sess.events.len()
                                        ),
                                    );
                                }
                                for ev in &sess.events[start..] {
                                    let (icon, color) = match ev.status {
                                        TaskStatus::Ok => ("✓", c_green()),
                                        TaskStatus::Changed => ("↻", c_blue()),
                                        TaskStatus::Failed => ("✗", c_red()),
                                        TaskStatus::Skipped => ("⊘", c_tm()),
                                        TaskStatus::Running => ("●", c_orange()),
                                        TaskStatus::Pending => ("·", c_tm()),
                                    };
                                    let ts = ev.timestamp.format("%H:%M:%S").to_string();
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(
                                            RichText::new(ts)
                                                .monospace()
                                                .size(12.0)
                                                .color(c_tm().gamma_multiply(0.8)),
                                        );
                                        ui.label(RichText::new(icon).color(color).strong());
                                        if ev.host != "all" {
                                            ui.label(
                                                RichText::new(format!("[{}]", ev.host))
                                                    .monospace()
                                                    .size(12.0)
                                                    .color(c_purple()),
                                            );
                                        }
                                        ui.label(
                                            RichText::new(&ev.output)
                                                .monospace()
                                                .size(12.0)
                                                .color(color),
                                        );
                                    });
                                }
                            });
                    });
                drop(sess);

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.ui.auto_scroll, "Прокручивать автоматически");
                    if ui.button("🧹 Очистить").clicked() {
                        let mut s = self.session();
                        s.events.clear();
                        s.recompute();
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if !self.hosts.is_empty() {
                            ui.label(
                                RichText::new(format!("Хостов в инвентаре: {}", self.hosts.len()))
                                    .color(c_tm())
                                    .size(12.0),
                            );
                        }
                    });
                });
            });
    }

    pub fn show_editor(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(Frame::none().fill(c_bg()).inner_margin(Margin::same(14.0)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(RichText::new("📝 Редактор playbook").color(c_purple()));
                    if let Some(p) = &self.editor.path {
                        ui.label(RichText::new(p.to_string_lossy()).color(c_tm()));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("📂 Открыть").clicked() {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("YAML Files", &["yml", "yaml"])
                                .pick_file()
                            {
                                match self.editor.load(&path) {
                                    Ok(()) => {
                                        self.playbook_path = path.to_string_lossy().into_owned();
                                        self.ui.error_message = None;
                                    }
                                    Err(e) => {
                                        self.ui.error_message =
                                            Some(format!("Ошибка открытия: {e}"))
                                    }
                                }
                            }
                        }
                        if ui.button("💾 Сохранить").clicked() {
                            if let Err(e) = self.editor.save() {
                                self.ui.error_message = Some(format!("Ошибка сохранения: {e}"));
                            } else {
                                self.ui.error_message = None;
                                self.toast("💾 Сохранено".into());
                            }
                        }
                        if self.editor.path.is_none() && ui.button("💾 Сохранить как…").clicked()
                        {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("YAML Files", &["yml", "yaml"])
                                .set_file_name("playbook.yml")
                                .save_file()
                            {
                                match std::fs::write(&path, &self.editor.content) {
                                    Ok(()) => {
                                        self.editor.path = Some(path.clone());
                                        self.playbook_path = path.to_string_lossy().into_owned();
                                        self.toast("💾 Файл сохранён".into());
                                    }
                                    Err(e) => {
                                        self.ui.error_message =
                                            Some(format!("Ошибка сохранения: {e}"))
                                    }
                                }
                            }
                        }
                    });
                });
                if let Some(err) = &self.ui.error_message {
                    ui.add_space(6.0);
                    ui.colored_label(c_red(), RichText::new(format!("⚠ {err}")).strong());
                }
                ui.add_space(8.0);
                self.editor.show(ui);
            });
    }

    pub fn show_constructor(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("constructor_side")
            .default_width(420.0)
            .min_width(350.0)
            .frame(Frame::none().fill(c_bg()).inner_margin(Margin::same(14.0)))
            .show(ctx, |ui| {
                ui.heading(RichText::new("🏗️ Конструктор Playbook").color(c_purple()));
                ui.add_space(12.0);
                ui.label(RichText::new("⚙️ PLAY настройки").color(c_blue()).strong());
                ui.add_space(8.0);
                ui.label(RichText::new("Name").color(c_tm()));
                ui.text_edit_singleline(&mut self.constructor_play.name);
                ui.label(RichText::new("Hosts").color(c_tm()));
                ui.text_edit_singleline(&mut self.constructor_play.hosts);
                ui.checkbox(&mut self.constructor_play.use_become, "Use become (sudo)");
                ui.checkbox(&mut self.constructor_play.gather_facts, "Gather facts");
                ui.add_space(16.0);
                ui.separator();
                ui.add_space(8.0);
                ui.label(RichText::new("📦 Модули").color(c_blue()).strong());
                ui.add_space(4.0);
                egui::ScrollArea::vertical()
                    .max_height(ui.available_height() - 100.0)
                    .show(ui, |ui| {
                        for (category, modules) in ModuleCatalog::categories() {
                            ui.collapsing(category, |ui| {
                                for module in modules {
                                    if ui.button(module).clicked() {
                                        let mut task = ConstructorTask {
                                            module: module.to_string(),
                                            name: format!("{} task", module),
                                            ..Default::default()
                                        };
                                        for param in ModuleCatalog::common_params(module) {
                                            task.params.insert(param.to_string(), String::new());
                                        }
                                        self.constructor_play.tasks.push(task);
                                    }
                                }
                            });
                        }
                    });
            });
        egui::CentralPanel::default()
            .frame(Frame::none().fill(c_bg()).inner_margin(Margin::same(14.0)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(RichText::new("📋 Задачи").color(c_purple()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("👁 Предпросмотр YAML").clicked() {
                            self.show_yaml_preview = !self.show_yaml_preview;
                        }
                        if ui.button("💾 Сохранить как playbook").clicked() {
                            self.save_constructor_to_file();
                        }
                    });
                });
                ui.add_space(8.0);
                if self.show_yaml_preview {
                    ui.collapsing("📄 YAML Preview", |ui| {
                        let mut yaml = self.constructor_to_yaml();
                        egui::ScrollArea::vertical()
                            .max_height(300.0)
                            .show(ui, |ui| {
                                ui.add(
                                    egui::TextEdit::multiline(&mut yaml)
                                        .interactive(false)
                                        .font(egui::FontId::monospace(12.0))
                                        .desired_width(f32::INFINITY),
                                );
                            });
                    });
                    ui.add_space(8.0);
                }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if self.constructor_play.tasks.is_empty() {
                        ui.colored_label(c_tm(), "Добавьте задачи из панели слева →");
                    }
                    let task_count = self.constructor_play.tasks.len();
                    let mut remove_task = None;
                    for idx in 0..task_count {
                        let frame = Frame::none()
                            .fill(c_surf())
                            .rounding(Rounding::same(10.0))
                            .inner_margin(Margin::same(12.0));
                        let task_module = self.constructor_play.tasks[idx].module.clone();
                        let task_name = self.constructor_play.tasks[idx].name.clone();
                        let task_when = self.constructor_play.tasks[idx].when_condition.clone();
                        let task_register = self.constructor_play.tasks[idx].register_var.clone();
                        let task_notify = self.constructor_play.tasks[idx].notify_handler.clone();
                        frame.show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("{}. {}", idx + 1, task_module))
                                        .color(c_blue())
                                        .strong(),
                                );
                                let mut name = task_name;
                                ui.text_edit_singleline(&mut name);
                                self.constructor_play.tasks[idx].name = name;
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui.button("🗑️").clicked() {
                                        remove_task = Some(idx);
                                    }
                                    if idx > 0 && ui.button("↑").clicked() {
                                        self.constructor_play.tasks.swap(idx, idx - 1);
                                    }
                                    if idx < self.constructor_play.tasks.len() - 1
                                        && ui.button("↓").clicked()
                                    {
                                        self.constructor_play.tasks.swap(idx, idx + 1);
                                    }
                                });
                            });
                            ui.add_space(4.0);
                            ui.label(RichText::new("Параметры модуля:").color(c_tm()));
                            let module = self.constructor_play.tasks[idx].module.clone();
                            let common = ModuleCatalog::common_params(&module);
                            let mut keys: Vec<String> = Vec::new();
                            for p in &common {
                                if self.constructor_play.tasks[idx].params.contains_key(*p) {
                                    keys.push((*p).to_string());
                                }
                            }
                            let mut custom: Vec<String> = self.constructor_play.tasks[idx]
                                .params
                                .keys()
                                .filter(|k| !common.contains(&k.as_str()))
                                .cloned()
                                .collect();
                            custom.sort();
                            keys.extend(custom);
                            let mut remove_param: Option<String> = None;
                            for key in keys {
                                let mut value = self.constructor_play.tasks[idx]
                                    .params
                                    .get(&key)
                                    .cloned()
                                    .unwrap_or_default();
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(format!("{}:", key)).color(c_green()));
                                    if ui.text_edit_singleline(&mut value).changed() {
                                        self.constructor_play.tasks[idx]
                                            .params
                                            .insert(key.clone(), value);
                                    }
                                    if ui
                                        .small_button("✖")
                                        .on_hover_text("Удалить параметр")
                                        .clicked()
                                    {
                                        remove_param = Some(key.clone());
                                    }
                                });
                            }
                            if let Some(key) = remove_param {
                                self.constructor_play.tasks[idx].params.remove(&key);
                            }
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("+ параметр:").color(c_tm()));
                                ui.add(
                                    egui::TextEdit::singleline(
                                        &mut self.constructor_play.tasks[idx].new_param_key,
                                    )
                                    .hint_text("имя_параметра")
                                    .desired_width(160.0),
                                );
                                if ui.button("➕").clicked() {
                                    let key = self.constructor_play.tasks[idx]
                                        .new_param_key
                                        .trim()
                                        .to_string();
                                    if key.is_empty()
                                        || !key
                                            .chars()
                                            .all(|c| c.is_ascii_alphanumeric() || c == '_')
                                    {
                                        self.toast(
                                            "⚠ Имя параметра: только A-Z, a-z, 0-9 и _".into(),
                                        );
                                    } else {
                                        let mut duplicate = false;
                                        {
                                            let task = &mut self.constructor_play.tasks[idx];
                                            match task.params.entry(key.clone()) {
                                                std::collections::hash_map::Entry::Occupied(_) => {
                                                    duplicate = true;
                                                }
                                                std::collections::hash_map::Entry::Vacant(e) => {
                                                    e.insert(String::new());
                                                    task.new_param_key.clear();
                                                }
                                            }
                                        }
                                        if duplicate {
                                            self.toast(format!("⚠ Параметр {key} уже есть"));
                                        }
                                    }
                                }
                            });
                            let (module_title, module_desc, module_params) =
                                ModuleReference::get_module_info(&module);
                            ui.collapsing(
                                format!("📖 Справка: {} — {}", module, module_title),
                                |ui| {
                                    ui.label(RichText::new(module_desc).color(c_tm()));
                                    ui.add_space(4.0);
                                    ui.label(RichText::new("Доступные параметры:").strong());
                                    for param in module_params {
                                        ui.label(format!("  • {}", param));
                                    }
                                },
                            );
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.checkbox(
                                    &mut self.constructor_play.tasks[idx].use_become,
                                    "become",
                                );
                                ui.checkbox(
                                    &mut self.constructor_play.tasks[idx].ignore_errors,
                                    "ignore_errors",
                                );
                            });
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("when:").color(c_tm()));
                                let mut when = task_when;
                                ui.text_edit_singleline(&mut when);
                                self.constructor_play.tasks[idx].when_condition = when;
                            });
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("register:").color(c_tm()));
                                let mut reg = task_register;
                                ui.text_edit_singleline(&mut reg);
                                self.constructor_play.tasks[idx].register_var = reg;
                            });
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("notify:").color(c_tm()));
                                let mut notif = task_notify;
                                ui.text_edit_singleline(&mut notif);
                                self.constructor_play.tasks[idx].notify_handler = notif;
                            });
                        });
                        ui.add_space(6.0);
                    }
                    if let Some(i) = remove_task {
                        if i < self.constructor_play.tasks.len() {
                            self.constructor_play.tasks.remove(i);
                        }
                    }
                });
            });
    }

    pub fn show_admin(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().frame(Frame::none().fill(c_bg()).inner_margin(Margin::same(14.0))).show(ctx, |ui| {
            ui.heading(RichText::new("🛠️ Административные модули").color(c_purple()));
            ui.add_space(8.0);
            ui.collapsing("📖 Как использовать админ-модули?", |ui| {
                ui.label(RichText::new("Быстрое выполнение задач управления системами через GUI.").color(c_tm()));
                ui.label("• Выберите модуль → действие → имя → 'Выполнить задачу'");
            });
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Целевые хосты").color(c_tm()));
                    ui.text_edit_singleline(&mut self.admin_action.target_hosts);
                    ui.label(RichText::new("Модуль").color(c_tm()));
                    egui::ComboBox::from_id_salt("admin_mod").selected_text(self.admin_action.module_type_to_str()).show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.admin_action.module_type, AdminModuleType::Package, "Package (Установка ПО)");
                        ui.selectable_value(&mut self.admin_action.module_type, AdminModuleType::Service, "Service (Управление службами)");
                        ui.selectable_value(&mut self.admin_action.module_type, AdminModuleType::User, "User (Пользователи)");
                        ui.selectable_value(&mut self.admin_action.module_type, AdminModuleType::File, "File (Файлы/Конфиги)");
                    });
                    let module_hint = match self.admin_action.module_type {
                        AdminModuleType::Package => "Действия: install, remove, update. Имя: название пакета (nginx, httpd, vim)",
                        AdminModuleType::Service => "Действия: started, stopped, restarted, enabled, disabled. Имя: название сервиса (sshd, nginx, docker)",
                        AdminModuleType::User => "Действия: present, absent. Имя: имя пользователя",
                        AdminModuleType::File => "Действия: present, absent, directory. Имя: путь к файлу (/etc/nginx/nginx.conf)",
                    };
                    ui.label(RichText::new(module_hint).color(c_blue()).small());
                    ui.label(RichText::new("Действие").color(c_tm()));
                    ui.text_edit_singleline(&mut self.admin_action.action);
                    ui.label(RichText::new("Имя").color(c_tm()));
                    ui.text_edit_singleline(&mut self.admin_action.name);
                    ui.label(RichText::new("Доп. аргументы").color(c_tm()));
                    ui.text_edit_singleline(&mut self.admin_action.extra_args);
                    ui.checkbox(&mut self.admin_action.use_become, "Use become (sudo)");
                    ui.checkbox(&mut self.admin_action.check_mode, "Check mode (Dry Run)");
                    ui.add_space(16.0);
                    if ui.button("▶ Выполнить задачу").clicked() {
                        if let Err(e) = self.admin_action.validate() {
                            self.toast(format!("⚠ {e}"));
                        } else {
                            let tx = self.job_tx.clone();
                            let action = self.admin_action.clone();
                            let inv = self.inventory_path.clone();
                            tokio::spawn(async move {
                                let _ = AdHocRunner::run_admin_action(action, &inv, tx).await;
                            });
                            self.toast("🛠 Задача запущена".into());
                        }
                    }
                });
                ui.vertical(|ui| {
                    ui.label(RichText::new("📊 Активные задачи").color(c_blue()));
                    egui::ScrollArea::vertical().max_height(400.0).show(ui, |ui| {
                        for job in &self.background_jobs {
                            let color = match job.status.as_str() { "Success" => c_green(), "Failed" => c_red(), _ => c_orange() };
                            Frame::none().fill(c_surf()).rounding(Rounding::same(8.0)).inner_margin(Margin::same(9.0)).show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(&job.name).strong().color(c_tx()));
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| { ui.colored_label(color, &job.status); });
                                });
                                ui.add(egui::ProgressBar::new(job.progress).show_percentage());
                                ui.collapsing("📋 Вывод", |ui| { for line in &job.output { ui.label(RichText::new(line).monospace().small().color(c_tx())); } });
                            });
                            ui.add_space(4.0);
                        }
                    });
                });
            });
        });
    }

    pub fn show_adhoc(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().frame(Frame::none().fill(c_bg()).inner_margin(Margin::same(14.0))).show(ctx, |ui| {
            ui.heading(RichText::new("💻 Ad-Hoc консоль").color(c_purple()));
            ui.add_space(8.0);
            ui.collapsing("📖 Что это и зачем?", |ui| {
                ui.label(RichText::new("Ad-Hoc — разовые команды Ansible БЕЗ создания playbook. Нужны для быстрых операций: проверить связь, перезапустить сервис, поставить пакет, собрать факт.").color(c_tm()));
                ui.label(RichText::new("Формат: ansible <хосты> -m <модуль> -a '<аргументы>'").color(c_blue()).monospace());
                ui.label("• ansible all -m ping — проверить связь со всеми");
                ui.label("• ansible webservers -m service -a 'name=nginx state=restarted'");
                ui.label("• ansible all -m dnf -a 'name=vim state=present'");
            });
            ui.add_space(12.0);
            let mut run_adhoc = false;
            ui.horizontal(|ui| {
                let height = ui.spacing().interact_size.y.max(24.0);
                ui.label(RichText::new("Хосты:").color(c_tm()));
                let hosts_w = (ui.available_width() - 270.0).max(180.0);
                ui.add_sized(
                    [hosts_w, height],
                    egui::TextEdit::singleline(&mut self.admin_action.target_hosts),
                );
                ui.label(RichText::new("Модуль:").color(c_tm()));
                let modules = vec![
                    "ping", "shell", "command", "apt", "yum", "dnf", "service", "user", "copy",
                    "template", "file", "debug", "setup",
                ];
                egui::ComboBox::from_id_salt("adhoc_mod")
                    .selected_text(&self.adhoc_module)
                    .width(170.0)
                    .show_ui(ui, |ui| {
                        for m in modules {
                            ui.selectable_value(&mut self.adhoc_module, m.to_string(), m);
                        }
                    });
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Аргументы:").color(c_tm()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let height = ui.spacing().interact_size.y.max(24.0);
                    if ui.add(primary_button("▶ Выполнить")).clicked() {
                        run_adhoc = true;
                    }
                    let args_w = ui.available_width().max(120.0);
                    ui.add_sized(
                        [args_w, height],
                        egui::TextEdit::singleline(&mut self.adhoc_args)
                            .horizontal_align(Align::LEFT),
                    );
                });
            });
            if run_adhoc {
                let hosts = self.admin_action.target_hosts.trim().to_string();
                if let Err(e) = ops::validate_hosts_input(&hosts) {
                    self.toast(format!("⚠ {e}"));
                } else if self.adhoc_module.trim().is_empty() {
                    self.toast("⚠ Укажите модуль".into());
                } else if self.adhoc_args.chars().any(|c| c.is_control()) {
                    self.toast("⚠ Аргументы содержат управляющие символы".into());
                } else {
                    self.spawn_raw(
                        hosts,
                        self.adhoc_module.clone(),
                        self.adhoc_args.clone(),
                    );
                    self.toast("💻 Ad-Hoc запущена".into());
                }
            }
            ui.add_space(12.0);
            ui.collapsing("📚 Справочник модулей", |ui| {
                egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                    for module in vec!["ping", "apt", "yum", "dnf", "service", "user", "copy", "file", "command", "shell", "debug", "setup"] {
                        let (title, desc, params) = ModuleReference::get_module_info(module);
                        ui.collapsing(format!("{} — {}", module, title), |ui| {
                            ui.label(RichText::new(desc).color(c_tm()));
                            if !params.is_empty() {
                                ui.label(RichText::new("Параметры:").strong());
                                for param in params { ui.label(format!("  • {}", param)); }
                            }
                        });
                    }
                });
            });
            ui.add_space(12.0);
            ui.label(RichText::new("📜 Вывод:").strong());
            let out_h = (ui.available_height() - 24.0).max(120.0);
            Frame::none()
                .fill(c_surf())
                .stroke(Stroke::new(1.0_f32, c_surfh()))
                .rounding(Rounding::same(10.0))
                .inner_margin(Margin::same(10.0))
                .show(ui, |ui| {
                    ui.set_min_height(out_h);
                    ui.set_max_height(out_h);
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            for line in &self.ops.ops_log {
                                ui.label(RichText::new(line).color(c_tx()).monospace());
                            }
                        });
                });
        });
    }

    pub fn show_library(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(Frame::none().fill(c_bg()).inner_margin(Margin::same(14.0)))
            .show(ctx, |ui| {
                ui.heading(RichText::new("📚 Библиотека готовых решений").color(c_purple()));
                ui.add_space(8.0);
                ui.collapsing(
                    "📖 Как использовать библиотеку?",
                    |ui| {
                        ui.label(
                            RichText::new("Готовые playbook'и для типичных задач.").color(c_tm()),
                        );
                        ui.label("• '📋 Копировать в Editor' — отредактировать");
                        ui.label("• '▶ Deploy' — сохранить во временный файл и сразу запустить");
                    },
                );
                ui.add_space(12.0);
                for pb in get_builtin_library() {
                    Frame::none()
                        .fill(c_surf())
                        .rounding(Rounding::same(10.0))
                        .inner_margin(Margin::same(14.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(&pb.name).strong().size(16.0).color(c_tx()),
                                    );
                                    ui.label(RichText::new(&pb.category).color(c_cyan()));
                                    ui.label(RichText::new(&pb.description).color(c_tm()));
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui.button("📋 Копировать в Editor").clicked() {
                                        self.editor.content = pb.yaml_content.clone();
                                        self.tab = Tab::Editor;
                                    }
                                    if ui.button("▶ Deploy").clicked() {
                                        match write_generated_playbook(
                                            &format!("lib_{}", pb.id),
                                            &pb.yaml_content,
                                        ) {
                                            Ok(path) => {
                                                let old = self.playbook_path.clone();
                                                self.playbook_path =
                                                    path.to_string_lossy().into_owned();
                                                let started = self.start_run();
                                                self.playbook_path = old;
                                                if started {
                                                    self.toast(format!("🚀 Запуск: {}", pb.name));
                                                }
                                            }
                                            Err(e) => {
                                                self.ui.error_message = Some(e.clone());
                                                self.toast(format!("⚠ {e}"));
                                            }
                                        }
                                    }
                                });
                            });
                        });
                    ui.add_space(8.0);
                }
            });
    }

    pub fn show_graph(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(Frame::none().fill(c_bg()).inner_margin(Margin::same(14.0)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(RichText::new("🕸 Граф зависимостей задач").color(c_purple()));
                    if let Some(g) = &self.graph {
                        if g.order_changed {
                            ui.colored_label(c_orange(), "⚠️ Порядок изменён");
                            if ui.button("💾 Сохранить в playbook").clicked() {
                                self.save_playbook_order();
                            }
                        }
                    }
                });
                ui.add_space(8.0);
                if let Some(g) = &mut self.graph {
                    ui.label(
                        RichText::new("💡 Перетащите узлы мышью, чтобы изменить порядок задач")
                            .color(c_tm()),
                    );
                    ui.label(
                        RichText::new(format!(
                            "Узлов: {} | Связей: {}",
                            g.graph.node_count(),
                            g.graph.edge_count()
                        ))
                        .color(c_tm()),
                    );
                    ui.add_space(8.0);
                    Frame::none()
                        .fill(c_surf())
                        .rounding(Rounding::same(10.0))
                        .stroke(Stroke::new(1.0_f32, c_surfh()))
                        .inner_margin(Margin::same(12.0))
                        .show(ui, |ui| {
                            if let Some(pb) = &mut self.playbook_data {
                                draw_graph(ui, g, pb);
                            } else {
                                ui.colored_label(c_tm(), "Нет данных плейбука");
                            }
                        });
                    ui.add_space(8.0);
                    ui.collapsing("📋 Текущий порядок задач", |ui| {
                        if let Some(pb) = &self.playbook_data {
                            for (i, task) in pb.tasks.iter().enumerate() {
                                ui.label(format!("{}. {}", i + 1, task.name));
                            }
                        }
                    });
                } else {
                    ui.colored_label(
                        c_tm(),
                        "Playbook ещё не загружен. Нажмите «Загрузить playbook» или откройте его на вкладке «Запуск».",
                    );
                    ui.add_space(8.0);
                    if ui.button("📝 Загрузить playbook").clicked() {
                        self.load_playbook_graph();
                    }
                }
            });
    }

    pub fn show_terraform(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("tf_side")
            .default_width(350.0)
            .min_width(280.0)
            .frame(Frame::none().fill(c_bg()).inner_margin(Margin::same(14.0)))
            .show(ctx, |ui| {
                ui.heading(RichText::new("🌍 Terraform").color(c_purple()));
                ui.add_space(8.0);
                let mut wd = self.tf.workdir.to_string_lossy().into_owned();
                ui.label(RichText::new("Рабочий каталог").color(c_tm()));
                ui.horizontal(|ui| {
                    ui.text_edit_singleline(&mut wd);
                    if ui.button("📂").clicked() {
                        if let Some(path) = rfd::FileDialog::new().pick_folder() {
                            wd = path.to_string_lossy().into_owned();
                        }
                    }
                });
                self.tf.workdir = PathBuf::from(wd);
                ui.checkbox(
                    &mut self.tf.auto_approve,
                    "Auto-approve (разрешить apply/destroy)",
                );
                if !self.tf.auto_approve {
                    ui.label(
                        RichText::new("Для apply и destroy включите Auto-approve.")
                            .color(c_tm())
                            .size(12.0),
                    );
                }
                ui.add_space(12.0);
                let tf_running = self.tf_running;
                if tf_running {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new("Terraform выполняется…").color(c_orange()));
                    });
                    ui.add_space(6.0);
                }
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(!tf_running, egui::Button::new("🔧 init"))
                        .clicked()
                    {
                        self.start_tf("init");
                    }
                    if ui
                        .add_enabled(!tf_running, egui::Button::new("📋 plan"))
                        .clicked()
                    {
                        self.start_tf("plan");
                    }
                    if ui
                        .add_enabled(
                            !tf_running && self.tf.auto_approve,
                            egui::Button::new("▶ apply"),
                        )
                        .clicked()
                    {
                        self.start_tf("apply");
                    }
                    if ui
                        .add_enabled(
                            !tf_running && self.tf.auto_approve,
                            egui::Button::new("💣 destroy"),
                        )
                        .clicked()
                    {
                        self.tf_confirm_destroy = true;
                    }
                });
            });
        egui::CentralPanel::default()
            .frame(Frame::none().fill(c_bg()).inner_margin(Margin::same(14.0)))
            .show(ctx, |ui| {
                ui.heading(RichText::new("📜 Вывод Terraform").color(c_purple()));
                ui.add_space(8.0);
                Frame::none()
                    .fill(c_surf())
                    .rounding(Rounding::same(10.0))
                    .stroke(Stroke::new(1.0_f32, c_surfh()))
                    .inner_margin(Margin::same(10.0))
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .stick_to_bottom(true)
                            .show(ui, |ui| {
                                if self.tf_log.is_empty() {
                                    ui.colored_label(
                                        c_tm(),
                                        "Выберите команду terraform (init / plan / apply / destroy).",
                                    );
                                }
                                for ev in &self.tf_log {
                                    let c = if ev.is_error { c_red() } else { c_tx() };
                                    ui.label(RichText::new(&ev.line).color(c).monospace());
                                }
                            });
                    });
            });
    }

    pub fn show_tools(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().frame(Frame::none().fill(c_bg()).inner_margin(Margin::same(14.0))).show(ctx, |ui| {
            ui.heading(RichText::new("🧰 Инструменты").color(c_purple()));
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.collapsing("🩺 Диагностика (ping / ssh / порт)", |ui| {
                    ui.label(RichText::new("Проверяет каждый хост из inventory: доступен ли по ping, открыт ли SSH(22) и ваш порт. Работает в фоне.").color(c_tm()));
                    ui.horizontal(|ui| {
                        ui.label("Порт:"); ui.text_edit_singleline(&mut self.diag_port);
                        if ui.button("▶ Проверить все хосты").clicked() {
                            let port = match validation::validate_port(&self.diag_port) {
                                Ok(p) => p,
                                Err(e) => {
                                    self.toast(format!("⚠ {e}"));
                                    return;
                                }
                            };
                            if self.hosts.is_empty() {
                                match parse_inventory(std::path::Path::new(&self.inventory_path)) { Ok(h) => self.hosts = h, Err(e) => self.ui.error_message = Some(format!("Ошибка загрузки инвентаря: {e}")) }
                            }
                            if self.hosts.is_empty() {
                                self.toast("⚠️ Нет хостов: загрузите inventory".into());
                            } else {
                                let hosts: Vec<(String, u16)> = self.hosts.iter()
                                    .map(|h| (h.ansible_host.clone().unwrap_or_else(|| h.name.clone()), port))
                                    .collect();
                                let (tx, rx) = std::sync::mpsc::channel();
                                self.diag_rx = Some(rx);
                                std::thread::spawn(move || {
                                    let res: Vec<DiagResult> = hosts.iter().map(|(h, p)| diagnostics::check_host(h, *p)).collect();
                                    let _ = tx.send(res);
                                });
                                self.toast("🩺 Диагностика запущена...".into());
                            }
                        }
                    });
                    for r in &self.diag_results {
                        ui.horizontal(|ui| {
                            ui.colored_label(if r.ping_ok { c_green() } else { c_red() }, if r.ping_ok { "● ping" } else { "○ ping" });
                            ui.colored_label(if r.ssh_ok { c_green() } else { c_red() }, if r.ssh_ok { "● ssh:22" } else { "○ ssh:22" });
                            ui.colored_label(if r.port_ok { c_green() } else { c_red() }, format!("{} port:{}", if r.port_ok { "●" } else { "○" }, r.port));
                            ui.label(&r.host);
                        });
                    }
                });

                ui.collapsing("🔐 Ansible Vault", |ui| {
                    ui.label(RichText::new("Шифрование секретов. Выберите файл → 🔒 Encrypt или 🔓 Decrypt. Путь к пароль-файлу — в поле рядом.").color(c_tm()));
                    ui.horizontal(|ui| {
                        ui.text_edit_singleline(&mut self.vault_file);
                        if ui.button("📂").clicked() { if let Some(p) = rfd::FileDialog::new().pick_file() { self.vault_file = p.to_string_lossy().into_owned(); } }
                        ui.text_edit_singleline(&mut self.vault_pass);
                    });
                    ui.horizontal(|ui| {
                        let pf = if self.vault_pass.is_empty() {
                            None
                        } else {
                            Some(self.vault_pass.clone())
                        };
                        if ui.button("🔒 Encrypt").clicked() {
                            match validation::validate_file_path(&self.vault_file, true) {
                                Ok(()) => {
                                    self.vault_out = match vault::run(
                                        "encrypt",
                                        &self.vault_file,
                                        pf.as_deref(),
                                    ) {
                                        Ok(out) => out,
                                        Err(e) => {
                                            self.toast(format!("⚠ {e}"));
                                            format!("error: {e}")
                                        }
                                    };
                                }
                                Err(e) => {
                                    self.vault_out = format!("error: {e}");
                                    self.toast(format!("⚠ {e}"));
                                }
                            }
                        }
                        if ui.button("🔓 Decrypt").clicked() {
                            match validation::validate_file_path(&self.vault_file, true) {
                                Ok(()) => {
                                    self.vault_out = match vault::run(
                                        "decrypt",
                                        &self.vault_file,
                                        pf.as_deref(),
                                    ) {
                                        Ok(out) => out,
                                        Err(e) => {
                                            self.toast(format!("⚠ {e}"));
                                            format!("error: {e}")
                                        }
                                    };
                                }
                                Err(e) => {
                                    self.vault_out = format!("error: {e}");
                                    self.toast(format!("⚠ {e}"));
                                }
                            }
                        }
                    });
                    ui.label(RichText::new(&self.vault_out).monospace().small());
                });

                ui.collapsing("📦 Локальный RPM-репозиторий", |ui| {
                    ui.label(RichText::new("Папка с .rpm. Кнопка createrepo создаёт repodata — хосты РЕДОС ставят пакеты по сети без интернета.").color(c_tm()));
                    ui.horizontal(|ui| {
                        ui.text_edit_singleline(&mut self.rpm_git.rpm_dir);
                        if ui.button("📂").clicked() { if let Some(p) = rfd::FileDialog::new().pick_folder() { self.rpm_git.rpm_dir = p.to_string_lossy().into_owned(); } }
                        if ui.button("🛠 createrepo").clicked() {
                            match validation::validate_dir_path(&self.rpm_git.rpm_dir) {
                                Ok(()) => match rpmrepo::createrepo(&self.rpm_git.rpm_dir) {
                                    Ok(out) => {
                                        self.rpm_git.rpm_out = out;
                                        self.toast("📦 repodata создана".into());
                                    }
                                    Err(e) => {
                                        self.rpm_git.rpm_out = format!("error: {e}");
                                        self.toast(format!("⚠ Не удалось создать repodata: {e}"));
                                    }
                                },
                                Err(e) => self.toast(format!("⚠ {e}")),
                            }
                        }
                    });
                    let rpms = rpmrepo::list_rpms(&self.rpm_git.rpm_dir);
                    ui.label(format!("Пакетов: {}", rpms.len()));
                    for r in rpms.iter().take(20) { ui.label(format!("  • {}", r)); }
                    ui.label(RichText::new(&self.rpm_git.rpm_out).monospace().small());
                });

                ui.collapsing("🔗 Git (версионирование плейбуков)", |ui| {
                    ui.label(RichText::new("Системный git в выбранной папке: status/log/commit — откат изменений и командная работа.").color(c_tm()));
                    ui.horizontal(|ui| {
                        ui.text_edit_singleline(&mut self.rpm_git.git_dir);
                        if ui.button("📂").clicked() { if let Some(p) = rfd::FileDialog::new().pick_folder() { self.rpm_git.git_dir = p.to_string_lossy().into_owned(); } }
                    });
                    ui.horizontal(|ui| {
                        if ui.button("📊 status").clicked() {
                            match validation::validate_dir_path(&self.rpm_git.git_dir) {
                                Ok(()) => match gitops::run_result(
                                    &self.rpm_git.git_dir,
                                    &["status", "--short"],
                                ) {
                                    Ok(s) => {
                                        self.rpm_git.git_out = if s.is_empty() {
                                            "Рабочее дерево чисто".into()
                                        } else {
                                            s
                                        };
                                    }
                                    Err(e) => {
                                        self.rpm_git.git_out = format!("git error: {e}");
                                        self.toast(format!("⚠ git: {e}"));
                                    }
                                },
                                Err(e) => {
                                    self.rpm_git.git_out = format!("error: {e}");
                                    self.toast(format!("⚠ {e}"));
                                }
                            }
                        }
                        if ui.button("📜 log").clicked() {
                            match validation::validate_dir_path(&self.rpm_git.git_dir) {
                                Ok(()) => match gitops::run_result(
                                    &self.rpm_git.git_dir,
                                    &["log", "--oneline", "-5"],
                                ) {
                                    Ok(s) => self.rpm_git.git_out = s,
                                    Err(e) => {
                                        self.rpm_git.git_out = format!("git error: {e}");
                                        self.toast(format!("⚠ git: {e}"));
                                    }
                                },
                                Err(e) => {
                                    self.rpm_git.git_out = format!("error: {e}");
                                    self.toast(format!("⚠ {e}"));
                                }
                            }
                        }
                        ui.text_edit_singleline(&mut self.rpm_git.git_msg);
                        if ui.button("💾 commit all").clicked() {
                            match gitops::commit_all(
                                &self.rpm_git.git_dir,
                                &self.rpm_git.git_msg,
                            ) {
                                Ok(out) => {
                                    self.rpm_git.git_out = if out.is_empty() {
                                        "Коммит создан".into()
                                    } else {
                                        out
                                    };
                                    self.toast("🔗 Коммит создан".into());
                                }
                                Err(e) => {
                                    self.rpm_git.git_out = format!("git error: {e}");
                                    self.toast(format!("⚠ Коммит не создан: {e}"));
                                }
                            }
                        }
                    });
                    ui.label(RichText::new(&self.rpm_git.git_out).monospace().small());
                });

                ui.collapsing("🕐 Планировщик задач", |ui| {
                    ui.label(RichText::new("Пока приложение открыто, playbook запускается каждые N минут.").color(c_tm()));
                    if ui.button("➕ Добавить текущий playbook").clicked() {
                        self.scheduler_compliance.sched_tasks.push(SchedTask { playbook: self.playbook_path.clone(), inventory: self.inventory_path.clone(), interval_min: 60, last_run: Some(std::time::Instant::now()) });
                    }
                    let mut remove: Vec<usize> = Vec::new();
                    for (i, t) in self.scheduler_compliance.sched_tasks.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            ui.add(egui::DragValue::new(&mut t.interval_min).range(1..=1440).suffix(" мин"));
                            ui.label(&t.playbook);
                            if ui.button("🗑️").clicked() { remove.push(i); }
                        });
                    }
                    for i in remove.into_iter().rev() { self.scheduler_compliance.sched_tasks.remove(i); }
                });

                ui.collapsing("🤖 Zabbix (отправка метрик)", |ui| {
                    ui.label(RichText::new("Отправка метрики по протоколу Zabbix sender (host/key/value).").color(c_tm()));
                    ui.horizontal(|ui| {
                        ui.label("Server:"); ui.text_edit_singleline(&mut self.zabbix.server);
                        ui.label("Port:"); ui.text_edit_singleline(&mut self.zabbix.port);
                    });
                    let zabbix_busy = self.zabbix_rx.is_some();
                    if ui
                        .add_enabled(
                            !zabbix_busy,
                            egui::Button::new(if zabbix_busy {
                                "⏳ Отправка..."
                            } else {
                                "📡 Отправить тестовую метрику"
                            }),
                        )
                        .clicked()
                    {
                        match validation::validate_port(&self.zabbix.port) {
                            Ok(port) => {
                                let server = self.zabbix.server.trim().to_string();
                                if server.is_empty() {
                                    self.toast("⚠ Укажите адрес Zabbix-сервера".into());
                                } else {
                                    let (tx, rx) = std::sync::mpsc::channel();
                                    self.zabbix_rx = Some(rx);
                                    self.zabbix.output = "⏳ Отправка метрики...".into();
                                    std::thread::spawn(move || {
                                        let res = zabbix::send(
                                            &server,
                                            port,
                                            "ansibleops",
                                            "ansibleops.status",
                                            "1",
                                        );
                                        let _ = tx.send(res);
                                    });
                                    self.toast("⏳ Отправка метрики Zabbix...".into());
                                }
                            }
                            Err(e) => self.toast(format!("⚠ {e}")),
                        }
                    }
                    if zabbix_busy {
                        ui.label(RichText::new("Отправка…").color(c_tm()).size(12.0));
                    }
                    ui.label(RichText::new(&self.zabbix.output).monospace().small());
                });

                ui.collapsing("📡 REST API / веб-режим", |ui| {
                    ui.label(RichText::new("Read-only API: статус и /api/history (JSON). Требуется bearer-токен.").color(c_tm()));
                    ui.label(RichText::new("⚠️ Не запускайте на 0.0.0.0 без ограничения доступа: API не имеет TLS и RBAC.").color(c_orange()));
                    ui.horizontal(|ui| {
                        ui.label("Bind:");
                        ui.add(egui::TextEdit::singleline(&mut self.web.bind).desired_width(110.0));
                        ui.label("Порт:");
                        ui.add(egui::TextEdit::singleline(&mut self.web.api_port).desired_width(60.0));
                    });
                    ui.horizontal(|ui| {
                        ui.label("Токен:");
                        ui.monospace(&self.web.token);
                        if ui.button("🔄").clicked() { self.web.token = webapi::generate_token(); }
                    });
                    if !self.web.enabled {
                        if ui.add(primary_button("🌐 Запустить Web API")).clicked() {
                            let port = match validation::validate_port(&self.web.api_port) {
                                Ok(p) => p,
                                Err(e) => {
                                    self.toast(format!("⚠ {e}"));
                                    return;
                                }
                            };
                            if self.web.bind.trim().is_empty() {
                                self.toast("⚠ Укажите bind-адрес (например, 127.0.0.1)".into());
                                return;
                            }
                            let dir = self.history_store.clone().map(|s| s.dir.to_string_lossy().into_owned()).unwrap_or_default();
                            match webapi::start(port, &self.web.bind, &self.web.token, dir) {
                                Ok(_) => { self.web.enabled = true; self.toast(format!("🌐 Web API: http://{}:{}", self.web.bind, port)); }
                                Err(e) => self.toast(format!("🌐 Ошибка: {e}")),
                            }
                        }
                    } else {
                        ui.colored_label(c_green(), format!("● Web API активен: http://{}:{} (доступ только с токеном)", self.web.bind, self.web.api_port));
                        ui.label(RichText::new("Остановка — только перезапуском приложения.").color(c_tm()).size(12.0));
                    }
                });

                ui.collapsing("📄 Экспорт отчёта (HTML / JSON / CSV)", |ui| {
                    ui.label(RichText::new("Формат → 'Экспортировать' → диалог выбора места сохранения.").color(c_tm()));
                    ui.horizontal(|ui| {
                        ui.label("Формат:");
                        egui::ComboBox::from_id_salt("rep_fmt").selected_text(self.report_format.to_uppercase()).show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.report_format, "html".into(), "HTML");
                            ui.selectable_value(&mut self.report_format, "json".into(), "JSON");
                            ui.selectable_value(&mut self.report_format, "csv".into(), "CSV");
                        });
                        if ui.button("📄 Экспортировать...").clicked() {
                            let ext = self.report_format.clone();
                            let content = {
                                let s = self.session();
                                match ext.as_str() { "json" => report::to_json(&s), "csv" => report::to_csv(&s), _ => report::to_html(&s) }
                            };
                            let name = format!("report_{}.{}", chrono::Local::now().format("%Y%m%d_%H%M%S"), ext);
                            if let Some(path) = rfd::FileDialog::new().set_file_name(&name).add_filter("Report", &[ext.as_str()]).save_file() {
                                match std::fs::write(&path, content) {
                                    Ok(_) => self.toast(format!("📄 Сохранено: {}", path.display())),
                                    Err(e) => self.toast(format!("Ошибка: {}", e)),
                                }
                            }
                        }
                    });
                });

                ui.collapsing("📡 Event-правила (автореакция)", |ui| {
                    ui.label(RichText::new("Каждые 60 сек проверяет условия; при нарушении — уведомление и/или действие (с cooldown, лимитом и подтверждением).").color(c_tm()));
                    ui.label(RichText::new("⚠️ Произвольный shell в действии всегда требует ручного подтверждения.").color(c_orange()));
                    if ui.button("➕ Правило").clicked() {
                        self.ops.rules.push(EventRule::default());
                    }
                    let mut rm: Vec<usize> = Vec::new();
                    for (i, r) in self.ops.rules.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut r.enabled, "");
                            egui::ComboBox::from_id_salt(format!("rule{}", i)).selected_text(&r.kind).show_ui(ui, |ui| {
                                for k in ["disk", "service", "host"] { ui.selectable_value(&mut r.kind, k.to_string(), k); }
                            });
                            ui.text_edit_singleline(&mut r.param);
                            ui.label("действие:");
                            ui.text_edit_singleline(&mut r.action);
                            if ui.button("🗑").clicked() { rm.push(i); }
                        });
                        ui.horizontal(|ui| {
                            ui.add(egui::DragValue::new(&mut r.cooldown_secs).range(0..=86400).suffix(" сек cooldown"));
                            ui.add(egui::DragValue::new(&mut r.max_runs).range(0..=100).prefix("макс. запусков: "));
                            ui.text_edit_singleline(&mut r.allowed_hosts);
                            ui.label("хосты (пусто = все)");
                            ui.checkbox(&mut r.require_confirm, "подтверждение");
                        });
                    }
                    for i in rm.into_iter().rev() { self.ops.rules.remove(i); }
                    // Окно подтверждения ожидающих действий
                    if !self.ops.pending_rules.is_empty() {
                        ui.label(RichText::new(format!("⏸ Ожидают подтверждения: {}", self.ops.pending_rules.len())).color(c_orange()).strong());
                    }
                    let mut approve: Vec<usize> = Vec::new();
                    for (i, r) in self.ops.pending_rules.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("[{}] {}", r.kind, r.action)).monospace().color(c_tx()));
                            if ui.button("✅ Выполнить").clicked() { approve.push(i); }
                            if ui.button("❌ Отклонить").clicked() { r.rejected = true; self.ops.rule_log.push(format!("⛔ Действие отклонено: [{}] {}", r.kind, r.action)); }
                        });
                    }
                    for (n, i) in approve.into_iter().enumerate() {
                        let r = self.ops.pending_rules.remove(i - n);
                        if let Some(rule) = self.ops.rules.iter_mut().find(|x| x.kind == r.kind && x.param == r.param) { rule.runs += 1; rule.last_run = Some(std::time::Instant::now()); }
                        let target = if r.allowed_hosts.trim().is_empty() { self.ops.hosts.trim().to_string() } else { r.allowed_hosts.trim().to_string() };
                        if let Err(e) = ops::validate_hosts_input(&target) {
                            self.ops.rule_log.push(format!("⚠ Некорректные хосты для действия: {e}"));
                            continue;
                        }
                        self.ops.rule_log.push(format!("✅ Выполнено (подтверждено): [{}] {} на {}", r.kind, r.action, target));
                        self.spawn_raw(target, "shell".into(), r.action.clone());
                    }
                    self.ops.pending_rules.retain(|r| !r.rejected);
                    egui::ScrollArea::vertical().max_height(150.0).show(ui, |ui| {
                        for l in self.ops.rule_log.iter().rev().take(50) {
                            ui.label(RichText::new(l).monospace().color(c_tx()));
                        }
                    });
                });
            });
        });
    }

    pub fn show_history(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(Frame::none().fill(c_bg()).inner_margin(Margin::same(14.0)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(RichText::new("🗂 История запусков").color(c_purple()));
                    if ui.button("🔄 Обновить").clicked() {
                        self.refresh_history();
                    }
                    if !self.history.is_empty()
                        && ui.button("🗄 Архивировать всё (retention)").clicked()
                    {
                        if let Some(store) = &self.history_store {
                            for s in &self.history {
                                let _ = store.delete(&s.id);
                            }
                            store.audit("history_archive_all");
                            self.history.clear();
                        }
                    }
                });
                ui.add_space(8.0);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if self.history.is_empty() {
                        ui.colored_label(c_tm(), "Запусков ещё не было.");
                    }
                    for s in &self.history.clone() {
                        Frame::none()
                            .fill(c_surf())
                            .rounding(Rounding::same(10.0))
                            .inner_margin(Margin::same(12.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let (ic, cc) = match &s.state {
                                        RunState::Finished { success: true } => ("✓", c_green()),
                                        RunState::Finished { success: false } => ("✗", c_red()),
                                        _ => ("●", c_orange()),
                                    };
                                    ui.label(RichText::new(ic).color(cc).strong().size(18.0));
                                    ui.vertical(|ui| {
                                        ui.label(RichText::new(&s.playbook).strong().color(c_tx()));
                                        ui.label(
                                            RichText::new(format!(
                                                "{} → {}",
                                                s.started_at
                                                    .map(|t| t.format("%Y-%m-%d %H:%M").to_string())
                                                    .unwrap_or_default(),
                                                s.finished_at
                                                    .map(|t| t.format("%H:%M:%S").to_string())
                                                    .unwrap_or_default()
                                            ))
                                            .color(c_tm()),
                                        );
                                    });
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.horizontal(|ui| {
                                            badge(ui, "ok", s.summary.ok, c_green());
                                            badge(ui, "chg", s.summary.changed, c_blue());
                                            badge(ui, "fail", s.summary.failed, c_red());
                                        });
                                        if ui.button("🗄️").clicked() {
                                            if let Some(store) = &self.history_store {
                                                let _ = store.delete(&s.id);
                                                self.history.retain(|x| x.id != s.id);
                                            }
                                        }
                                    });
                                });
                                ui.collapsing("📋 Детали запуска", |ui| {
                                    if s.events.is_empty() {
                                        ui.colored_label(c_tm(), "События не сохранены");
                                    }
                                    for ev in &s.events {
                                        let col = match ev.status {
                                            TaskStatus::Failed => c_red(),
                                            TaskStatus::Changed => c_blue(),
                                            TaskStatus::Ok => c_green(),
                                            _ => c_tm(),
                                        };
                                        ui.label(
                                            RichText::new(format!(
                                                "{:?} [{}] {}",
                                                ev.status, ev.host, ev.output
                                            ))
                                            .monospace()
                                            .small()
                                            .color(col),
                                        );
                                    }
                                });
                            });
                        ui.add_space(6.0);
                    }
                });
            });
    }

    pub fn show_diff(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().frame(Frame::none().fill(c_bg()).inner_margin(Margin::same(14.0))).show(ctx, |ui| {
            ui.heading(RichText::new("🔍 Diff и версии файлов").color(c_purple()));
            ui.label(RichText::new("Dry-run playbook и просмотр изменений. Авто-сохранение версий конфигов перед применением.").color(c_tm()));
            ui.add_space(8.0);
            ui.collapsing("▶ Запустить dry-run текущего playbook", |ui| {
                ui.label(RichText::new("Выполняет ansible-playbook --check --diff и парсит вывод в список изменений.").color(c_tm()));
                if ui.add_enabled(!self.diff_versions.diff.scan_running, egui::Button::new(if self.diff_versions.diff.scan_running { "⏳ Сканирование..." } else { "🔍 Запустить diff-сканирование" })).clicked() {
                    if validation::validate_file_path(&self.playbook_path, true).is_err()
                        || validation::validate_file_path(&self.inventory_path, true).is_err()
                    {
                        self.toast("⚠ Проверьте пути playbook и inventory".into());
                    } else {
                    self.diff_versions.diff.scan_running = true;
                    self.diff_versions.diff.changes.clear();
                    let pb = self.playbook_path.clone();
                    let inv = self.inventory_path.clone();
                    let vars = self.extra_vars.clone();
                    let ssh = self.ssh.clone();
                    let (tx, rx) = std::sync::mpsc::channel();
                    self.diff_versions.diff_rx = Some(rx);
                    std::thread::spawn(move || {
                        let bin = if cfg!(windows) {
                            "ansible-playbook.cmd"
                        } else {
                            "ansible-playbook"
                        };
                        let mut cmd = std::process::Command::new(bin);
                        cmd.arg(&pb)
                            .arg("-i")
                            .arg(&inv)
                            .arg("--check")
                            .arg("--diff");
                        if !vars.is_empty() {
                            cmd.arg("-e").arg(&vars);
                        }
                        if let Some(key) = &ssh.private_key {
                            cmd.arg("--private-key").arg(key);
                        }
                        if let Some(vault) = &ssh.vault_password_file {
                            cmd.arg("--vault-password-file").arg(vault);
                        }
                        if ssh.use_become {
                            cmd.arg("--become");
                            if !ssh.become_user.is_empty() {
                                cmd.arg("--become-user").arg(&ssh.become_user);
                            }
                        }
                        if ssh.forks > 0 {
                            cmd.arg("-f").arg(ssh.forks.to_string());
                        }
                        cmd.stdin(std::process::Stdio::null());
                        let result = match cmd.output() {
                            Ok(o) => {
                                let stdout = String::from_utf8_lossy(&o.stdout).into_owned();
                                let stderr = String::from_utf8_lossy(&o.stderr).into_owned();
                                if o.status.success() || !stdout.trim().is_empty() {
                                    Ok(stdout)
                                } else {
                                    Err(format!(
                                        "ansible-playbook завершился с кодом {}: {}",
                                        o.status.code().unwrap_or(-1),
                                        stderr.trim()
                                    ))
                                }
                            }
                            Err(e) => Err(format!("не удалось запустить ansible-playbook: {e}")),
                        };
                        let _ = tx.send(result);
                    });
                    }
                }
            });
            ui.add_space(8.0);
            ui.collapsing("📑 История версий файлов", |ui| {
                ui.label(RichText::new("Выберите хост и файл, чтобы увидеть все сохранённые версии.").color(c_tm()));
                ui.horizontal(|ui| {
                    ui.label("Хост:"); ui.text_edit_singleline(&mut self.diff_versions.diff.selected_host);
                    ui.label("Файл:"); ui.text_edit_singleline(&mut self.diff_versions.diff.selected_file);
                    if ui.button("🔄 Показать").clicked() {
                        if let Some(store) = &self.diff_versions.versions {
                            self.diff_versions.diff.versions = store.list(&self.diff_versions.diff.selected_host, &self.diff_versions.diff.selected_file);
                        }
                    }
                    if ui.button("⬇ Скачать и сохранить").clicked()
                        && !self.diff_versions.diff.selected_host.is_empty()
                        && !self.diff_versions.diff.selected_file.is_empty()
                    {
                        match diff_mod::VersionStore::fetch_remote(&self.diff_versions.diff.selected_host, &self.diff_versions.diff.selected_file, &self.inventory_path) {
                            Ok(content) => {
                                let result = {
                                    if let Some(store) = &self.diff_versions.versions {
                                        match store.save(&self.diff_versions.diff.selected_host, &self.diff_versions.diff.selected_file, &content, "manual fetch") {
                                            Ok(_) => {
                                                let versions = store.list(&self.diff_versions.diff.selected_host, &self.diff_versions.diff.selected_file);
                                                Some((true, String::new(), versions))
                                            }
                                            Err(e) => Some((false, e, Vec::new())),
                                        }
                                    } else {
                                        None
                                    }
                                };
                                if let Some((ok, err, versions)) = result {
                                    if ok {
                                        self.toast("💾 Версия сохранена".into());
                                        self.diff_versions.diff.versions = versions;
                                    } else {
                                        self.toast(format!("Ошибка: {}", err));
                                    }
                                }
                            }
                            Err(e) => self.toast(format!("Не удалось скачать: {}", e)),
                        }
                    }
                });
                ui.add_space(6.0);
                egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                    let versions = self.diff_versions.diff.versions.clone();
                    for v in &versions {
                        Frame::none().fill(c_surf()).rounding(Rounding::same(8.0)).inner_margin(Margin::same(8.0)).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(v.saved_at.format("%Y-%m-%d %H:%M:%S").to_string()).color(c_cyan()).strong());
                                ui.label(format!("[{}]", v.source));
                                if ui.button("⬆ Восстановить на хост").clicked() {
                                    let b64 = general_purpose::STANDARD.encode(v.content.as_bytes());
                                    let host = self.diff_versions.diff.selected_host.clone();
                                    let file = self.diff_versions.diff.selected_file.clone();
                                    let inventory = self.inventory_path.clone();
                                    let tx = self.ops_tx.clone();
                                    std::thread::spawn(move || {
                                        let cmd = format!(
                                            "echo '{}' | base64 -d > {}",
                                            b64,
                                            crate::ansible::ops::shell_quote(&file)
                                        );
                                        crate::ansible::adhoc::run_raw(
                                            &host, "shell", &cmd, &inventory, true, tx,
                                        );
                                    });
                                    self.toast("⬆ Восстановление запущено".into());
                                }
                            });
                            ui.collapsing("Содержимое", |ui| {
                                let mut content = v.content.clone();
                                ui.add(
                                    egui::TextEdit::multiline(&mut content)
                                        .interactive(false)
                                        .font(egui::FontId::monospace(12.0))
                                        .desired_width(f32::INFINITY)
                                        .desired_rows(12),
                                );
                            });
                        });
                        ui.add_space(3.0);
                    }
                    if self.diff_versions.diff.versions.is_empty() { ui.colored_label(c_tm(), "Нет сохранённых версий"); }
                });
            });
            ui.add_space(8.0);
            ui.label(RichText::new("📋 Результат последнего diff-сканирования:").strong());
            egui::ScrollArea::vertical().show(ui, |ui| {
                if self.diff_versions.diff.changes.is_empty() {
                    ui.colored_label(c_tm(), "Нет изменений или сканирование не запускалось");
                }
                for c in &self.diff_versions.diff.changes {
                    Frame::none().fill(c_surf()).rounding(Rounding::same(8.0)).inner_margin(Margin::same(8.0)).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&c.host).color(c_cyan()).strong());
                            ui.label(RichText::new(&c.path).color(c_tx()));
                            ui.colored_label(c_green(), format!("+{}", c.added_lines));
                            ui.colored_label(c_red(), format!("-{}", c.removed_lines));
                        });
                        ui.collapsing("Diff", |ui| {
                            if !c.before.is_empty() {
                                ui.label(RichText::new("— до:").color(c_red()));
                                let mut before = c.before.clone();
                                ui.add(
                                    egui::TextEdit::multiline(&mut before)
                                        .interactive(false)
                                        .font(egui::FontId::monospace(11.0))
                                        .desired_width(f32::INFINITY),
                                );
                            }
                            if !c.after.is_empty() {
                                ui.label(RichText::new("— после:").color(c_green()));
                                let mut after = c.after.clone();
                                ui.add(
                                    egui::TextEdit::multiline(&mut after)
                                        .interactive(false)
                                        .font(egui::FontId::monospace(11.0))
                                        .desired_width(f32::INFINITY),
                                );
                            }
                        });
                    });
                    ui.add_space(4.0);
                }
            });
        });
    }

    pub fn show_roles(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().frame(Frame::none().fill(c_bg()).inner_margin(Margin::same(14.0))).show(ctx, |ui| {
            ui.heading(RichText::new("📦 Каталог ролей").color(c_purple()));
            ui.label(RichText::new("Готовые роли с метаданными: версия, совместимость, риск, теги, откат. Генерируют playbook в 1 клик.").color(c_tm()));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label("Фильтр по тегу:");
                egui::ComboBox::from_id_salt("role_tag").selected_text(if self.roles.filter_tag.is_empty() { "все" } else { &self.roles.filter_tag }).show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.roles.filter_tag, String::new(), "все");
                    for t in roles_mod::role_tags_list() {
                        ui.selectable_value(&mut self.roles.filter_tag, t.to_string(), t);
                    }
                });
                ui.label("Хосты для deploy:");
                ui.text_edit_singleline(&mut self.roles.target_hosts);
            });
            ui.add_space(8.0);
            egui::ScrollArea::vertical().show(ui, |ui| {
                for r in roles_mod::role_catalog() {
                    if !self.roles.filter_tag.is_empty() && !r.tags.contains(&self.roles.filter_tag.as_str()) { continue; }
                    let selected = self.roles.selected == r.name;
                    Frame::none().fill(if selected { c_surfh() } else { c_surf() })
                        .rounding(Rounding::same(10.0)).inner_margin(Margin::same(12.0)).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(r.name).strong().size(16.0).color(c_tx()));
                                    ui.label(RichText::new(format!("v{}", r.version)).color(c_cyan()));
                                    let risk_col = match r.risk { "высокий" => c_red(), "средний" => c_orange(), _ => c_green() };
                                    ui.colored_label(risk_col, format!("[risk: {}]", r.risk));
                                });
                                ui.label(RichText::new(r.description).color(c_tx()));
                                ui.label(RichText::new(format!("Совместимость: {}", r.compat.join(", "))).color(c_blue()));
                                ui.label(RichText::new(format!("Теги: {} • Автор: {}", r.tags.join(", "), r.author)).color(c_tm()));
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.button("▶ Deploy").clicked() {
                                    let hosts = self.roles.target_hosts.trim().to_string();
                                    if let Err(e) = ops::validate_hosts_input(&hosts) {
                                        self.toast(format!("⚠ {e}"));
                                    } else {
                                        self.roles.target_hosts = hosts;
                                        self.editor.content = roles_mod::role_to_playbook(
                                            &r,
                                            &self.roles.target_hosts,
                                        );
                                        if r.requires_confirm {
                                            self.pending_role_deploy = Some(r.name.to_string());
                                        } else {
                                            self.deploy_role(r.name);
                                        }
                                    }
                                }
                                if ui.button("📋 В Editor").clicked() {
                                    self.editor.content = roles_mod::role_to_playbook(&r, &self.roles.target_hosts);
                                    self.tab = Tab::Editor;
                                }
                            });
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if r.requires_confirm { ui.colored_label(c_orange(), "⚠ требует подтверждения"); }
                            if r.has_rollback { ui.colored_label(c_green(), "↩ есть откат"); }
                        });
                    });
                    ui.add_space(6.0);
                }
            });
        });
    }
}
