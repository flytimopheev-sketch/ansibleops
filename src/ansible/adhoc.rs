use crate::models::{AdminAction, BackgroundJob};
use anyhow::Result;
use chrono::Local;
use std::io::{BufRead, BufReader};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, BufReader as TokioBufReader};
use tokio::process::Command;
use tokio::sync::mpsc;
use uuid::Uuid;

pub struct AdHocRunner;

impl AdHocRunner {
    pub async fn run_admin_action(
        action: AdminAction,
        inventory: &str,
        job_tx: mpsc::Sender<BackgroundJob>,
    ) -> Result<()> {
        action.validate().map_err(anyhow::Error::msg)?;
        let module_args = action.build_args().map_err(anyhow::Error::msg)?;
        let job_id = Uuid::new_v4().to_string();
        let initial_job = BackgroundJob {
            id: job_id.clone(),
            name: format!("{}: {}", action.module_type_to_str(), action.name),
            status: "Running".into(),
            progress: 0.1,
            output: vec![format!(
                "Starting {} on {}...",
                action.module_type_to_str(),
                action.target_hosts
            )],
            started_at: Local::now(),
        };
        let _ = job_tx.send(initial_job.clone()).await;

        let mut cmd = Command::new("ansible");
        cmd.arg(&action.target_hosts)
            .arg("-i")
            .arg(inventory)
            .arg("-m")
            .arg(action.module_type_to_ansible_module())
            .arg("-a")
            .arg(module_args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if action.use_become {
            cmd.arg("--become");
        }
        if action.check_mode {
            cmd.arg("--check");
        }
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                let mut f = initial_job;
                f.status = "Failed".into();
                f.progress = 1.0;
                f.output.push(format!("Error: {e}"));
                let _ = job_tx.send(f).await;
                return Ok(());
            }
        };
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| anyhow::anyhow!("не удалось получить stdout от процесса ansible"))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| anyhow::anyhow!("не удалось получить stderr от процесса ansible"))?;

        let stderr_buf = Arc::new(Mutex::new(Vec::new()));
        let stderr_sink = stderr_buf.clone();
        let stderr_task = tokio::spawn(async move {
            let mut reader = TokioBufReader::new(stderr).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                if let Ok(mut buf) = stderr_sink.lock() {
                    buf.push(line);
                }
            }
        });

        let mut reader = TokioBufReader::new(stdout).lines();
        let mut output_lines = initial_job.output.clone();
        let mut base_job = initial_job;
        let idle_timeout = Duration::from_secs(600);
        let mut last_output = Instant::now();
        let mut timed_out = false;
        loop {
            match tokio::time::timeout(Duration::from_millis(250), reader.next_line()).await {
                Ok(Ok(Some(line))) => {
                    last_output = Instant::now();
                    output_lines.push(line);
                    let mut u = base_job.clone();
                    u.output = output_lines.clone();
                    u.progress = 0.5;
                    let _ = job_tx.send(u).await;
                }
                Ok(Ok(None)) => break,
                Ok(Err(e)) => {
                    output_lines.push(format!("read error: {e}"));
                    break;
                }
                Err(_) if last_output.elapsed() > idle_timeout => {
                    timed_out = true;
                    break;
                }
                Err(_) => {}
            }
        }
        if timed_out {
            let _ = child.kill().await;
        }
        let status = child.wait().await?;
        let _ = tokio::time::timeout(Duration::from_secs(2), stderr_task).await;
        if let Ok(buf) = stderr_buf.lock() {
            for line in buf.iter() {
                output_lines.push(format!("stderr: {line}"));
            }
        }
        base_job.output = output_lines;
        base_job.progress = 1.0;
        base_job.status = if !timed_out && status.success() {
            "Success".into()
        } else {
            "Failed".into()
        };
        let _ = job_tx.send(base_job).await;
        Ok(())
    }
}

impl AdminAction {
    pub fn module_type_to_str(&self) -> &'static str {
        match self.module_type {
            crate::models::AdminModuleType::Package => "Package",
            crate::models::AdminModuleType::Service => "Service",
            crate::models::AdminModuleType::User => "User",
            crate::models::AdminModuleType::File => "File",
        }
    }
    pub fn module_type_to_ansible_module(&self) -> &'static str {
        match self.module_type {
            crate::models::AdminModuleType::Package => "package",
            crate::models::AdminModuleType::Service => "service",
            crate::models::AdminModuleType::User => "user",
            crate::models::AdminModuleType::File => "file",
        }
    }

    /// Проверяет обязательные поля перед запуском задачи.
    pub fn validate(&self) -> Result<(), String> {
        let hosts = self.target_hosts.trim();
        if hosts.is_empty() {
            return Err("Укажите целевые хосты".into());
        }
        if hosts.starts_with('-') || hosts.chars().any(|c| c.is_control()) {
            return Err("Недопустимое значение целевых хостов".into());
        }
        let name = self.name.trim();
        if name.is_empty() {
            return Err("Укажите имя пакета/службы/пользователя/файла".into());
        }
        if name.chars().any(|c| c.is_control()) {
            return Err("Имя содержит недопустимые символы".into());
        }
        self.build_args()?;
        Ok(())
    }

    /// Собирает аргументы `-a` для Ansible-модуля с учётом выбранного действия
    /// (например, `name=nginx state=present`, `name=sshd enabled=yes`).
    pub fn build_args(&self) -> Result<String, String> {
        use crate::models::AdminModuleType;
        let raw_name = self.name.trim();
        if raw_name.is_empty() {
            return Err("Укажите имя пакета/службы/пользователя/файла".into());
        }
        let name = quote_module_value(raw_name);
        let raw_action = self.action.trim();
        let action = raw_action.to_ascii_lowercase();
        let base = match self.module_type {
            AdminModuleType::Package => {
                let state = match action.as_str() {
                    "install" | "present" => "present",
                    "remove" | "absent" | "uninstall" => "absent",
                    "update" | "latest" | "upgrade" => "latest",
                    "" => return Err("Укажите действие: install, remove или update".into()),
                    _ => return Err(format!("Неизвестное действие для пакета: {raw_action}")),
                };
                format!("name={name} state={state}")
            }
            AdminModuleType::Service => match action.as_str() {
                "started" | "stopped" | "restarted" | "reloaded" => {
                    format!("name={name} state={action}")
                }
                "start" => format!("name={name} state=started"),
                "stop" => format!("name={name} state=stopped"),
                "restart" => format!("name={name} state=restarted"),
                "reload" => format!("name={name} state=reloaded"),
                "enabled" | "enable" => format!("name={name} enabled=yes"),
                "disabled" | "disable" => format!("name={name} enabled=no"),
                "" => {
                    return Err(
                        "Укажите действие: started, stopped, restarted, enabled или disabled"
                            .into(),
                    )
                }
                _ => return Err(format!("Неизвестное действие для службы: {raw_action}")),
            },
            AdminModuleType::User => {
                let state = match action.as_str() {
                    "present" | "create" | "add" => "present",
                    "absent" | "remove" | "delete" => "absent",
                    "" => return Err("Укажите действие: present или absent".into()),
                    _ => {
                        return Err(format!(
                            "Неизвестное действие для пользователя: {raw_action}"
                        ))
                    }
                };
                format!("name={name} state={state}")
            }
            AdminModuleType::File => {
                let state = match action.as_str() {
                    "present" | "file" => "file",
                    "absent" | "remove" | "delete" => "absent",
                    "directory" | "dir" => "directory",
                    "touch" => "touch",
                    "link" => "link",
                    "" => return Err("Укажите действие: present, absent или directory".into()),
                    _ => return Err(format!("Неизвестное действие для файла: {raw_action}")),
                };
                format!("path={name} state={state}")
            }
        };
        let extra = self.extra_args.trim();
        if extra.is_empty() {
            Ok(base)
        } else {
            Ok(format!("{base} {extra}"))
        }
    }
}

/// Значение для `-a` модуля: простое оставляем как есть, со спецсимволами —
/// экранируем для shlex-разбора Ansible.
fn quote_module_value(value: &str) -> String {
    if !value.is_empty()
        && value.chars().all(|c| {
            c.is_ascii_alphanumeric()
                || matches!(c, '-' | '_' | '.' | '/' | ':' | '@' | '+' | ',' | '=')
        })
    {
        value.to_string()
    } else {
        crate::ansible::ops::shell_quote(value)
    }
}

/// Универсальный потоковый запуск ad-hoc команды (для Ops/Domain/Workflow).
/// Вывод stdout/stderr передаётся построчно по мере появления.
pub fn run_raw(
    hosts: &str,
    module: &str,
    args: &str,
    inventory: &str,
    use_become: bool,
    tx: std::sync::mpsc::Sender<String>,
) {
    let mut cmd = std::process::Command::new("ansible");
    cmd.arg(hosts)
        .arg("-i")
        .arg(inventory)
        .arg("-m")
        .arg(module)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if !args.is_empty() {
        cmd.arg("-a").arg(args);
    }
    if use_become {
        cmd.arg("--become");
    }
    let _ = tx.send(format!("$ ansible {hosts} -m {module} {args}"));
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            let _ = tx.send(format!("error: {e}"));
            return;
        }
    };
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let tx_err = tx.clone();
    let err_thread = std::thread::spawn(move || {
        if let Some(stderr) = stderr {
            for line in BufReader::new(stderr).lines().map_while(|r| r.ok()) {
                let _ = tx_err.send(format!("ERR: {line}"));
            }
        }
    });
    if let Some(stdout) = stdout {
        for line in BufReader::new(stdout).lines().map_while(|r| r.ok()) {
            let _ = tx.send(line);
        }
    }
    let code = child.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
    let _ = err_thread.join();
    let _ = tx.send(format!("exit: {code}"));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::AdminModuleType;

    fn action(module_type: AdminModuleType, action: &str, name: &str) -> AdminAction {
        AdminAction {
            target_hosts: "all".into(),
            module_type,
            action: action.into(),
            name: name.into(),
            extra_args: String::new(),
            use_become: true,
            check_mode: false,
        }
    }

    #[test]
    fn build_args_maps_package_actions() {
        let mut a = action(AdminModuleType::Package, "install", "nginx");
        assert_eq!(a.build_args().unwrap(), "name=nginx state=present");
        a.action = "remove".into();
        assert_eq!(a.build_args().unwrap(), "name=nginx state=absent");
        a.action = "update".into();
        assert_eq!(a.build_args().unwrap(), "name=nginx state=latest");
        a.action = "bogus".into();
        assert!(a.build_args().is_err());
    }

    #[test]
    fn build_args_maps_service_actions() {
        let mut a = action(AdminModuleType::Service, "restarted", "sshd");
        assert_eq!(a.build_args().unwrap(), "name=sshd state=restarted");
        a.action = "stopped".into();
        assert_eq!(a.build_args().unwrap(), "name=sshd state=stopped");
        a.action = "enabled".into();
        assert_eq!(a.build_args().unwrap(), "name=sshd enabled=yes");
        a.action = "disabled".into();
        assert_eq!(a.build_args().unwrap(), "name=sshd enabled=no");
        a.action = "enable".into();
        assert_eq!(a.build_args().unwrap(), "name=sshd enabled=yes");
    }

    #[test]
    fn build_args_maps_user_and_file_actions() {
        let mut a = action(AdminModuleType::User, "present", "deploy");
        assert_eq!(a.build_args().unwrap(), "name=deploy state=present");
        a.action = "absent".into();
        assert_eq!(a.build_args().unwrap(), "name=deploy state=absent");
        let mut f = action(AdminModuleType::File, "directory", "/etc/app");
        assert_eq!(f.build_args().unwrap(), "path=/etc/app state=directory");
        f.action = "absent".into();
        assert_eq!(f.build_args().unwrap(), "path=/etc/app state=absent");
        f.extra_args = "mode=0755".into();
        assert_eq!(
            f.build_args().unwrap(),
            "path=/etc/app state=absent mode=0755"
        );
    }

    #[test]
    fn build_args_quotes_names_with_spaces() {
        let f = action(AdminModuleType::File, "present", "/etc/my config.conf");
        assert_eq!(
            f.build_args().unwrap(),
            "path='/etc/my config.conf' state=file"
        );
    }

    #[test]
    fn validate_rejects_empty_hosts_or_name() {
        let mut a = action(AdminModuleType::Package, "install", "");
        assert!(a.validate().is_err());
        a.name = "nginx".into();
        assert!(a.validate().is_ok());
        a.target_hosts = " ".into();
        assert!(a.validate().is_err());
        a.target_hosts = "-bad".into();
        assert!(a.validate().is_err());
    }
}
