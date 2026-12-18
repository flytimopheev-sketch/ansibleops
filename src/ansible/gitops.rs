use std::process::Stdio;

/// Проверяет каталог и сообщение перед коммитом.
pub fn validate_commit_inputs(dir: &str, message: &str) -> Result<(), String> {
    if dir.trim().is_empty() {
        return Err("Укажите каталог Git".into());
    }
    if !std::path::Path::new(dir).is_dir() {
        return Err("Каталог Git не найден".into());
    }
    if message.trim().is_empty() {
        return Err("Укажите сообщение коммита".into());
    }
    Ok(())
}

/// Выполняет git и возвращает stdout/stderr; ошибки (ненулевой код, отсутствие
/// git) возвращаются как `Err`.
pub fn run_result(dir: &str, args: &[&str]) -> Result<String, String> {
    if dir.trim().is_empty() {
        return Err("не указан каталог Git".into());
    }
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("git: {e}"))?;
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !stderr.trim().is_empty() {
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&stderr);
    }
    let text = text.trim().to_string();
    if out.status.success() {
        Ok(text)
    } else if text.is_empty() {
        Err(format!(
            "git завершился с кодом {}",
            out.status.code().unwrap_or(-1)
        ))
    } else {
        Err(text)
    }
}

pub fn run(dir: &str, args: &[&str]) -> String {
    match run_result(dir, args) {
        Ok(s) => s,
        Err(e) => format!("git error: {e}"),
    }
}

/// `git add -A` + `git commit -m <message>` с проверкой входных данных.
pub fn commit_all(dir: &str, message: &str) -> Result<String, String> {
    validate_commit_inputs(dir, message)?;
    let add = run_result(dir, &["add", "-A"])?;
    let commit = run_result(dir, &["commit", "-m", message.trim()])?;
    Ok(match (add.is_empty(), commit.is_empty()) {
        (true, _) => commit,
        (_, true) => add,
        _ => format!("{add}\n{commit}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_commit_inputs_checks_dir_and_message() {
        let tmp = std::env::temp_dir();
        let dir = tmp.to_string_lossy().into_owned();
        assert!(validate_commit_inputs("", "msg").is_err());
        assert!(validate_commit_inputs(&dir, "   ").is_err());
        assert!(validate_commit_inputs(&dir, "msg").is_ok());
        assert!(validate_commit_inputs("Z:/definitely/not/exists", "msg").is_err());
    }
}
