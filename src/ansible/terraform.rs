use crate::models::TerraformConfig;
use anyhow::Result;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc;

#[derive(Debug, Clone)]
pub struct TfEvent {
    pub line: String,
    pub is_error: bool,
}

pub struct TerraformRunner;

/// Формирует аргументы terraform. `apply`/`destroy` требуют явного
/// auto-approve, чтобы процесс не завис в интерактивном подтверждении.
pub fn build_tf_args(cfg: &TerraformConfig, action: &str) -> Result<Vec<String>, String> {
    if !matches!(action, "init" | "plan" | "apply" | "destroy") {
        return Err(format!("неизвестное действие terraform: {action}"));
    }
    let mut args = vec![action.to_string(), "-input=false".to_string()];
    if matches!(action, "apply" | "destroy") {
        if !cfg.auto_approve {
            return Err(format!(
                "terraform {action} требует включённого Auto-approve"
            ));
        }
        args.push("-auto-approve".to_string());
    }
    Ok(args)
}

impl TerraformRunner {
    pub async fn run_cmd(
        cfg: &TerraformConfig,
        action: &str,
        tx: mpsc::Sender<TfEvent>,
    ) -> Result<bool> {
        let args = build_tf_args(cfg, action).map_err(anyhow::Error::msg)?;
        let mut cmd = Command::new("terraform");
        cmd.args(&args)
            .current_dir(&cfg.workdir)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = cmd.spawn()?;
        let out = child
            .stdout
            .take()
            .ok_or_else(|| anyhow::anyhow!("не удалось получить stdout от процесса terraform"))?;
        let err = child
            .stderr
            .take()
            .ok_or_else(|| anyhow::anyhow!("не удалось получить stderr от процесса terraform"))?;
        let tx1 = tx.clone();
        let h1 = tokio::spawn(async move {
            let mut r = BufReader::new(out).lines();
            while let Ok(Some(l)) = r.next_line().await {
                let _ = tx1
                    .send(TfEvent {
                        line: l,
                        is_error: false,
                    })
                    .await;
            }
        });
        let tx2 = tx.clone();
        let h2 = tokio::spawn(async move {
            let mut r = BufReader::new(err).lines();
            while let Ok(Some(l)) = r.next_line().await {
                let _ = tx2
                    .send(TfEvent {
                        line: l,
                        is_error: true,
                    })
                    .await;
            }
        });

        let read_timeout = Duration::from_secs(300);
        let status = match tokio::time::timeout(read_timeout, child.wait()).await {
            Ok(res) => Some(res?),
            Err(_) => {
                let _ = child.kill().await;
                let _ = child.wait().await;
                let _ = tx
                    .send(TfEvent {
                        line: format!(
                            "⏱ terraform {action}: превышен таймаут {} с — процесс остановлен",
                            read_timeout.as_secs()
                        ),
                        is_error: true,
                    })
                    .await;
                None
            }
        };
        // После завершения/убийства процесса потоки чтения должны закрыться.
        let _ = tokio::time::timeout(Duration::from_secs(5), async {
            let _ = h1.await;
            let _ = h2.await;
        })
        .await;
        Ok(status.map(|s| s.success()).unwrap_or(false))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(auto_approve: bool) -> TerraformConfig {
        TerraformConfig {
            workdir: std::path::PathBuf::from("."),
            auto_approve,
        }
    }

    #[test]
    fn init_and_plan_use_input_false() {
        assert_eq!(
            build_tf_args(&cfg(false), "init").unwrap(),
            vec!["init", "-input=false"]
        );
        assert_eq!(
            build_tf_args(&cfg(false), "plan").unwrap(),
            vec!["plan", "-input=false"]
        );
    }

    #[test]
    fn apply_and_destroy_require_auto_approve() {
        assert!(build_tf_args(&cfg(false), "apply").is_err());
        assert!(build_tf_args(&cfg(false), "destroy").is_err());
        assert_eq!(
            build_tf_args(&cfg(true), "apply").unwrap(),
            vec!["apply", "-input=false", "-auto-approve"]
        );
        assert_eq!(
            build_tf_args(&cfg(true), "destroy").unwrap(),
            vec!["destroy", "-input=false", "-auto-approve"]
        );
    }

    #[test]
    fn unknown_action_is_rejected() {
        assert!(build_tf_args(&cfg(true), "rm").is_err());
    }
}
