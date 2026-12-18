use serde_json::json;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const ZBX_HEADER_LEN: usize = 13;
const ZBX_MAX_RESPONSE: usize = 16 * 1024 * 1024;

/// Проверяет заголовок ZBXD и возвращает длину полезной нагрузки.
fn parse_response_header(header: &[u8]) -> Result<usize, String> {
    if header.len() < ZBX_HEADER_LEN {
        return Err("слишком короткий ответ Zabbix".into());
    }
    if &header[0..4] != b"ZBXD" {
        return Err("некорректный ответ Zabbix (нет сигнатуры ZBXD)".into());
    }
    let len = u64::from_le_bytes([
        header[5], header[6], header[7], header[8], header[9], header[10], header[11], header[12],
    ]);
    if len as usize > ZBX_MAX_RESPONSE {
        return Err(format!("слишком большой ответ Zabbix: {len} байт"));
    }
    Ok(len as usize)
}

/// Читает ровно один ответ Zabbix sender: 13-байтовый заголовок и payload
/// указанной в нём длины (без ожидания закрытия TCP-соединения).
pub fn read_response<R: Read>(stream: &mut R) -> Result<String, String> {
    let mut header = [0u8; ZBX_HEADER_LEN];
    stream
        .read_exact(&mut header)
        .map_err(|e| format!("не удалось прочитать заголовок ответа Zabbix: {e}"))?;
    let len = parse_response_header(&header)?;
    let mut payload = vec![0u8; len];
    stream
        .read_exact(&mut payload)
        .map_err(|e| format!("не удалось прочитать ответ Zabbix: {e}"))?;
    Ok(String::from_utf8_lossy(&payload).into_owned())
}

/// Отправляет метрику по протоколу Zabbix sender.
pub fn send(server: &str, port: u16, host: &str, key: &str, value: &str) -> Result<String, String> {
    let clock = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let payload = json!({
        "request": "sender data",
        "data": [{ "host": host, "key": key, "value": value }],
        "clock": clock,
    })
    .to_string();
    let mut data = b"ZBXD\x01".to_vec();
    data.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    data.extend_from_slice(payload.as_bytes());

    let addrs = (server, port)
        .to_socket_addrs()
        .map_err(|e| format!("не удалось разрешить {server}:{port}: {e}"))?;
    let mut last_err = String::from("нет доступных адресов");
    let mut stream = None;
    for addr in addrs {
        match TcpStream::connect_timeout(&addr, Duration::from_secs(3)) {
            Ok(s) => {
                stream = Some(s);
                break;
            }
            Err(e) => last_err = e.to_string(),
        }
    }
    let mut stream = stream.ok_or(last_err)?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));
    stream.write_all(&data).map_err(|e| e.to_string())?;
    read_response(&mut stream)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn test_payload_is_valid_json() {
        let payload = json!({
            "request": "sender data",
            "data": [{ "host": "h", "key": "k", "value": "v" }],
            "clock": 1,
        })
        .to_string();
        let parsed: serde_json::Value = serde_json::from_str(&payload).unwrap();
        assert_eq!(parsed["request"], "sender data");
    }

    #[test]
    fn read_response_reads_exact_payload_length() {
        let body = br#"{"response":"success","info":"processed: 1; failed: 0"}"#;
        let mut data = b"ZBXD\x01".to_vec();
        data.extend_from_slice(&(body.len() as u64).to_le_bytes());
        data.extend_from_slice(body);
        // Хвостовые байты не должны читаться (как в постоянном TCP-соединении).
        data.extend_from_slice(b"TRAILING");
        let mut cursor = Cursor::new(data);
        let resp = read_response(&mut cursor).unwrap();
        assert!(resp.contains("processed: 1"));
        let remaining = cursor.position() as usize;
        assert_eq!(remaining, ZBX_HEADER_LEN + body.len());
    }

    #[test]
    fn read_response_rejects_bad_header() {
        let mut bad = Cursor::new(b"NOPE\x01\0\0\0\0\0\0\0\0".to_vec());
        assert!(read_response(&mut bad).is_err());
        let mut short = Cursor::new(vec![0u8; 5]);
        assert!(read_response(&mut short).is_err());
    }
}
