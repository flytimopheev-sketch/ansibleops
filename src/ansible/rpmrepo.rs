use std::process::Stdio;

pub fn list_rpms(dir: &str) -> Vec<String> {
    let mut v = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            if e.path().extension().and_then(|s| s.to_str()) == Some("rpm") {
                v.push(e.file_name().to_string_lossy().into_owned());
            }
        }
    }
    v.sort();
    v
}

/// Создаёт repodata. Пробует `createrepo`, затем `createrepo_c`; ошибки
/// выполнения возвращаются как `Err`, а не маскируются под успех.
pub fn createrepo(dir: &str) -> Result<String, String> {
    if dir.trim().is_empty() {
        return Err("не указан каталог с RPM".into());
    }
    let mut last_not_found: Option<String> = None;
    for bin in ["createrepo", "createrepo_c"] {
        match std::process::Command::new(bin)
            .arg(dir)
            .stdin(Stdio::null())
            .output()
        {
            Ok(out) => {
                let text = format!(
                    "{}{}",
                    String::from_utf8_lossy(&out.stdout),
                    String::from_utf8_lossy(&out.stderr)
                )
                .trim()
                .to_string();
                if out.status.success() {
                    return Ok(text);
                }
                return Err(if text.is_empty() {
                    format!(
                        "{bin} завершился с кодом {}",
                        out.status.code().unwrap_or(-1)
                    )
                } else {
                    text
                });
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                last_not_found = Some(e.to_string());
            }
            Err(e) => return Err(format!("{bin}: {e}")),
        }
    }
    Err(format!(
        "createrepo/createrepo_c не найден в PATH{}",
        last_not_found.map(|e| format!(": {e}")).unwrap_or_default()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn createrepo_rejects_empty_dir() {
        assert!(createrepo("  ").is_err());
    }
}
