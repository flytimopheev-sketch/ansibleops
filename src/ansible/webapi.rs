use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Генерирует криптографически стойкий bearer-токен (24 случайных байта, hex-кодировка).
pub fn generate_token() -> String {
    use rand::RngCore;
    const HEX_CHARS: &[u8; 16] = b"0123456789abcdef";
    let mut rng = rand::thread_rng();
    let mut buf = [0u8; 24];
    rng.fill_bytes(&mut buf);
    let mut hex = String::with_capacity(48);
    for &b in &buf {
        hex.push(HEX_CHARS[(b >> 4) as usize] as char);
        hex.push(HEX_CHARS[(b & 0x0F) as usize] as char);
    }
    hex
}

/// Извлекает bearer-токен из заголовка `Authorization: Bearer <token>`.
/// Схема и имя заголовка сравниваются без учёта регистра.
pub fn extract_bearer_token(req: &str) -> Option<&str> {
    for line in req.lines() {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        if !name.trim().eq_ignore_ascii_case("authorization") {
            continue;
        }
        let mut parts = value.trim().splitn(2, char::is_whitespace);
        let scheme = parts.next().unwrap_or_default();
        if !scheme.eq_ignore_ascii_case("bearer") {
            return None;
        }
        return Some(parts.next().unwrap_or_default().trim());
    }
    None
}

/// Сравнение секретов без раннего выхода (защита от timing-атак).
fn constant_time_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn history_json(history_dir: &str) -> String {
    let mut items = Vec::new();
    if let Ok(rd) = std::fs::read_dir(history_dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().and_then(|s| s.to_str()) == Some("json") {
                items.push(e.file_name().to_string_lossy().into_owned());
            }
        }
    }
    items.sort();
    serde_json::to_string(&items).unwrap_or_else(|_| "[]".to_string())
}

/// Безопасный мини-веб-сервер: только GET, bearer-токен, лог запросов.
/// По умолчанию слушает 127.0.0.1. НЕ запускайте на 0.0.0.0 без понимания рисков.
pub fn start(port: u16, bind_addr: &str, token: &str, history_dir: String) -> Result<(), String> {
    let listener = TcpListener::bind((bind_addr, port)).map_err(|e| e.to_string())?;
    let token = token.to_string();
    let log_path = if history_dir.is_empty() {
        None
    } else {
        let p = std::path::Path::new(&history_dir).join("api_access.log");
        let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&p);
        Some(p)
    };
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut s = match stream {
                Ok(s) => s,
                Err(_) => continue,
            };
            let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
            let _ = s.set_write_timeout(Some(Duration::from_secs(3)));
            let mut buf = Vec::new();
            let mut chunk = [0u8; 1024];
            // Читаем до конца заголовков (ограничение 64 КБ).
            loop {
                match s.read(&mut chunk) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        buf.extend_from_slice(&chunk[..n]);
                        if buf.len() > 65536 || buf.windows(4).any(|w| w == b"\r\n\r\n") {
                            break;
                        }
                    }
                }
            }
            let req = String::from_utf8_lossy(&buf);
            let first_line = req.lines().next().unwrap_or_default();
            let mut parts = first_line.split_whitespace();
            let method = parts.next().unwrap_or_default();
            let path = parts.next().unwrap_or_default();
            let path_only = path.split('?').next().unwrap_or(path);
            let authorized = !token.is_empty() && {
                match extract_bearer_token(&req) {
                    Some(candidate) => constant_time_eq(candidate, &token),
                    None => false,
                }
            };
            let (status, body, ctype) = if !authorized {
                (
                    401u16,
                    "{\"error\":\"unauthorized\"}".to_string(),
                    "application/json",
                )
            } else if method != "GET" {
                (
                    405,
                    "{\"error\":\"method not allowed — только GET (read-only)\"}".to_string(),
                    "application/json",
                )
            } else {
                match path_only {
                    "/" | "/api" | "/api/" => (
                        200,
                        "<html><body style='background:#1a1b26;color:#c0caf5;font-family:sans-serif'><h1>⚡ AnsibleOps Web API</h1><p>Status: <b style='color:#9ece6a'>online</b></p><p><a style='color:#7aa2f7' href='/api/history'>/api/history</a></p></body></html>".to_string(),
                        "text/html",
                    ),
                    "/api/history" => (200, history_json(&history_dir), "application/json"),
                    _ => (
                        404,
                        "{\"error\":\"not found\"}".to_string(),
                        "application/json",
                    ),
                }
            };
            if let Some(lp) = &log_path {
                if let Ok(mut lg) = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(lp)
                {
                    let ts = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    let _ = writeln!(
                        lg,
                        "{} {} {} {} -> {}",
                        ts,
                        s.peer_addr().map(|a| a.to_string()).unwrap_or_default(),
                        method,
                        path,
                        status
                    );
                }
            }
            let reason = match status {
                200 => "OK",
                401 => "Unauthorized",
                404 => "Not Found",
                405 => "Method Not Allowed",
                _ => "Internal Server Error",
            };
            let auth_header = if status == 401 {
                "WWW-Authenticate: Bearer\r\n"
            } else {
                ""
            };
            let resp = format!(
                "HTTP/1.1 {status} {reason}\r\nContent-Type: {ctype}; charset=utf-8\r\n{auth_header}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = s.write_all(resp.as_bytes());
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_token_is_hex_and_length() {
        let token = generate_token();
        assert_eq!(token.len(), 48);
        assert!(token.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn test_generate_token_is_unique() {
        assert_ne!(generate_token(), generate_token());
    }

    #[test]
    fn test_extract_bearer_token() {
        let req =
            "GET /api/history HTTP/1.1\r\nAuthorization: Bearer abc123\r\nHost: localhost\r\n";
        assert_eq!(extract_bearer_token(req), Some("abc123"));
    }

    #[test]
    fn test_extract_bearer_token_case_insensitive() {
        let req =
            "GET /api/history HTTP/1.1\r\nauthorization: bearer ABC123\r\nHost: localhost\r\n";
        assert_eq!(extract_bearer_token(req), Some("ABC123"));
    }

    #[test]
    fn test_extract_bearer_token_missing() {
        let req = "GET /api/history HTTP/1.1\r\nHost: localhost\r\n";
        assert_eq!(extract_bearer_token(req), None);
    }

    #[test]
    fn test_extract_bearer_token_wrong_scheme() {
        let req = "GET /api/history HTTP/1.1\r\nAuthorization: Basic abc123\r\nHost: localhost\r\n";
        assert_eq!(extract_bearer_token(req), None);
    }

    #[test]
    fn test_extract_bearer_token_empty_value() {
        let req = "GET /api/history HTTP/1.1\r\nAuthorization: Bearer \r\nHost: localhost\r\n";
        assert_eq!(extract_bearer_token(req), Some(""));
    }

    #[test]
    fn test_constant_time_eq() {
        assert!(constant_time_eq("abc", "abc"));
        assert!(!constant_time_eq("abc", "abd"));
        assert!(!constant_time_eq("abc", "ab"));
    }
}
