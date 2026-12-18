use crate::models::RunSession;

fn html_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn to_html(s: &RunSession) -> String {
    let mut rows = String::new();
    for ev in &s.events {
        let color = match ev.status {
            crate::models::TaskStatus::Ok => "#9ece6a",
            crate::models::TaskStatus::Changed => "#7aa2f7",
            crate::models::TaskStatus::Failed => "#f7768e",
            _ => "#7a84a8",
        };
        rows.push_str(&format!(
            "<tr><td style='color:{}'>{:?}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            color,
            ev.status,
            html_escape(&ev.host),
            html_escape(&ev.task),
            html_escape(&ev.output)
        ));
    }
    format!("<html><head><meta charset='utf-8'><title>Report {}</title><style>body{{background:#1a1b26;color:#c0caf5;font-family:monospace}}table{{border-collapse:collapse;width:100%}}td,th{{border:1px solid #24283b;padding:6px;text-align:left}}</style></head><body><h1>⚡ Отчёт: {}</h1><p>OK: {} | Changed: {} | Failed: {} | Skipped: {}</p><table><tr><th>Status</th><th>Host</th><th>Task</th><th>Output</th></tr>{}</table></body></html>",
        html_escape(&s.playbook), html_escape(&s.playbook), s.summary.ok, s.summary.changed, s.summary.failed, s.summary.skipped, rows)
}

pub fn to_json(s: &RunSession) -> String {
    serde_json::to_string_pretty(s).unwrap_or_default()
}

fn csv_field(value: &str) -> String {
    if value.contains([';', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

pub fn to_csv(s: &RunSession) -> String {
    let mut out = String::from("status;host;task;output\n");
    for ev in &s.events {
        out.push_str(&format!(
            "{:?};{};{};{}\n",
            ev.status,
            csv_field(&ev.host),
            csv_field(&ev.task),
            csv_field(&ev.output)
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{RunSummary, TaskEvent, TaskStatus};

    fn session() -> RunSession {
        let mut s = RunSession::new("<bad>.yml".into(), "inv.ini".into());
        s.summary = RunSummary {
            ok: 1,
            changed: 0,
            failed: 0,
            skipped: 0,
        };
        s.events.push(TaskEvent {
            task: "task <x>".into(),
            host: "h&1".into(),
            status: TaskStatus::Ok,
            duration_ms: 0,
            output: "a;b\nc\"d".into(),
            timestamp: chrono::Local::now(),
        });
        s
    }

    #[test]
    fn test_html_escapes_user_content() {
        let html = to_html(&session());
        assert!(html.contains("&lt;bad&gt;"));
        assert!(html.contains("h&amp;1"));
        assert!(html.contains("task &lt;x&gt;"));
        assert!(!html.contains("<bad>"));
    }

    #[test]
    fn test_csv_quotes_special_fields() {
        let csv = to_csv(&session());
        assert!(csv.contains("\"a;b\nc\"\"d\""));
    }
}
