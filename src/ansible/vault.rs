use std::process::Stdio;

/// Запускает `ansible-vault` без интерактивного ввода и проверяет код возврата.
pub fn run(action: &str, file: &str, pass_file: Option<&str>) -> Result<String, String> {
    if !matches!(
        action,
        "encrypt" | "decrypt" | "view" | "edit" | "rekey" | "create"
    ) {
        return Err(format!("неизвестное действие ansible-vault: {action}"));
    }
    if file.trim().is_empty() {
        return Err("не указан файл".into());
    }
    let mut cmd = std::process::Command::new("ansible-vault");
    if let Some(p) = pass_file {
        cmd.arg("--vault-password-file").arg(p);
    }
    cmd.arg(action)
        .arg(file)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let out = cmd.output().map_err(|e| e.to_string())?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
    .trim()
    .to_string();
    if out.status.success() {
        Ok(text)
    } else if text.is_empty() {
        Err(format!(
            "ansible-vault завершился с кодом {}",
            out.status.code().unwrap_or(-1)
        ))
    } else {
        Err(text)
    }
}
