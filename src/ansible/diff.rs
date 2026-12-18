use chrono::{DateTime, Local};
use std::process::Stdio;

#[derive(Debug, Clone)]
pub struct FileChange {
    pub host: String,
    pub path: String,
    pub before: String,
    pub after: String,
    pub added_lines: usize,
    pub removed_lines: usize,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct FileVersion {
    pub file: String,
    pub host: String,
    pub content: String,
    pub saved_at: DateTime<Local>,
    pub source: String,
}

#[derive(Debug, Default)]
struct PendingDiff {
    host: Option<String>,
    path: Option<String>,
    before: Vec<String>,
    after: Vec<String>,
    in_hunk: bool,
}

impl PendingDiff {
    fn has_content(&self) -> bool {
        !self.before.is_empty() || !self.after.is_empty()
    }
}

/// Разбирает вывод `ansible-playbook --check --diff` в список изменённых файлов.
///
/// В выводе Ansible блок unified diff (`--- before: /path`, `+++ after: /path`,
/// `@@ ... @@`, строки `-`/`+`) идёт *до* строки `changed: [host]`, поэтому
/// хост сопоставляется с накопленным diff в момент появления `changed:`.
pub fn parse_check_output(output: &str) -> Vec<FileChange> {
    let mut changes = Vec::new();
    let mut pending: Option<PendingDiff> = None;

    for line in output.lines() {
        let trimmed = line.trim_end();
        let leading = trimmed.trim_start();

        if leading.starts_with("TASK [")
            || leading.starts_with("PLAY [")
            || leading.starts_with("PLAY RECAP")
        {
            if let Some(p) = pending.take() {
                push_change(p, &mut changes);
            }
            continue;
        }

        if let Some(host) = parse_changed_host(leading) {
            if let Some(mut p) = pending.take() {
                if p.host.is_none() {
                    p.host = Some(host);
                }
                push_change(p, &mut changes);
            }
            continue;
        }

        let in_hunk = pending.as_ref().map(|p| p.in_hunk).unwrap_or(false);
        if !in_hunk {
            if let Some(path) = parse_diff_header(trimmed, "---") {
                if let Some(p) = pending.take() {
                    push_change(p, &mut changes);
                }
                pending = Some(PendingDiff {
                    host: None,
                    path: Some(path),
                    ..Default::default()
                });
                continue;
            }

            if let Some(path) = parse_diff_header(trimmed, "+++") {
                let p = pending.get_or_insert_with(PendingDiff::default);
                if p.path.is_none() {
                    p.path = Some(path);
                }
                continue;
            }
        }

        if leading.starts_with("@@") {
            let p = pending.get_or_insert_with(PendingDiff::default);
            p.in_hunk = true;
            continue;
        }

        if let Some(p) = pending.as_mut() {
            if trimmed.starts_with('-') {
                p.before.push(trimmed.to_string());
            } else if trimmed.starts_with('+') {
                p.after.push(trimmed.to_string());
            }
        }
    }

    if let Some(p) = pending {
        push_change(p, &mut changes);
    }
    changes
}

fn push_change(mut p: PendingDiff, changes: &mut Vec<FileChange>) {
    if !p.has_content() {
        return;
    }
    let Some(host) = p.host.take() else {
        return;
    };
    let Some(path) = p.path.take() else {
        return;
    };
    changes.push(FileChange {
        host,
        path,
        added_lines: p.after.len(),
        removed_lines: p.before.len(),
        before: p.before.join("\n"),
        after: p.after.join("\n"),
    });
}

/// Возвращает путь из строки заголовка diff (`--- before: /path`,
/// `+++ after: /path`, `--- /path`, `+++ /path`). `/dev/null` пропускается.
fn parse_diff_header(line: &str, marker: &str) -> Option<String> {
    let rest = line.strip_prefix(marker)?.trim();
    if rest.is_empty() {
        return None;
    }
    let (labeled, path_part) = if let Some(p) = rest.strip_prefix("before:") {
        (true, p.trim())
    } else if let Some(p) = rest.strip_prefix("after:") {
        (true, p.trim())
    } else {
        (false, rest)
    };
    let path = path_part.trim_matches('"').trim_matches('\'').trim();
    if path.is_empty() || path == "/dev/null" {
        return None;
    }
    if !labeled && !path.contains('/') {
        return None;
    }
    Some(path.to_string())
}

fn parse_changed_host(line: &str) -> Option<String> {
    let rest = line.strip_prefix("changed:")?.trim_start();
    let rest = rest.strip_prefix('[')?;
    let host = rest.split(']').next()?.trim();
    if host.is_empty() {
        None
    } else {
        Some(host.to_string())
    }
}

#[derive(Debug, Clone)]
pub struct VersionStore {
    pub dir: std::path::PathBuf,
}

/// Безопасное имя компонента файла: только буквы/цифры, остальное — `_`.
fn sanitize_component(input: &str) -> String {
    let mut out = String::new();
    let mut last_underscore = false;
    for c in input.chars() {
        if c.is_alphanumeric() {
            out.push(c);
            last_underscore = false;
        } else if !last_underscore {
            out.push('_');
            last_underscore = true;
        }
    }
    let trimmed = out.trim_matches('_');
    let limited: String = trimmed.chars().take(80).collect();
    if limited.is_empty() {
        "unknown".into()
    } else {
        limited
    }
}

impl VersionStore {
    pub fn new() -> Result<Self, String> {
        let dir = dirs::data_local_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("."))
            .join("ansibleops")
            .join("versions");
        Self::with_dir(dir)
    }

    /// Создаёт хранилище в указанном каталоге (используется в тестах).
    pub fn with_dir(dir: std::path::PathBuf) -> Result<Self, String> {
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        Ok(Self { dir })
    }

    pub fn save(&self, host: &str, file: &str, content: &str, source: &str) -> Result<(), String> {
        let ts = Local::now().format("%Y%m%d_%H%M%S_%f");
        let safe_host = sanitize_component(host);
        let safe_file = sanitize_component(file);
        let fname = format!("{safe_host}_{safe_file}_{ts}.json");
        let v = FileVersion {
            file: file.to_string(),
            host: host.to_string(),
            content: content.to_string(),
            saved_at: Local::now(),
            source: source.to_string(),
        };
        let json = serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?;
        std::fs::write(self.dir.join(fname), json).map_err(|e| e.to_string())
    }

    pub fn list(&self, host: &str, file: &str) -> Vec<FileVersion> {
        let safe_host = sanitize_component(host);
        let safe_file = sanitize_component(file);
        let prefix = format!("{safe_host}_{safe_file}_");
        let mut v = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&self.dir) {
            for e in rd.flatten() {
                if let Some(n) = e.file_name().to_str() {
                    if n.starts_with(&prefix) && n.ends_with(".json") {
                        if let Ok(c) = std::fs::read_to_string(e.path()) {
                            if let Ok(fv) = serde_json::from_str::<FileVersion>(&c) {
                                // Точное сравнение защищает от коллизий после sanitize.
                                if fv.host == host && fv.file == file {
                                    v.push(fv);
                                }
                            }
                        }
                    }
                }
            }
        }
        v.sort_by_key(|b| std::cmp::Reverse(b.saved_at));
        v
    }

    pub fn fetch_remote(host: &str, file: &str, inv: &str) -> Result<String, String> {
        if host.trim().is_empty() || file.trim().is_empty() {
            return Err("Укажите хост и файл".into());
        }
        let src_arg = format!("src={}", crate::ansible::ops::shell_quote(file.trim()));
        let out = std::process::Command::new("ansible")
            .arg(host.trim())
            .arg("-i")
            .arg(inv)
            .arg("-m")
            .arg("slurp")
            .arg("-a")
            .arg(src_arg)
            .arg("-o")
            .stdin(Stdio::null())
            .output()
            .map_err(|e| e.to_string())?;
        let stdout = String::from_utf8_lossy(&out.stdout);
        match parse_slurp_output(&stdout) {
            Ok(content) => Ok(content),
            Err(e) => {
                let stderr = String::from_utf8_lossy(&out.stderr);
                let detail = if !stderr.trim().is_empty() {
                    stderr.trim().to_string()
                } else if !stdout.trim().is_empty() {
                    stdout.trim().to_string()
                } else {
                    e
                };
                Err(format!("Не удалось получить файл: {detail}"))
            }
        }
    }
}

/// Разбирает stdout `ansible -m slurp` (JSON может быть обёрнут в
/// `host | SUCCESS => {...}` и разбит на несколько строк).
pub fn parse_slurp_output(stdout: &str) -> Result<String, String> {
    let start = stdout
        .find('{')
        .ok_or_else(|| "в выводе slurp нет JSON".to_string())?;
    let end = stdout
        .rfind('}')
        .ok_or_else(|| "в выводе slurp нет завершённого JSON".to_string())?;
    if end <= start {
        return Err("в выводе slurp некорректный JSON".into());
    }
    let value: serde_json::Value = serde_json::from_str(&stdout[start..=end])
        .map_err(|e| format!("ошибка разбора ответа slurp: {e}"))?;
    let b64 = value
        .get("content")
        .and_then(|c| c.as_str())
        .ok_or_else(|| "в ответе slurp нет поля content".to_string())?;
    use base64::{engine::general_purpose, Engine};
    let bytes = general_purpose::STANDARD
        .decode(b64)
        .map_err(|e| format!("ошибка base64: {e}"))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{engine::general_purpose, Engine};

    #[test]
    fn parse_check_output_associates_diff_with_changed_host() {
        let out = r#"PLAY [web] *****

TASK [nginx config] *****
--- before: /etc/nginx/nginx.conf
+++ after: /etc/nginx/nginx.conf
@@ -1,3 +1,3 @@
 worker_processes auto;
-worker_processes 1;
+worker_processes 4;
 
changed: [web1]
"#;
        let changes = parse_check_output(out);
        assert_eq!(changes.len(), 1);
        let c = &changes[0];
        assert_eq!(c.host, "web1");
        assert_eq!(c.path, "/etc/nginx/nginx.conf");
        assert_eq!(c.removed_lines, 1);
        assert_eq!(c.added_lines, 1);
        assert!(c.before.contains("-worker_processes 1;"));
        assert!(c.after.contains("+worker_processes 4;"));
    }

    #[test]
    fn parse_check_output_handles_plain_paths_and_multiple_changes() {
        let out = r#"TASK [one] *****
--- /etc/hosts
+++ /etc/hosts
@@ -1 +1 @@
-old
+new
changed: [db1]

TASK [two] *****
--- before: /etc/a.conf
+++ after: /etc/a.conf
@@ -1 +1 @@
-x
+y
+z
changed: [web1]
changed: [web2]
"#;
        let changes = parse_check_output(out);
        assert_eq!(changes.len(), 2);
        assert_eq!(changes[0].host, "db1");
        assert_eq!(changes[0].path, "/etc/hosts");
        assert_eq!(changes[1].host, "web1");
        assert_eq!(changes[1].path, "/etc/a.conf");
        assert_eq!(changes[1].added_lines, 2);
    }

    #[test]
    fn parse_check_output_ignores_changed_without_diff() {
        let out = "TASK [ping]\nchanged: [web1]\n";
        assert!(parse_check_output(out).is_empty());
    }

    #[test]
    fn parse_slurp_output_extracts_base64_content() {
        let b64 = general_purpose::STANDARD.encode("hello\nworld");
        let out = format!(
            "web1 | SUCCESS => {{\n    \"changed\": false,\n    \"content\": \"{b64}\",\n    \"encoding\": \"base64\"\n}}\n"
        );
        assert_eq!(parse_slurp_output(&out).unwrap(), "hello\nworld");
        let one_line = format!("web1 | SUCCESS => {{\"content\": \"{b64}\"}}");
        assert_eq!(parse_slurp_output(&one_line).unwrap(), "hello\nworld");
    }

    #[test]
    fn parse_slurp_output_reports_errors() {
        assert!(parse_slurp_output("web1 | UNREACHABLE! => {}").is_err());
        assert!(parse_slurp_output("no json here").is_err());
        assert!(parse_slurp_output("web1 | SUCCESS => {\"changed\": false}").is_err());
    }

    #[test]
    fn version_store_sanitizes_names_and_lists_exact_file() {
        let base = std::env::current_dir().unwrap().join("target/test-tmp");
        std::fs::create_dir_all(&base).unwrap();
        let dir = base.join(format!(
            "ansibleops_versions_test_{}_{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        let store = VersionStore::with_dir(dir.clone()).unwrap();
        store
            .save("web/../1", "../../etc/passwd", "content-1", "test")
            .unwrap();
        store
            .save("web/../1", "../../etc/passwd", "content-2", "test")
            .unwrap();
        store.save("other", "passwd", "other", "test").unwrap();
        let entries: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(entries.len(), 3);
        assert!(entries
            .iter()
            .all(|n| !n.contains('/') && !n.contains('\\') && !n.contains("..")));
        let versions = store.list("web/../1", "../../etc/passwd");
        assert_eq!(versions.len(), 2);
        assert!(versions.iter().all(|v| v.host == "web/../1"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
