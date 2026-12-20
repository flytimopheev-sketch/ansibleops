use crate::ansible::editor::YamlEditor;
use crate::ansible::graph::TaskGraph;
use crate::ansible::history::HistoryStore;
use crate::ansible::ops;
use crate::ansible::runner::AnsibleRunner;
use crate::ansible::terraform::{TerraformRunner, TfEvent};
use crate::models::*;
use crate::theme::*;
use crate::validation;
use egui::{
    Align, Align2, Color32, FontId, Frame, Layout, Margin, Rect, RichText, Rounding, Sense, Stroke,
    Vec2,
};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

type NavEntry = (Tab, &'static str, &'static str, &'static str);

/// Пункты боковой навигации: (вкладка, иконка, подпись, подсказка).
const NAV_GROUPS: &[(&str, &[NavEntry])] = &[
    (
        "РАБОТА",
        &[
            (Tab::Run, "▶", "Запуск", "Запуск playbook и живой журнал"),
            (Tab::Editor, "✎", "Редактор", "Редактирование YAML"),
            (
                Tab::Constructor,
                "🏗",
                "Конструктор",
                "Визуальный конструктор playbook",
            ),
            (Tab::AdHoc, "💻", "Ad-Hoc", "Разовые команды Ansible"),
        ],
    ),
    (
        "ИНФРАСТРУКТУРА",
        &[
            (
                Tab::Admin,
                "🛠",
                "Администрирование",
                "Пакеты, службы, пользователи, файлы",
            ),
            (Tab::Library, "📚", "Библиотека", "Готовые playbook-шаблоны"),
            (Tab::Roles, "📦", "Роли", "Каталог ролей и метаданные"),
            (
                Tab::Terraform,
                "🌍",
                "Terraform",
                "init / plan / apply / destroy",
            ),
            (
                Tab::Tools,
                "🧰",
                "Инструменты",
                "Диагностика, Vault, Git, API, отчёты",
            ),
        ],
    ),
    (
        "КОНТРОЛЬ",
        &[
            (Tab::History, "🗂", "История", "Журнал запусков и аудит"),
            (Tab::DiffView, "🔍", "Diff", "Dry-run и версии файлов"),
            (Tab::Graph, "🕸", "Граф задач", "Зависимости и порядок задач"),
            (
                Tab::Compliance,
                "🛡",
                "Compliance",
                "Проверки Audit / Enforce",
            ),
        ],
    ),
    (
        "АВТОМАТИЗАЦИЯ",
        &[
            (
                Tab::OpsCenter,
                "⚡",
                "Центр операций",
                "Типовые операции Safe/Confirm/Danger",
            ),
            (Tab::Workflow, "🔀", "Workflow", "Цепочки шагов с повторами"),
            (
                Tab::Profiles,
                "🧾",
                "Профили",
                "Шаблоны конфигураций станций",
            ),
            (Tab::Domain, "🖥", "Домен", "FreeIPA / Samba / realm"),
        ],
    ),
];

fn tab_title(tab: Tab) -> &'static str {
    match tab {
        Tab::Run => "Запуск",
        Tab::Editor => "Редактор",
        Tab::Constructor => "Конструктор",
        Tab::Admin => "Администрирование",
        Tab::AdHoc => "Ad-Hoc",
        Tab::Library => "Библиотека",
        Tab::Roles => "Роли",
        Tab::DiffView => "Diff",
        Tab::Graph => "Граф задач",
        Tab::Terraform => "Terraform",
        Tab::Tools => "Инструменты",
        Tab::History => "История",
        Tab::Domain => "Домен",
        Tab::Profiles => "Профили",
        Tab::Workflow => "Workflow",
        Tab::OpsCenter => "Центр операций",
        Tab::Compliance => "Compliance",
    }
}

/// Ищет пример файла рядом с текущим каталогом и рядом с бинарником
/// (удобно при запуске из `target/debug` или из распакованного архива).
fn default_asset(rels: &[&str]) -> String {
    for rel in rels {
        if Path::new(rel).exists() {
            return (*rel).to_string();
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        let mut dir = exe.parent();
        for _ in 0..4 {
            let Some(current) = dir else { break };
            for rel in rels {
                let candidate = current.join(rel);
                if candidate.exists() {
                    return candidate.to_string_lossy().into_owned();
                }
                // Установленный RPM: /usr/bin/ansibleops -> /usr/share/ansibleops/examples.
                if let Some(prefix) = current.parent() {
                    let installed = prefix.join("share/ansibleops").join(rel);
                    if installed.exists() {
                        return installed.to_string_lossy().into_owned();
                    }
                }
            }
            dir = current.parent();
        }
    }
    rels.first().copied().unwrap_or("").to_string()
}

/// Стабильный каталог данных приложения для сгенерированных playbook'ов.
pub fn generated_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("ansibleops")
        .join("generated")
}

/// Безопасное имя файла сгенерированного playbook (без путей и спецсимволов).
fn sanitize_generated_name(name: &str) -> String {
    let safe: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let safe = safe.trim_matches('_').to_string();
    if safe.is_empty() {
        "playbook".to_string()
    } else {
        safe
    }
}

/// Записывает сгенерированный playbook в указанный каталог под безопасным именем.
fn write_generated_playbook_in(dir: &Path, name: &str, content: &str) -> Result<PathBuf, String> {
    let safe = sanitize_generated_name(name);
    std::fs::create_dir_all(dir)
        .map_err(|e| format!("не удалось создать {}: {e}", dir.display()))?;
    let path = dir.join(format!("{safe}.yml"));
    std::fs::write(&path, content)
        .map_err(|e| format!("не удалось записать {}: {e}", path.display()))?;
    Ok(path)
}

/// Записывает сгенерированный playbook в `generated/` под безопасным именем.
pub fn write_generated_playbook(name: &str, content: &str) -> Result<PathBuf, String> {
    write_generated_playbook_in(&generated_dir(), name, content)
}

/// Записывает сгенерированный INI-инвентарь в `generated/` под безопасным именем.
pub fn write_generated_inventory(name: &str, content: &str) -> Result<PathBuf, String> {
    let dir = generated_dir();
    let safe = sanitize_generated_name(name);
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("не удалось создать {}: {e}", dir.display()))?;
    let path = dir.join(format!("{safe}.ini"));
    std::fs::write(&path, content)
        .map_err(|e| format!("не удалось записать {}: {e}", path.display()))?;
    Ok(path)
}

/// Ключевые слова задачи Ansible, которые не являются именем модуля.
const TASK_KEYWORDS: &[&str] = &[
    "name",
    "when",
    "register",
    "notify",
    "become",
    "become_user",
    "become_method",
    "become_flags",
    "become_exe",
    "ignore_errors",
    "ignore_unreachable",
    "tags",
    "vars",
    "loop",
    "loop_control",
    "with_items",
    "with_dict",
    "with_fileglob",
    "with_together",
    "with_subelements",
    "with_nested",
    "with_sequence",
    "with_lines",
    "with_indexed_items",
    "with_first_found",
    "with_file",
    "with_template",
    "delegate_to",
    "delegate_facts",
    "run_once",
    "changed_when",
    "failed_when",
    "until",
    "retries",
    "delay",
    "environment",
    "args",
    "no_log",
    "check_mode",
    "diff",
    "async",
    "poll",
    "throttle",
    "any_errors_fatal",
    "connection",
    "remote_user",
    "port",
    "module_defaults",
    "collections",
    "debugger",
    "timeout",
    "vars_files",
    "block",
    "rescue",
    "always",
    "action",
    "local_action",
];

fn is_task_keyword(key: &str) -> bool {
    TASK_KEYWORDS.contains(&key) || key.starts_with("with_")
}

/// Извлекает задачи playbook из сырого YAML, пропуская ключевые слова задач
/// (`become`, `tags`, `vars`, `ignore_errors` и т.п.) при поиске модуля.
pub fn parse_playbook_tasks(raw_data: &[serde_yaml::Value]) -> Vec<TaskDef> {
    let mut tasks: Vec<TaskDef> = Vec::new();
    for play in raw_data {
        let Some(seq) = play.get("tasks").and_then(|t| t.as_sequence()) else {
            continue;
        };
        for t in seq {
            let name = t
                .get("name")
                .and_then(|n| n.as_str())
                .unwrap_or("unnamed")
                .into();
            let module = t
                .as_mapping()
                .and_then(|m| {
                    m.keys().find_map(|k| {
                        let s = k.as_str()?;
                        if is_task_keyword(s) {
                            None
                        } else {
                            Some(s.to_string())
                        }
                    })
                })
                .unwrap_or_default();
            let source_index = tasks.len();
            tasks.push(TaskDef {
                name,
                module,
                depends_on: Vec::new(),
                source_index,
            });
        }
    }
    tasks
}

/// Восстанавливает YAML playbook с учётом нового порядка задач (включая
/// задачи с одинаковыми именами). При несовпадении количества задач
/// возвращает ошибку, не теряя данные.
pub fn reorder_playbook_tasks(
    raw_data: &[serde_yaml::Value],
    tasks: &[TaskDef],
) -> Result<Vec<serde_yaml::Value>, String> {
    let mut originals: Vec<serde_yaml::Value> = Vec::new();
    for play in raw_data {
        if let Some(seq) = play.get("tasks").and_then(|t| t.as_sequence()) {
            originals.extend(seq.iter().cloned());
        }
    }
    if tasks.len() != originals.len() {
        return Err(format!(
            "Количество задач изменилось ({} вместо {}), порядок не сохранён",
            tasks.len(),
            originals.len()
        ));
    }
    let mut seen = vec![false; originals.len()];
    for t in tasks {
        if t.source_index >= originals.len() || seen[t.source_index] {
            return Err("Не удалось сопоставить задачи для сохранения порядка".into());
        }
        seen[t.source_index] = true;
    }
    let mut new_raw = raw_data.to_vec();
    let mut cursor = 0usize;
    for play in &mut new_raw {
        let Some(seq) = play.get_mut("tasks").and_then(|t| t.as_sequence_mut()) else {
            continue;
        };
        let len = seq.len();
        if cursor + len > tasks.len() {
            return Err("Не удалось перераспределить задачи по play".into());
        }
        for (i, slot) in seq.iter_mut().enumerate() {
            *slot = originals[tasks[cursor + i].source_index].clone();
        }
        cursor += len;
    }
    if cursor != tasks.len() {
        return Err("Не удалось перераспределить задачи по play".into());
    }
    Ok(new_raw)
}

/// Безопасно сериализует скалярное значение для YAML-конструктора:
/// строки с `:`, `#`, кавычками и т.п. будут заквотированы.
fn yaml_scalar(value: &str) -> String {
    let parsed = serde_yaml::from_str::<serde_yaml::Value>(value).ok();
    let scalar = match parsed {
        Some(v @ serde_yaml::Value::String(_))
        | Some(v @ serde_yaml::Value::Number(_))
        | Some(v @ serde_yaml::Value::Bool(_))
        | Some(v @ serde_yaml::Value::Null) => v,
        _ => serde_yaml::Value::String(value.to_string()),
    };
    serde_yaml::to_string(&scalar)
        .unwrap_or_else(|_| format!("{value:?}"))
        .trim()
        .to_string()
}

/// Одна строка боковой навигации: иконка, подпись, акцент и подсказка.
fn nav_row(
    ui: &mut egui::Ui,
    tab: Tab,
    icon: &str,
    label: &str,
    hint: &str,
    selected: bool,
    running: bool,
) -> bool {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let bg = if selected {
            c_blue().gamma_multiply(0.18)
        } else if response.hovered() {
            c_surf()
        } else {
            Color32::TRANSPARENT
        };
        if bg != Color32::TRANSPARENT {
            ui.painter().rect_filled(rect, Rounding::same(9.0), bg);
        }
        if selected {
            ui.painter().rect_stroke(
                rect,
                Rounding::same(9.0),
                Stroke::new(1.0_f32, c_blue().gamma_multiply(0.35)),
            );
            ui.painter().rect_filled(
                Rect::from_min_size(rect.left_top() + Vec2::new(0.0, 8.0), Vec2::new(4.0, 20.0)),
                Rounding::same(2.0),
                c_blue(),
            );
        }
        ui.painter().text(
            rect.left_center() + Vec2::new(14.0, 0.0),
            Align2::LEFT_CENTER,
            icon,
            FontId::proportional(16.0),
            if selected { c_blue() } else { c_tm() },
        );
        ui.painter().text(
            rect.left_center() + Vec2::new(42.0, 0.0),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(13.5),
            if selected { c_tx() } else { c_tm() },
        );
        if running && tab == Tab::Run {
            ui.painter().circle_filled(
                egui::pos2(rect.right() - 14.0, rect.center().y),
                3.5,
                c_orange(),
            );
        }
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response.on_hover_text(hint).clicked()
}

pub struct AnsibleApp {
    pub inventory_path: String,
    pub playbook_path: String,
    pub extra_vars: String,
    pub ssh: SshConfig,
    pub hosts: Vec<Host>,
    pub session: Arc<Mutex<RunSession>>,
    pub tab: Tab,
    pub editor: YamlEditor,
    pub graph: Option<TaskGraph>,
    pub playbook_data: Option<Playbook>,
    pub tf: TerraformConfig,
    pub history: Vec<RunSession>,
    pub history_store: Option<HistoryStore>,
    pub rx: Option<mpsc::Receiver<TaskEvent>>,
    pub tf_rx: Option<mpsc::Receiver<TfEvent>>,
    pub tf_log: Vec<TfEvent>,
    pub config_path: PathBuf,
    pub constructor_play: ConstructorPlay,
    pub show_yaml_preview: bool,
    pub admin_action: AdminAction,
    pub adhoc_module: String,
    pub adhoc_args: String,
    pub background_jobs: Vec<BackgroundJob>,
    pub job_tx: mpsc::Sender<BackgroundJob>,
    pub job_rx: Option<mpsc::Receiver<BackgroundJob>>,
    pub run_cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    pub run_was_active: bool,
    pub stop_confirm: bool,
    pub tf_running: bool,
    pub tf_confirm_destroy: bool,
    pub zabbix_rx: Option<std::sync::mpsc::Receiver<Result<String, String>>>,
    pub pending_role_deploy: Option<String>,
    pub ui: UiState,
    pub web: WebConfig,
    pub zabbix: ZabbixConfig,
    pub rpm_git: RpmGitConfig,
    pub scheduler_compliance: SchedulerComplianceState,
    pub diff_versions: DiffVersionsState,
    pub vault_file: String,
    pub vault_pass: String,
    pub vault_out: String,
    pub ops: OpsState,
    pub ops_tx: std::sync::mpsc::Sender<String>,
    pub ops_rx: Option<std::sync::mpsc::Receiver<String>>,
    pub report_format: String,
    pub diag_results: Vec<DiagResult>,
    pub diag_port: String,
    pub diag_rx: Option<std::sync::mpsc::Receiver<Vec<DiagResult>>>,
    pub roles: RolesState,
    pub update_rx: Option<std::sync::mpsc::Receiver<Result<String, String>>>,
}

impl Default for AnsibleApp {
    fn default() -> Self {
        let config_path = std::env::var_os("ANSIBLEOPS_CONFIG")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                dirs::data_local_dir()
                    .unwrap_or_else(|| PathBuf::from("."))
                    .join("ansibleops")
                    .join("config.json")
            });
        let (job_tx, job_rx) = mpsc::channel(1024);
        let (ops_tx, ops_rx) = std::sync::mpsc::channel();
        Self {
            inventory_path: default_asset(&["inventory.ini", "examples/inventory.ini"]),
            playbook_path: default_asset(&["site.yml", "examples/site.yml"]),
            extra_vars: String::new(),
            ssh: SshConfig {
                forks: 10,
                become_user: "root".into(),
                ..Default::default()
            },
            hosts: Vec::new(),
            session: Arc::new(Mutex::new(RunSession::new(String::new(), String::new()))),
            tab: Tab::Run,
            editor: YamlEditor::default(),
            graph: None,
            playbook_data: None,
            tf: TerraformConfig::default(),
            history: Vec::new(),
            history_store: HistoryStore::new().ok(),
            rx: None,
            tf_rx: None,
            tf_log: Vec::new(),
            config_path,
            constructor_play: ConstructorPlay::default(),
            show_yaml_preview: false,
            admin_action: AdminAction {
                target_hosts: "all".into(),
                use_become: true,
                ..Default::default()
            },
            adhoc_module: "ping".into(),
            adhoc_args: "".into(),
            background_jobs: Vec::new(),
            job_tx,
            job_rx: Some(job_rx),
            run_cancel: None,
            run_was_active: false,
            stop_confirm: false,
            tf_running: false,
            tf_confirm_destroy: false,
            zabbix_rx: None,
            pending_role_deploy: None,
            ui: UiState::default(),
            web: WebConfig {
                enabled: false,
                bind: "127.0.0.1".into(),
                token: crate::ansible::webapi::generate_token(),
                api_port: "8080".into(),
            },
            zabbix: ZabbixConfig {
                server: "127.0.0.1".into(),
                port: "10051".into(),
                ..Default::default()
            },
            rpm_git: RpmGitConfig {
                git_msg: "update playbooks".into(),
                ..Default::default()
            },
            scheduler_compliance: SchedulerComplianceState {
                last_rule_check: Instant::now(),
                ..Default::default()
            },
            diff_versions: DiffVersionsState {
                diff: DiffState::default(),
                versions: crate::ansible::diff::VersionStore::new().ok(),
                ..Default::default()
            },
            vault_file: String::new(),
            vault_pass: String::new(),
            vault_out: String::new(),
            ops: OpsState {
                hosts: "all".into(),
                domain_op: ops::domain_catalog()
                    .first()
                    .map(|d| d.0.to_string())
                    .unwrap_or_default(),
                profile_sel: ops::profiles()
                    .first()
                    .map(|p| p.name.to_string())
                    .unwrap_or_default(),
                wf_steps: ops::wf_default(),
                comp_checks: vec![CompCheck {
                    kind: "service".into(),
                    name: "sshd".into(),
                }],
                ..Default::default()
            },
            ops_tx,
            ops_rx: Some(ops_rx),
            report_format: "html".into(),
            diag_results: Vec::new(),
            diag_port: "80".into(),
            diag_rx: None,
            roles: RolesState::default(),
            update_rx: None,
        }
    }
}

impl AnsibleApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::with_initial_theme(cc, None)
    }

    pub fn with_initial_theme(cc: &eframe::CreationContext<'_>, theme: Option<usize>) -> Self {
        let mut a = Self::default();
        a.load_config();
        if let Some(theme) = theme {
            a.ui.theme_idx = theme % THEME_COUNT;
        }
        apply_theme(&cc.egui_ctx, a.ui.theme_idx);
        a.ui.theme_dirty = false;
        if let Ok(path) = std::env::var("ANSIBLEOPS_INVENTORY") {
            a.inventory_path = validation::normalize_path(&path);
        }
        if let Ok(path) = std::env::var("ANSIBLEOPS_PLAYBOOK") {
            a.playbook_path = validation::normalize_path(&path);
        }
        a.refresh_history();
        if let Ok(hosts) = crate::ansible::inventory::parse_inventory(Path::new(&a.inventory_path))
        {
            a.hosts = hosts;
        }
        if Path::new(&a.playbook_path).is_file() {
            a.load_playbook_graph();
        }
        a.ui.ansible_version = std::process::Command::new("ansible")
            .arg("--version")
            .output()
            .ok()
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .and_then(|s| s.lines().next().map(|l| l.trim().to_string()))
            .unwrap_or_else(|| "ansible: not installed".into());
        if a.ui.check_updates_on_start {
            a.check_updates();
        }
        a
    }

    pub fn toast(&mut self, msg: String) {
        self.ui.toasts.push((msg, Instant::now()));
        // Не даём очереди уведомлений расти бесконечно.
        if self.ui.toasts.len() > 6 {
            self.ui.toasts.remove(0);
        }
    }

    /// Блокировка сессии, устойчивая к «отравленному» мьютексу.
    pub fn session(&self) -> std::sync::MutexGuard<'_, RunSession> {
        self.session.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn is_running(&self) -> bool {
        matches!(self.session().state, RunState::Running)
    }

    /// Проверяет входные данные перед запуском playbook.
    pub fn validate_run(&self) -> Result<(), String> {
        validation::validate_file_path(&self.playbook_path, true)
            .map_err(|e| format!("Playbook: {e}"))?;
        validation::validate_file_path(&self.inventory_path, true)
            .map_err(|e| format!("Inventory: {e}"))?;
        validation::validate_extra_vars(&self.extra_vars).map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Запускает фоновую проверку обновлений через curl (не блокирует UI).
    fn check_updates(&mut self) {
        if self.update_rx.is_some() {
            self.toast("⏳ Проверка обновлений уже выполняется".into());
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.update_rx = Some(rx);
        let url = format!("{APP_REPO}/releases/latest/download/VERSION");
        std::thread::spawn(move || {
            let mut cmd = std::process::Command::new("curl");
            cmd.args(["-fsSL", "--max-time", "6", &url]);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            let result = match cmd.output() {
                Ok(o) if o.status.success() => {
                    let latest = String::from_utf8_lossy(&o.stdout).trim().to_string();
                    if latest.is_empty() {
                        Err("сервис обновлений вернул пустой ответ".to_string())
                    } else {
                        Ok(latest)
                    }
                }
                Ok(o) => Err(format!(
                    "curl завершился с кодом {}",
                    o.status.code().unwrap_or(-1)
                )),
                Err(e) => Err(format!("curl недоступен: {e}")),
            };
            let _ = tx.send(result);
        });
        self.toast("🔄 Проверяю обновления…".into());
    }

    fn poll_updates(&mut self) {
        use std::sync::mpsc::TryRecvError;
        let received = match self.update_rx.as_ref().map(|rx| rx.try_recv()) {
            Some(Ok(v)) => Some(v),
            Some(Err(TryRecvError::Empty)) => None,
            Some(Err(TryRecvError::Disconnected)) => {
                Some(Err("проверка обновлений прервана".to_string()))
            }
            None => return,
        };
        let Some(result) = received else {
            return;
        };
        self.update_rx = None;
        match result {
            Ok(latest) => {
                let latest = latest.trim_start_matches('v').to_string();
                if latest == APP_VERSION {
                    self.toast(format!("✅ Установлена актуальная версия ({APP_VERSION})"));
                } else {
                    self.toast(format!(
                        "⬆ Доступна новая версия: {latest} (у вас {APP_VERSION})"
                    ));
                }
            }
            Err(e) => self.toast(format!("⚠️ Не удалось проверить обновления: {e}")),
        }
    }

    fn cycle_theme(&mut self, ctx: &egui::Context) {
        self.ui.theme_idx = (self.ui.theme_idx + 1) % THEME_COUNT;
        apply_theme(ctx, self.ui.theme_idx);
        self.toast(format!("🎨 Тема: {}", THEME_NAMES[self.ui.theme_idx]));
    }

    fn load_config(&mut self) {
        if let Some(parent) = self.config_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(content) = std::fs::read_to_string(&self.config_path) {
            if let Ok(config) = serde_json::from_str::<AppConfig>(&content) {
                let inventory = validation::normalize_path(&config.inventory_path);
                if Path::new(&inventory).is_file() {
                    self.inventory_path = inventory;
                }
                let playbook = validation::normalize_path(&config.playbook_path);
                if Path::new(&playbook).is_file() {
                    self.playbook_path = playbook;
                }
                self.extra_vars = config.extra_vars;
                self.ssh = config.ssh;
                self.tab = config.last_tab;
                self.ui.theme_idx = config.theme % THEME_COUNT;
                self.ui.auto_scroll = config.auto_scroll;
                self.ui.toast_secs = config.toast_secs.clamp(2.0, 10.0);
                self.ui.check_updates_on_start = config.check_updates_on_start;
                self.ui.theme_dirty = true;
            }
        }
    }

    fn save_config(&self) {
        let config = AppConfig {
            inventory_path: self.inventory_path.clone(),
            playbook_path: self.playbook_path.clone(),
            extra_vars: self.extra_vars.clone(),
            ssh: self.ssh.clone(),
            last_tab: self.tab,
            theme: self.ui.theme_idx,
            auto_scroll: self.ui.auto_scroll,
            toast_secs: self.ui.toast_secs,
            check_updates_on_start: self.ui.check_updates_on_start,
        };
        if let Ok(json) = serde_json::to_string_pretty(&config) {
            if let Some(parent) = self.config_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let tmp = self.config_path.with_extension("json.tmp");
            if std::fs::write(&tmp, &json).is_ok()
                && std::fs::rename(&tmp, &self.config_path).is_err()
            {
                let _ = std::fs::write(&self.config_path, json);
            }
        }
    }

    pub fn refresh_history(&mut self) {
        if let Some(s) = &self.history_store {
            if let Ok(h) = s.list() {
                self.history = h;
            }
        }
    }

    pub fn start_run(&mut self) -> bool {
        if self.is_running() {
            self.toast("⚠️ Playbook уже выполняется — дождитесь завершения".into());
            return false;
        }
        if let Err(e) = self.validate_run() {
            self.ui.error_message = Some(e);
            self.toast("⚠️ Проверьте пути и extra vars".into());
            return false;
        }
        self.ui.error_message = None;
        self.stop_confirm = false;
        {
            let mut s = self.session();
            *s = RunSession::new(self.playbook_path.clone(), self.inventory_path.clone());
            s.state = RunState::Running;
            s.started_at = Some(chrono::Local::now());
        }
        let (tx, rx) = mpsc::channel(256);
        self.rx = Some(rx);
        self.run_was_active = true;
        let pb = self.playbook_path.clone();
        let inv = self.inventory_path.clone();
        let vars = if self.extra_vars.is_empty() {
            None
        } else {
            Some(self.extra_vars.clone())
        };
        let ssh = self.ssh.clone();
        let session = self.session.clone();
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        self.run_cancel = Some(cancel.clone());
        // Собираем секретные значения из extra vars для маскирования в логах
        let secrets = Self::extract_secrets(&vars.clone().unwrap_or_default());
        tokio::spawn(async move {
            let ok = AnsibleRunner::run_cancellable(
                &pb,
                &inv,
                vars.as_deref(),
                &ssh,
                tx,
                cancel,
                secrets,
            )
            .await
            .unwrap_or(false);
            let mut s = session.lock().unwrap_or_else(|e| e.into_inner());
            s.state = RunState::Finished { success: ok };
            s.finished_at = Some(chrono::Local::now());
            s.recompute();
        });
        true
    }

    /// Остановка текущего запуска: прерывание процесса ansible-playbook.
    /// Событие «Остановка» в журнал добавляет сам runner, чтобы не дублировать его.
    pub fn stop_run(&mut self) {
        if !self.is_running() {
            return;
        }
        if let Some(c) = &self.run_cancel {
            c.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        self.toast("⏹ Остановка... Процесс ansible-playbook будет завершён".into());
    }

    /// Забирает накопленные события из канала запуска в сессию.
    fn drain_run_events(&mut self) {
        let mut events = Vec::new();
        if let Some(rx) = &mut self.rx {
            while let Ok(ev) = rx.try_recv() {
                events.push(ev);
            }
        }
        if !events.is_empty() {
            let mut session = self.session();
            session.events.extend(events);
            session.recompute();
            // Не держим в памяти неограниченный журнал.
            if session.events.len() > 50_000 {
                let drop = session.events.len() - 50_000;
                session.events.drain(0..drop);
            }
        }
    }

    /// Завершает запуск в UI: сохраняет историю, обновляет список и показывает
    /// уведомление о результате.
    fn finish_run_if_done(&mut self) {
        if !self.run_was_active || self.is_running() {
            return;
        }
        self.drain_run_events();
        let snapshot = {
            let mut s = self.session();
            s.recompute();
            s.clone()
        };
        let success = matches!(snapshot.state, RunState::Finished { success: true });
        if let Some(st) = &self.history_store {
            let _ = st.save(&snapshot);
            st.audit(&format!(
                "run_finish id={} playbook={} inventory={} success={} ok/changed/failed={}/{}/{}",
                snapshot.id,
                snapshot.playbook,
                snapshot.inventory,
                success,
                snapshot.summary.ok,
                snapshot.summary.changed,
                snapshot.summary.failed
            ));
        }
        self.run_was_active = false;
        self.run_cancel = None;
        self.rx = None;
        self.refresh_history();
        self.toast(if success {
            "✅ Playbook выполнен успешно".into()
        } else {
            "❌ Playbook завершился с ошибками".into()
        });
    }

    /// Генерирует playbook роли в `generated/` и запускает его.
    pub fn deploy_role(&mut self, role_name: &str) {
        let Some(role) = crate::ansible::roles::role_catalog()
            .into_iter()
            .find(|r| r.name == role_name)
        else {
            self.toast("⚠ Роль не найдена".into());
            return;
        };
        let hosts = self.roles.target_hosts.trim().to_string();
        if let Err(e) = ops::validate_hosts_input(&hosts) {
            self.toast(format!("⚠ {e}"));
            return;
        }
        let yaml = crate::ansible::roles::role_to_playbook(&role, &hosts);
        self.editor.content = yaml.clone();
        match write_generated_playbook(&format!("role_{}", role.name), &yaml) {
            Ok(path) => {
                let old = self.playbook_path.clone();
                self.playbook_path = path.to_string_lossy().into_owned();
                if self.start_run() {
                    self.toast(format!("🚀 Роль {} запущена", role.name));
                }
                self.playbook_path = old;
            }
            Err(e) => {
                self.ui.error_message = Some(e.clone());
                self.toast(format!("⚠ {e}"));
            }
        }
    }

    /// Извлечение значений секретных переменных из extra vars (k=v, "k": "v", k: v).
    fn extract_secrets(extra_vars: &str) -> Vec<String> {
        let mut out = Vec::new();
        for line in extra_vars.lines() {
            let (k, v) = if let Some((k, v)) = line.split_once('=') {
                (k, v)
            } else if let Some((k, v)) = line.split_once(':') {
                (k, v)
            } else {
                continue;
            };
            let k = k.trim().trim_matches('"').trim_matches('\'').to_lowercase();
            let v = v
                .trim()
                .trim_matches(',')
                .trim_matches('"')
                .trim_matches('\'');
            if (k.contains("pass")
                || k.contains("secret")
                || k.contains("token")
                || k.contains("apikey")
                || k.contains("api_key")
                || k.contains("private"))
                && !v.is_empty()
            {
                out.push(v.to_string());
            }
        }
        out
    }

    pub fn start_tf(&mut self, action: &str) {
        if self.tf_running {
            self.toast("🌍 Terraform уже выполняется — дождитесь завершения".into());
            return;
        }
        if !self.tf.workdir.is_dir() {
            self.tf_log.push(TfEvent {
                line: format!(
                    "Рабочий каталог Terraform не найден: {}",
                    self.tf.workdir.display()
                ),
                is_error: true,
            });
            self.toast("⚠ Укажите существующий каталог Terraform".into());
            return;
        }
        if matches!(action, "apply" | "destroy") && !self.tf.auto_approve {
            self.toast("⚠ Включите Auto-approve для apply/destroy".into());
            return;
        }
        self.tf_confirm_destroy = false;
        self.tf_running = true;
        let (tx, rx) = mpsc::channel(256);
        self.tf_rx = Some(rx);
        self.tf_log.clear();
        let cfg = self.tf.clone();
        let action = action.to_string();
        tokio::spawn(async move {
            if let Err(e) = TerraformRunner::run_cmd(&cfg, &action, tx.clone()).await {
                let _ = tx
                    .send(TfEvent {
                        line: format!("terraform {action}: {e}"),
                        is_error: true,
                    })
                    .await;
            }
        });
    }

    pub fn load_playbook_graph(&mut self) {
        self.ui.error_message = None;
        let path = std::path::Path::new(&self.playbook_path);
        if let Err(e) = self.editor.load(path) {
            self.ui.error_message = Some(format!("Не удалось открыть файл: {}", e));
            return;
        }
        if let Ok(content) = std::fs::read_to_string(path) {
            let raw_data = match serde_yaml::from_str::<Vec<serde_yaml::Value>>(&content) {
                Ok(data) => data,
                Err(e) => {
                    self.ui.error_message = Some(format!("Ошибка разбора YAML: {e}"));
                    self.graph = None;
                    self.playbook_data = None;
                    return;
                }
            };
            let pb = Playbook {
                name: path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into(),
                path: path.to_path_buf(),
                raw_data: raw_data.clone(),
                tasks: parse_playbook_tasks(&raw_data),
            };
            self.playbook_data = Some(pb.clone());
            self.graph = Some(TaskGraph::from_playbook(&pb));
        }
    }

    pub fn save_playbook_order(&mut self) {
        let Some(pb) = &self.playbook_data else {
            return;
        };
        let new_raw_data = match reorder_playbook_tasks(&pb.raw_data, &pb.tasks) {
            Ok(data) => data,
            Err(e) => {
                self.ui.error_message = Some(e.clone());
                self.toast(format!("⚠ {e}"));
                return;
            }
        };
        if let Ok(yaml) = serde_yaml::to_string(&new_raw_data) {
            if let Some(path) = &self.editor.path {
                let path_clone = path.clone();
                if let Err(e) = std::fs::write(&path_clone, yaml) {
                    self.ui.error_message = Some(format!("Ошибка сохранения: {}", e));
                } else {
                    self.ui.error_message = None;
                    if let Some(g) = &mut self.graph {
                        g.order_changed = false;
                    }
                    let _ = self.editor.load(&path_clone);
                }
            }
        }
    }

    pub fn constructor_to_yaml(&self) -> String {
        let mut yaml = String::new();
        yaml.push_str("---\n");
        yaml.push_str(&format!(
            "- name: {}\n",
            yaml_scalar(&self.constructor_play.name)
        ));
        yaml.push_str(&format!(
            "  hosts: {}\n",
            yaml_scalar(&self.constructor_play.hosts)
        ));
        if self.constructor_play.use_become {
            yaml.push_str("  become: yes\n");
        }
        if !self.constructor_play.gather_facts {
            yaml.push_str("  gather_facts: no\n");
        }
        yaml.push_str("  tasks:\n");
        for task in &self.constructor_play.tasks {
            yaml.push_str(&format!("    - name: {}\n", yaml_scalar(&task.name)));
            yaml.push_str(&format!("      {}:\n", task.module));
            for (key, value) in &task.params {
                if !value.is_empty() {
                    yaml.push_str(&format!("        {}: {}\n", key, yaml_scalar(value)));
                }
            }
            if task.use_become {
                yaml.push_str("      become: yes\n");
            }
            if task.ignore_errors {
                yaml.push_str("      ignore_errors: yes\n");
            }
            if !task.when_condition.is_empty() {
                yaml.push_str(&format!("      when: {}\n", task.when_condition));
            }
            if !task.register_var.is_empty() {
                yaml.push_str(&format!(
                    "      register: {}\n",
                    yaml_scalar(&task.register_var)
                ));
            }
            if !task.notify_handler.is_empty() {
                yaml.push_str(&format!(
                    "      notify: {}\n",
                    yaml_scalar(&task.notify_handler)
                ));
            }
        }
        yaml
    }

    pub fn save_constructor_to_file(&mut self) {
        let yaml = self.constructor_to_yaml();
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("YAML Files", &["yml", "yaml"])
            .save_file()
        {
            if let Err(e) = std::fs::write(&path, yaml) {
                self.ui.error_message = Some(format!("Ошибка сохранения: {}", e));
            } else {
                self.ui.error_message = None;
                let _ = self.editor.load(&path);
                self.playbook_path = path.to_string_lossy().into_owned();
            }
        }
    }

    fn commands(&self) -> Vec<(String, String)> {
        vec![
            ("tab:Run".into(), "▶ Перейти: Запуск".into()),
            ("tab:Editor".into(), "✎ Перейти: Редактор".into()),
            ("tab:Constructor".into(), "🏗 Перейти: Конструктор".into()),
            ("tab:Admin".into(), "🛠 Перейти: Администрирование".into()),
            ("tab:AdHoc".into(), "💻 Перейти: Ad-Hoc".into()),
            ("tab:Library".into(), "📚 Перейти: Библиотека".into()),
            ("tab:Roles".into(), "📦 Перейти: Роли".into()),
            ("tab:Diff".into(), "🔍 Перейти: Diff".into()),
            ("tab:Graph".into(), "🕸 Перейти: Граф задач".into()),
            ("tab:Terraform".into(), "🌍 Перейти: Terraform".into()),
            ("tab:Tools".into(), "🧰 Перейти: Инструменты".into()),
            ("tab:History".into(), "🗂 Перейти: История".into()),
            ("tab:Domain".into(), "🖥 Перейти: Домен".into()),
            ("tab:Profiles".into(), "🧾 Перейти: Профили".into()),
            ("tab:Workflow".into(), "🔀 Перейти: Workflow".into()),
            ("tab:Ops".into(), "⚡ Перейти: Центр операций".into()),
            ("tab:Compliance".into(), "🛡 Перейти: Compliance".into()),
            ("act:run".into(), "🚀 Запустить playbook (F5)".into()),
            ("act:theme".into(), "🎨 Сменить тему".into()),
            ("act:settings".into(), "⚙ Настройки".into()),
            ("act:update".into(), "🔄 Проверить обновления".into()),
            ("act:clear".into(), "🧹 Очистить журнал запуска".into()),
            ("act:save".into(), "💾 Сохранить редактор".into()),
            ("act:about".into(), "ℹ О программе".into()),
        ]
    }

    fn run_command(&mut self, id: &str) {
        match id {
            "tab:Run" => self.tab = Tab::Run,
            "tab:Editor" => self.tab = Tab::Editor,
            "tab:Constructor" => self.tab = Tab::Constructor,
            "tab:Admin" => self.tab = Tab::Admin,
            "tab:AdHoc" => self.tab = Tab::AdHoc,
            "tab:Library" => self.tab = Tab::Library,
            "tab:Roles" => self.tab = Tab::Roles,
            "tab:Diff" => self.tab = Tab::DiffView,
            "tab:Graph" => self.tab = Tab::Graph,
            "tab:Terraform" => self.tab = Tab::Terraform,
            "tab:Tools" => self.tab = Tab::Tools,
            "tab:History" => self.tab = Tab::History,
            "tab:Domain" => self.tab = Tab::Domain,
            "tab:Profiles" => self.tab = Tab::Profiles,
            "tab:Workflow" => self.tab = Tab::Workflow,
            "tab:Ops" => self.tab = Tab::OpsCenter,
            "tab:Compliance" => self.tab = Tab::Compliance,
            "act:run" => {
                if self.start_run() {
                    self.toast("🚀 Запуск".into());
                }
            }
            "act:theme" => {
                self.ui.theme_idx = (self.ui.theme_idx + 1) % THEME_COUNT;
                self.ui.theme_dirty = true;
            }
            "act:settings" => self.ui.show_settings = true,
            "act:update" => self.check_updates(),
            "act:clear" => {
                let mut s = self.session();
                s.events.clear();
                s.recompute();
            }
            "act:save" => match self.editor.save() {
                Ok(()) => self.toast("💾 Сохранено".into()),
                Err(e) => self.toast(format!("⚠️ {e}")),
            },
            "act:about" => self.ui.show_about = true,
            _ => {}
        }
    }
    fn show_settings_window(&mut self, ctx: &egui::Context) {
        let mut open = self.ui.show_settings;
        let mut save = false;
        egui::Window::new("⚙ Настройки")
            .open(&mut open)
            .default_width(620.0)
            .resizable(true)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("Настройте внешний вид и поведение AnsibleOps")
                        .color(c_tm())
                        .size(12.5),
                );
                ui.add_space(12.0);

                ui.label(
                    RichText::new("ОФОРМЛЕНИЕ")
                        .strong()
                        .size(12.0)
                        .color(c_tm()),
                );
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    for (idx, name) in THEME_NAMES.iter().enumerate() {
                        let p = crate::theme::palette_for(idx);
                        let selected = self.ui.theme_idx == idx;
                        let button = egui::Button::new(
                            RichText::new(*name).color(p.text).strong().size(13.0),
                        )
                        .fill(p.bg)
                        .stroke(Stroke::new(
                            if selected { 2.0_f32 } else { 1.0_f32 },
                            if selected { p.blue } else { p.surface_hi },
                        ))
                        .rounding(Rounding::same(10.0))
                        .min_size(Vec2::new(132.0, 48.0));
                        if ui.add(button).clicked() {
                            self.ui.theme_idx = idx;
                            self.ui.theme_dirty = true;
                            save = true;
                        }
                    }
                });
                ui.add_space(8.0);
                Frame::none()
                    .fill(c_surf())
                    .stroke(Stroke::new(1.0_f32, c_surfh()))
                    .rounding(Rounding::same(10.0))
                    .inner_margin(Margin::same(10.0))
                    .show(ui, |ui| {
                        let p = crate::theme::palette_for(self.ui.theme_idx);
                        ui.horizontal(|ui| {
                            for color in [p.blue, p.purple, p.green, p.orange, p.cyan] {
                                let (rect, _) =
                                    ui.allocate_exact_size(Vec2::new(22.0, 22.0), Sense::hover());
                                ui.painter().circle_filled(rect.center(), 8.0, color);
                            }
                            ui.label(
                                RichText::new("Палитра темы применяется сразу")
                                    .color(c_tm())
                                    .size(12.0),
                            );
                        });
                    });

                ui.add_space(14.0);
                ui.separator();
                ui.add_space(10.0);
                ui.label(RichText::new("ПОВЕДЕНИЕ").strong().size(12.0).color(c_tm()));
                ui.checkbox(
                    &mut self.ui.auto_scroll,
                    "Автоматически прокручивать журнал выполнения",
                );
                ui.checkbox(
                    &mut self.ui.check_updates_on_start,
                    "Проверять обновления при запуске",
                );
                ui.add_space(4.0);
                ui.add(
                    egui::Slider::new(&mut self.ui.toast_secs, 2.0..=10.0)
                        .text("Показывать уведомления")
                        .suffix(" с"),
                );

                ui.add_space(14.0);
                ui.separator();
                ui.add_space(10.0);
                ui.label(
                    RichText::new("ПУТИ ПО УМОЛЧАНИЮ")
                        .strong()
                        .size(12.0)
                        .color(c_tm()),
                );
                ui.label(RichText::new("Инвентарь").color(c_tm()).size(12.0));
                ui.add(
                    egui::TextEdit::singleline(&mut self.inventory_path)
                        .desired_width(f32::INFINITY)
                        .hint_text("inventory.ini"),
                );
                ui.label(RichText::new("Playbook").color(c_tm()).size(12.0));
                ui.add(
                    egui::TextEdit::singleline(&mut self.playbook_path)
                        .desired_width(f32::INFINITY)
                        .hint_text("site.yml"),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("💾 Сохранить").clicked() {
                        save = true;
                    }
                    if ui.button("Сбросить оформление").clicked() {
                        self.ui.theme_idx = 0;
                        self.ui.auto_scroll = true;
                        self.ui.toast_secs = 4.0;
                        self.ui.check_updates_on_start = false;
                        self.ui.theme_dirty = true;
                        save = true;
                    }
                    if ui.button("🔄 Проверить обновления").clicked() {
                        self.check_updates();
                    }
                });
                ui.add_space(10.0);
                ui.label(
                    RichText::new(format!("Конфигурация: {}", self.config_path.display()))
                        .color(c_tm())
                        .size(12.0)
                        .monospace(),
                );
            });
        if save {
            self.save_config();
            self.toast("💾 Настройки сохранены".into());
        }
        if self.ui.show_settings && !open {
            self.save_config();
        }
        self.ui.show_settings = open;
    }

    fn show_about_window(&mut self, ctx: &egui::Context) {
        let mut open = self.ui.show_about;
        let mut close_clicked = false;
        let mut copied = false;
        egui::Window::new("О программе")
            .open(&mut open)
            .default_width(480.0)
            .resizable(false)
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(64.0, 64.0), Sense::hover());
                    ui.painter().rect_filled(
                        rect,
                        Rounding::same(18.0),
                        c_blue().gamma_multiply(0.16),
                    );
                    ui.painter().rect_stroke(
                        rect,
                        Rounding::same(18.0),
                        Stroke::new(1.5_f32, c_blue()),
                    );
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        "⚡",
                        FontId::proportional(30.0),
                        c_blue(),
                    );
                    ui.add_space(8.0);
                    ui.label(RichText::new(APP_NAME).size(26.0).strong().color(c_tx()));
                    ui.label(
                        RichText::new(format!("Версия {}", APP_VERSION))
                            .color(c_tm())
                            .size(12.0),
                    );
                    ui.label(
                        RichText::new("Десктопный центр управления Ansible и Terraform")
                            .color(c_tm())
                            .size(12.0),
                    );
                });
                ui.add_space(12.0);
                ui.separator();
                ui.add_space(12.0);
                Frame::none()
                    .fill(c_surf())
                    .stroke(Stroke::new(1.0_f32, c_surfh()))
                    .rounding(Rounding::same(12.0))
                    .inner_margin(Margin::same(14.0))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("РАЗРАБОТЧИК")
                                .strong()
                                .size(12.0)
                                .color(c_tm()),
                        );
                        ui.label(RichText::new(AUTHOR_NAME).size(16.0).strong().color(c_tx()));
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Связь:").color(c_tm()).size(12.0));
                            ui.hyperlink_to(
                                RichText::new(AUTHOR_EMAIL).color(c_blue()).size(12.0),
                                format!("mailto:{AUTHOR_EMAIL}"),
                            );
                        });
                        ui.add_space(4.0);
                        if ui.button("Скопировать e-mail").clicked() {
                            ui.output_mut(|o| o.copied_text = AUTHOR_EMAIL.to_string());
                            copied = true;
                        }
                    });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Лицензия MIT").color(c_tm()).size(12.0));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Закрыть").clicked() {
                            close_clicked = true;
                        }
                    });
                });
            });
        if close_clicked {
            open = false;
        }
        if copied {
            self.toast("📋 E-mail скопирован".into());
        }
        self.ui.show_about = open;
    }

    fn handle_rule_hits(&mut self, hits: Vec<RuleHit>) {
        for hit in hits {
            let kind = hit.rule.kind.clone();
            self.ops
                .rule_log
                .push(format!("⚠️ [{}] {}", kind, hit.message));
            let now = Instant::now();
            if let Some(rule) = self
                .ops
                .rules
                .iter_mut()
                .find(|r| r.kind == hit.rule.kind && r.param == hit.rule.param)
            {
                rule.last_run = Some(now);
            }
            let action = hit.rule.action.trim().to_string();
            if action.is_empty() {
                continue;
            }
            let target = if hit.rule.allowed_hosts.trim().is_empty() {
                self.ops.hosts.trim().to_string()
            } else {
                hit.rule.allowed_hosts.trim().to_string()
            };
            let lower = action.to_lowercase();
            let dangerous = lower.starts_with("rm ")
                || lower.contains("reboot")
                || lower.contains("shutdown")
                || lower.contains("mkfs")
                || lower.starts_with("dd ")
                || lower.contains(" dd ");
            let already_pending = self.ops.pending_rules.iter().any(|p| {
                if p.kind != hit.rule.kind || p.param != hit.rule.param || p.action.trim() != action
                {
                    return false;
                }
                let p_target = if p.allowed_hosts.trim().is_empty() {
                    self.ops.hosts.trim()
                } else {
                    p.allowed_hosts.trim()
                };
                p_target == target
            });
            if already_pending {
                continue;
            }
            let mut pending = hit.rule.clone();
            pending.action = action.clone();
            pending.allowed_hosts = target.clone();
            let desc = if dangerous {
                format!("ОПАСНО: [{}] {}", hit.rule.kind, action)
            } else {
                format!("[{}] {}", hit.rule.kind, action)
            };
            self.ops
                .rule_log
                .push(format!("⏸ {desc} требует подтверждения (хосты: {target})"));
            self.ops.pending_rules.push(pending);
        }
        if self.ops.rule_log.len() > 500 {
            let drop = self.ops.rule_log.len() - 500;
            self.ops.rule_log.drain(0..drop);
        }
    }

    fn schedule_rule_check(&mut self) {
        if self.scheduler_compliance.last_rule_check.elapsed() <= Duration::from_secs(60)
            || self.scheduler_compliance.rules_checking
            || self.scheduler_compliance.rule_check_rx.is_some()
        {
            return;
        }
        self.scheduler_compliance.last_rule_check = Instant::now();
        let hosts = self.ops.hosts.clone();
        let inventory = self.inventory_path.clone();
        let mut due: Vec<(EventRule, String)> = Vec::new();
        for r in &self.ops.rules {
            if !r.enabled || r.runs >= r.max_runs {
                continue;
            }
            if r.cooldown_secs > 0 {
                if let Some(t) = r.last_run {
                    if t.elapsed() < Duration::from_secs(r.cooldown_secs) {
                        continue;
                    }
                }
            }
            let target = if r.allowed_hosts.trim().is_empty() {
                hosts.trim().to_string()
            } else {
                r.allowed_hosts.trim().to_string()
            };
            if ops::validate_hosts_input(&target).is_err() {
                continue;
            }
            due.push((r.clone(), target));
        }
        if due.is_empty() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.scheduler_compliance.rule_check_rx = Some(rx);
        self.scheduler_compliance.rules_checking = true;
        std::thread::spawn(move || {
            let mut out = Vec::new();
            for (rule, target) in due {
                if let Some(message) = ops::check_rule(&rule.kind, &rule.param, &target, &inventory)
                {
                    out.push(RuleHit {
                        rule,
                        target,
                        message,
                    });
                }
            }
            let _ = tx.send(out);
        });
    }

    fn show_global_modals(&mut self, ctx: &egui::Context) {
        if self.stop_confirm {
            let mut do_stop = false;
            let mut cancel = false;
            egui::Window::new("⏹ Остановить выполнение?")
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                .default_size(Vec2::new(360.0, 130.0))
                .show(ctx, |ui| {
                    ui.label(
                        "Процесс ansible-playbook будет завершён. Текущий запуск помечается как прерванный.",
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Да, остановить").clicked() {
                            do_stop = true;
                        }
                        if ui.button("Отмена").clicked() {
                            cancel = true;
                        }
                    });
                });
            if do_stop {
                self.stop_run();
                self.stop_confirm = false;
            } else if cancel {
                self.stop_confirm = false;
            }
        }

        if let Some(role_name) = self.pending_role_deploy.clone() {
            let mut confirm = false;
            let mut cancel = false;
            egui::Window::new("⚠️ Подтверждение deploy роли")
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new(format!(
                            "Роль «{role_name}» требует подтверждения перед применением."
                        ))
                        .strong(),
                    );
                    ui.label(format!("Целевые хосты: {}", self.roles.target_hosts));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("✅ Подтвердить и запустить").clicked() {
                            confirm = true;
                        }
                        if ui.button("❌ Отмена").clicked() {
                            cancel = true;
                        }
                    });
                });
            if cancel {
                self.pending_role_deploy = None;
            } else if confirm {
                self.pending_role_deploy = None;
                self.deploy_role(&role_name);
            }
        }

        if self.tf_confirm_destroy {
            let mut confirm = false;
            let mut cancel = false;
            egui::Window::new("💣 Подтверждение destroy")
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new(
                            "Будут уничтожены все ресурсы Terraform в выбранном рабочем каталоге.",
                        )
                        .color(c_red())
                        .strong(),
                    );
                    ui.label(format!("Каталог: {}", self.tf.workdir.display()));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("💣 Да, выполнить destroy").clicked() {
                            confirm = true;
                        }
                        if ui.button("❌ Отмена").clicked() {
                            cancel = true;
                        }
                    });
                });
            if cancel {
                self.tf_confirm_destroy = false;
            } else if confirm {
                self.tf_confirm_destroy = false;
                self.start_tf("destroy");
            }
        }
    }
}

impl eframe::App for AnsibleApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Горячие клавиши: F5 — запуск плейбука, Esc — подтверждение остановки
        if ctx.input(|i| i.key_pressed(egui::Key::F5)) {
            self.start_run();
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.stop_confirm {
                self.stop_confirm = false;
            } else if self.is_running() {
                let modal_open = self.ui.show_settings
                    || self.ui.show_about
                    || self.ui.show_palette
                    || self.ops.pending.is_some()
                    || self.ops.wf_confirm
                    || self.pending_role_deploy.is_some()
                    || self.tf_confirm_destroy;
                if !modal_open {
                    self.stop_confirm = true;
                }
            }
        }

        self.poll_updates();
        self.drain_run_events();
        self.finish_run_if_done();

        if let Some(rx) = &mut self.ops_rx {
            let mut got = false;
            loop {
                match rx.try_recv() {
                    Ok(line) => {
                        self.ops.ops_log.push(line);
                        got = true;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
                }
            }
            if got && self.ops.ops_log.len() > 2000 {
                let drop = self.ops.ops_log.len() - 2000;
                self.ops.ops_log.drain(0..drop);
            }
        }

        let mut tf_done = false;
        if let Some(rx) = &mut self.tf_rx {
            loop {
                match rx.try_recv() {
                    Ok(ev) => self.tf_log.push(ev),
                    Err(tokio::sync::mpsc::error::TryRecvError::Empty) => break,
                    Err(tokio::sync::mpsc::error::TryRecvError::Disconnected) => {
                        tf_done = true;
                        break;
                    }
                }
            }
            if self.tf_log.len() > 5000 {
                let drop = self.tf_log.len() - 5000;
                self.tf_log.drain(0..drop);
            }
        }
        if tf_done {
            self.tf_rx = None;
            self.tf_running = false;
            let failed = self.tf_log.iter().any(|e| e.is_error);
            self.toast(if failed {
                "❌ Terraform завершился с ошибкой".into()
            } else {
                "✅ Terraform завершён".into()
            });
        }

        if let Some(rx) = &mut self.job_rx {
            while let Ok(job) = rx.try_recv() {
                if let Some(existing) = self.background_jobs.iter_mut().find(|j| j.id == job.id) {
                    *existing = job;
                } else {
                    self.background_jobs.push(job);
                }
            }
            if self.background_jobs.len() > 50 {
                let drop = self.background_jobs.len() - 50;
                self.background_jobs.drain(0..drop);
            }
        }

        let mut comp_done = false;
        if let Some(rx) = &mut self.scheduler_compliance.comp_rx {
            loop {
                match rx.try_recv() {
                    Ok(r) => self.ops.comp_results.push(r),
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        comp_done = true;
                        break;
                    }
                }
            }
        }
        if comp_done {
            self.scheduler_compliance.comp_rx = None;
            self.scheduler_compliance.comp_running = false;
            self.toast("🛡 Compliance-проверка завершена".into());
        }

        let mut rule_rx_done = false;
        if let Some(rx) = &mut self.scheduler_compliance.rule_rx {
            loop {
                match rx.try_recv() {
                    Ok(line) => self.ops.rule_log.push(line),
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        rule_rx_done = true;
                        break;
                    }
                }
            }
            if self.ops.rule_log.len() > 500 {
                let drop = self.ops.rule_log.len() - 500;
                self.ops.rule_log.drain(0..drop);
            }
        }
        if rule_rx_done {
            self.scheduler_compliance.rule_rx = None;
        }

        let mut rule_hits: Vec<RuleHit> = Vec::new();
        let mut rule_check_closed = false;
        if let Some(rx) = &mut self.scheduler_compliance.rule_check_rx {
            loop {
                match rx.try_recv() {
                    Ok(mut v) => rule_hits.append(&mut v),
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        rule_check_closed = true;
                        break;
                    }
                }
            }
        }
        if rule_check_closed {
            self.scheduler_compliance.rule_check_rx = None;
            self.scheduler_compliance.rules_checking = false;
        }
        if !rule_hits.is_empty() {
            self.handle_rule_hits(rule_hits);
        }

        let mut diff_result: Option<Result<String, String>> = None;
        let mut diff_closed = false;
        if let Some(rx) = &mut self.diff_versions.diff_rx {
            loop {
                match rx.try_recv() {
                    Ok(r) => diff_result = Some(r),
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        diff_closed = true;
                        break;
                    }
                }
            }
        }
        if let Some(res) = diff_result {
            self.diff_versions.diff.scan_running = false;
            self.diff_versions.diff_rx = None;
            match res {
                Ok(stdout) => {
                    self.diff_versions.diff.changes =
                        crate::ansible::diff::parse_check_output(&stdout);
                    self.ui.error_message = None;
                    self.toast(format!(
                        "🔍 Найдено изменений: {}",
                        self.diff_versions.diff.changes.len()
                    ));
                }
                Err(e) => {
                    self.diff_versions.diff.changes.clear();
                    self.ui.error_message = Some(e.clone());
                    self.toast(format!("⚠ {e}"));
                }
            }
        } else if diff_closed {
            self.diff_versions.diff.scan_running = false;
            self.diff_versions.diff_rx = None;
            self.toast("⚠ Diff-сканирование прервано".into());
        }

        let mut zabbix_result: Option<Result<String, String>> = None;
        if let Some(rx) = &self.zabbix_rx {
            match rx.try_recv() {
                Ok(r) => zabbix_result = Some(r),
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    zabbix_result = Some(Err("отправка прервана".into()));
                }
            }
        }
        if let Some(res) = zabbix_result {
            self.zabbix_rx = None;
            match res {
                Ok(out) => {
                    self.zabbix.output = out;
                    self.toast("🤖 Метрика отправлена".into());
                }
                Err(e) => {
                    self.zabbix.output = format!("error: {e}");
                    self.toast(format!("🤖 Ошибка Zabbix: {e}"));
                }
            }
        }
        self.schedule_rule_check();

        let mut diag_done = false;
        let mut diag_closed = false;
        if let Some(rx) = &mut self.diag_rx {
            loop {
                match rx.try_recv() {
                    Ok(v) => {
                        self.diag_results = v;
                        diag_done = true;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        diag_closed = true;
                        break;
                    }
                }
            }
        }
        if diag_closed {
            self.diag_rx = None;
        }
        if diag_done {
            self.toast("🩺 Диагностика завершена".into());
        }
        ctx.request_repaint_after(Duration::from_millis(100));

        if self.ui.theme_dirty {
            apply_theme(ctx, self.ui.theme_idx);
            self.ui.theme_dirty = false;
        }

        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::R))
            && self.tab == Tab::Run
            && self.start_run()
        {
            self.toast("🚀 Запуск (Ctrl+R)".into());
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::S))
            && self.tab == Tab::Editor
        {
            match self.editor.save() {
                Ok(()) => self.toast("💾 Сохранено (Ctrl+S)".into()),
                Err(e) => self.toast(format!("⚠ {e}")),
            }
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::P)) {
            self.ui.show_palette = !self.ui.show_palette;
            self.ui.palette_query.clear();
        }

        let mut due_tasks: Vec<(String, String)> = Vec::new();
        for t in self.scheduler_compliance.sched_tasks.iter_mut() {
            let due = match t.last_run {
                Some(l) => l.elapsed() > Duration::from_secs(t.interval_min * 60),
                None => true,
            };
            if due {
                t.last_run = Some(Instant::now());
                due_tasks.push((t.playbook.clone(), t.inventory.clone()));
            }
        }
        for (pb, inv) in due_tasks {
            if self.is_running() {
                self.toast(format!("⏰ Планировщик пропущен (идёт запуск): {pb}"));
                continue;
            }
            let old_playbook = self.playbook_path.clone();
            let old_inventory = self.inventory_path.clone();
            self.playbook_path = pb.clone();
            self.inventory_path = inv;
            let started = self.start_run();
            self.playbook_path = old_playbook;
            self.inventory_path = old_inventory;
            if started {
                self.toast(format!("⏰ Планировщик: {}", pb));
            }
        }

        let toast_secs = self.ui.toast_secs.clamp(1.0, 30.0);
        self.ui
            .toasts
            .retain(|(_, t)| t.elapsed() < Duration::from_secs_f32(toast_secs));
        if ctx.input(|i| i.viewport().close_requested()) {
            self.save_config();
        }

        egui::TopBottomPanel::top("topbar")
            .exact_height(64.0)
            .frame(
                Frame::none()
                    .fill(c_bg())
                    .inner_margin(Margin::symmetric(16.0, 8.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(36.0, 36.0), Sense::hover());
                    ui.painter().rect_filled(
                        rect,
                        Rounding::same(10.0),
                        c_blue().gamma_multiply(0.16),
                    );
                    ui.painter().rect_stroke(
                        rect,
                        Rounding::same(10.0),
                        Stroke::new(1.2_f32, c_blue().gamma_multiply(0.8)),
                    );
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        "⚡",
                        FontId::proportional(18.0),
                        c_blue(),
                    );
                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(APP_NAME).size(21.0).color(c_tx()).strong());
                        ui.label(
                            RichText::new("Ansible control center")
                                .color(c_tm())
                                .size(12.0),
                        );
                    });
                    ui.add_space(12.0);
                    ui.label(RichText::new("v").color(c_tm()).size(12.0));
                    ui.label(
                        RichText::new(APP_VERSION)
                            .color(c_tm())
                            .size(12.0)
                            .monospace(),
                    );
                    ui.add_space(14.0);
                    Frame::none()
                        .fill(c_surf())
                        .rounding(Rounding::same(20.0))
                        .inner_margin(Margin::symmetric(10.0, 4.0))
                        .show(ui, |ui| {
                            ui.label(RichText::new(tab_title(self.tab)).color(c_tx()).size(12.5));
                        });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .button(RichText::new("О программе").size(12.5))
                            .on_hover_text("Сведения о приложении")
                            .clicked()
                        {
                            self.ui.show_about = true;
                        }
                        if ui
                            .button(RichText::new("⚙ Настройки").size(12.5))
                            .on_hover_text("Тема, уведомления и пути по умолчанию")
                            .clicked()
                        {
                            self.ui.show_settings = true;
                        }
                        if ui
                            .button(format!("🎨 {}", THEME_NAMES[self.ui.theme_idx]))
                            .on_hover_text("Сменить тему оформления")
                            .clicked()
                        {
                            self.cycle_theme(ctx);
                        }
                        if ui
                            .button("🔄")
                            .on_hover_text("Проверить обновления")
                            .clicked()
                        {
                            self.check_updates();
                        }
                        ui.add_space(6.0);
                        let state = self.session().state.clone();
                        let (dot, text, color) = match state {
                            RunState::Idle => ("●", "Ожидание", c_tm()),
                            RunState::Running => ("●", "Выполняется", c_orange()),
                            RunState::Finished { success: true } => ("●", "Успешно", c_green()),
                            RunState::Finished { success: false } => ("●", "Ошибка", c_red()),
                        };
                        Frame::none()
                            .fill(color.gamma_multiply(0.10))
                            .rounding(Rounding::same(20.0))
                            .inner_margin(Margin::symmetric(10.0, 4.0))
                            .show(ui, |ui| {
                                ui.colored_label(
                                    color,
                                    RichText::new(format!("{dot} {text}")).size(12.0),
                                );
                            });
                    });
                });
                let line_y = ui.max_rect().bottom() + 7.0;
                ui.painter().hline(
                    ui.max_rect().x_range(),
                    line_y,
                    Stroke::new(1.0_f32, c_surfh().gamma_multiply(0.65)),
                );
            });

        egui::SidePanel::left("nav_rail")
            .resizable(true)
            .default_width(244.0)
            .min_width(210.0)
            .max_width(310.0)
            .frame(
                Frame::none()
                    .fill(c_bgd())
                    .inner_margin(Margin::symmetric(12.0, 10.0)),
            )
            .show(ctx, |ui| {
                ui.add_space(2.0);
                ui.label(RichText::new("НАВИГАЦИЯ").size(12.0).color(c_tm()).strong());
                ui.add_space(4.0);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let running = self.is_running();
                        for (group, items) in NAV_GROUPS {
                            ui.add_space(7.0);
                            ui.label(
                                RichText::new(*group)
                                    .size(12.0)
                                    .color(c_tm().gamma_multiply(0.9)),
                            );
                            ui.add_space(1.0);
                            for (tab, icon, label, hint) in *items {
                                if nav_row(ui, *tab, icon, label, hint, self.tab == *tab, running) {
                                    self.tab = *tab;
                                }
                                ui.add_space(1.0);
                            }
                        }
                        ui.add_space(8.0);
                        ui.separator();
                        ui.add_space(6.0);
                        let jobs = self
                            .background_jobs
                            .iter()
                            .filter(|j| j.status == "Running")
                            .count();
                        ui.label(
                            RichText::new(format!(
                                "{} хостов · {} активных",
                                self.hosts.len(),
                                jobs
                            ))
                            .size(12.0)
                            .color(c_tm()),
                        );
                    });
            });

        egui::TopBottomPanel::bottom("statusbar")
            .exact_height(28.0)
            .frame(
                Frame::none()
                    .fill(c_bgd())
                    .inner_margin(Margin::symmetric(12.0, 4.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let ansible_ok = !self.ui.ansible_version.contains("not installed");
                    ui.colored_label(if ansible_ok { c_green() } else { c_orange() }, "●");
                    let version = if self.ui.ansible_version.chars().count() > 64 {
                        let short: String = self.ui.ansible_version.chars().take(61).collect();
                        format!("{short}…")
                    } else {
                        self.ui.ansible_version.clone()
                    };
                    ui.label(RichText::new(version).color(c_tm()).size(12.0))
                        .on_hover_text(&self.ui.ansible_version);
                    ui.separator();
                    ui.label(
                        RichText::new(format!("Хосты: {}", self.hosts.len()))
                            .color(c_tm())
                            .size(12.0),
                    );
                    ui.separator();
                    let running_jobs = self
                        .background_jobs
                        .iter()
                        .filter(|j| j.status == "Running")
                        .count();
                    ui.label(
                        RichText::new(format!("Задачи: {}", running_jobs))
                            .color(c_tm())
                            .size(12.0),
                    );
                    ui.separator();
                    ui.label(
                        RichText::new("F5 — запуск · Esc — стоп · Ctrl+P — палитра")
                            .color(c_tm())
                            .size(12.0),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{} v{}", APP_NAME, APP_VERSION))
                                .color(c_tm())
                                .size(12.0),
                        );
                    });
                });
            });

        if self.ui.show_settings {
            self.show_settings_window(ctx);
        }
        if self.ui.show_about {
            self.show_about_window(ctx);
        }

        if self.ui.show_palette {
            let mut action: Option<String> = None;
            let mut open = self.ui.show_palette;
            let mut query = self.ui.palette_query.clone();
            let cmds = self.commands();
            egui::Window::new("⌘ Command Palette")
                .anchor(egui::Align2::CENTER_TOP, [0.0, 90.0])
                .default_size([440.0, 320.0])
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.text_edit_singleline(&mut query);
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for (id, label) in &cmds {
                            let q = query.to_lowercase();
                            if !q.is_empty() && !label.to_lowercase().contains(&q) {
                                continue;
                            }
                            if ui.selectable_label(false, label).clicked() {
                                action = Some(id.clone());
                            }
                        }
                    });
                });
            self.ui.palette_query = query;
            self.ui.show_palette = open;
            if let Some(id) = action {
                self.run_command(&id);
                self.ui.show_palette = false;
            }
        }

        match self.tab {
            Tab::Run => self.show_run(ctx),
            Tab::Editor => self.show_editor(ctx),
            Tab::Constructor => self.show_constructor(ctx),
            Tab::Admin => self.show_admin(ctx),
            Tab::AdHoc => self.show_adhoc(ctx),
            Tab::Library => self.show_library(ctx),
            Tab::Roles => self.show_roles(ctx),
            Tab::DiffView => self.show_diff(ctx),
            Tab::Graph => self.show_graph(ctx),
            Tab::Terraform => self.show_terraform(ctx),
            Tab::Tools => self.show_tools(ctx),
            Tab::History => self.show_history(ctx),
            Tab::Domain => self.show_domain(ctx),
            Tab::Profiles => self.show_profiles(ctx),
            Tab::Workflow => self.show_workflow(ctx),
            Tab::OpsCenter => self.show_opscenter(ctx),
            Tab::Compliance => self.show_compliance(ctx),
        }

        self.show_global_modals(ctx);

        egui::Area::new(egui::Id::new("toasts"))
            .fixed_pos(egui::pos2(250.0, 74.0))
            .show(ctx, |ui| {
                ui.set_max_width(440.0);
                for (msg, t) in &self.ui.toasts {
                    let alpha = 1.0 - (t.elapsed().as_secs_f32() / toast_secs);
                    Frame::none()
                        .fill(c_blue().gamma_multiply(0.28 * alpha))
                        .rounding(Rounding::same(8.0))
                        .inner_margin(Margin::same(10.0))
                        .show(ui, |ui| {
                            ui.colored_label(c_tx().gamma_multiply(alpha), msg);
                        });
                    ui.add_space(4.0);
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yaml_scalar_keeps_plain_values() {
        assert_eq!(yaml_scalar("nginx"), "nginx");
        assert_eq!(yaml_scalar("3"), "3");
    }

    #[test]
    fn yaml_scalar_quotes_dangerous_values() {
        let value = yaml_scalar("foo: bar");
        assert!(value.starts_with('\'') || value.starts_with('"'), "{value}");
    }

    #[test]
    fn examples_are_discoverable() {
        let path = default_asset(&["examples/site.yml"]);
        assert!(path.ends_with("site.yml"));
        assert!(Path::new(&path).is_file());
    }

    #[test]
    fn parse_playbook_tasks_skips_task_keywords() {
        let raw: Vec<serde_yaml::Value> = serde_yaml::from_str(
            r#"
- name: web
  hosts: all
  become: yes
  vars:
    x: 1
  tasks:
    - name: install
      dnf:
        name: nginx
      become: yes
      tags: [web]
      ignore_errors: yes
    - name: restart
      service:
        name: nginx
      when: ansible_os_family == "RedHat"
"#,
        )
        .unwrap();
        let tasks = parse_playbook_tasks(&raw);
        assert_eq!(tasks.len(), 2);
        assert_eq!(tasks[0].name, "install");
        assert_eq!(tasks[0].module, "dnf");
        assert_eq!(tasks[0].source_index, 0);
        assert_eq!(tasks[1].name, "restart");
        assert_eq!(tasks[1].module, "service");
        assert_eq!(tasks[1].source_index, 1);
    }

    #[test]
    fn reorder_playbook_tasks_handles_duplicate_names() {
        let raw: Vec<serde_yaml::Value> = serde_yaml::from_str(
            r#"
- name: play
  hosts: all
  tasks:
    - name: same
      debug:
        msg: one
    - name: same
      debug:
        msg: two
"#,
        )
        .unwrap();
        let mut tasks = parse_playbook_tasks(&raw);
        tasks.swap(0, 1);
        let reordered = reorder_playbook_tasks(&raw, &tasks).unwrap();
        let seq = reordered[0]
            .get("tasks")
            .and_then(|t| t.as_sequence())
            .unwrap();
        assert_eq!(
            seq[0]
                .get("debug")
                .and_then(|d| d.get("msg"))
                .and_then(|m| m.as_str()),
            Some("two")
        );
        assert_eq!(
            seq[1]
                .get("debug")
                .and_then(|d| d.get("msg"))
                .and_then(|m| m.as_str()),
            Some("one")
        );
    }

    #[test]
    fn reorder_playbook_tasks_rejects_mismatch_without_panic() {
        let raw: Vec<serde_yaml::Value> = serde_yaml::from_str(
            "- name: play\n  hosts: all\n  tasks:\n    - name: a\n      debug:\n        msg: one\n    - name: b\n      debug:\n        msg: two\n",
        )
        .unwrap();
        let mut missing = parse_playbook_tasks(&raw);
        missing.pop();
        assert!(reorder_playbook_tasks(&raw, &missing).is_err());
        let mut duplicate = parse_playbook_tasks(&raw);
        duplicate[1].source_index = duplicate[0].source_index;
        assert!(reorder_playbook_tasks(&raw, &duplicate).is_err());
    }

    #[test]
    fn write_generated_playbook_sanitizes_name() {
        let dir = std::env::current_dir()
            .unwrap()
            .join("target")
            .join("test-tmp")
            .join(format!("app_generated_{}", uuid::Uuid::new_v4()));
        let path = write_generated_playbook_in(&dir, "../evil/na me:test", "---\n[]\n").unwrap();
        assert_eq!(path.parent().unwrap(), dir.as_path());
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.ends_with(".yml"), "{name}");
        assert!(!name.contains(".."), "{name}");
        assert!(!name.contains('/') && !name.contains('\\') && !name.contains(':'));
        assert_eq!(sanitize_generated_name(""), "playbook");
        assert_eq!(sanitize_generated_name("___"), "playbook");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "---\n[]\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn all_tabs_have_titles() {
        for tab in [
            Tab::Run,
            Tab::Editor,
            Tab::Constructor,
            Tab::Admin,
            Tab::AdHoc,
            Tab::Library,
            Tab::Roles,
            Tab::DiffView,
            Tab::Graph,
            Tab::Terraform,
            Tab::Tools,
            Tab::History,
            Tab::Domain,
            Tab::Profiles,
            Tab::Workflow,
            Tab::OpsCenter,
            Tab::Compliance,
        ] {
            assert!(!tab_title(tab).is_empty());
        }
    }
}
