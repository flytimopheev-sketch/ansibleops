use crate::models::DiagResult;
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

fn tcp_ok(host: &str, port: u16) -> bool {
    let Ok(addrs) = (host, port).to_socket_addrs() else {
        return false;
    };
    addrs
        .into_iter()
        .any(|addr| TcpStream::connect_timeout(&addr, Duration::from_secs(2)).is_ok())
}

pub fn check_host(host: &str, port: u16) -> DiagResult {
    let ping_ok = std::process::Command::new("ping")
        .args(if cfg!(windows) {
            vec!["-n", "1", "-w", "1000", host]
        } else {
            vec!["-c", "1", "-W", "1", host]
        })
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    let ssh_ok = tcp_ok(host, 22);
    let port_ok = if port == 22 {
        ssh_ok
    } else {
        tcp_ok(host, port)
    };
    DiagResult {
        host: host.into(),
        ping_ok,
        ssh_ok,
        port_ok,
        port,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn test_local_port_is_open() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        assert!(tcp_ok("127.0.0.1", port));
    }

    #[test]
    fn test_unresolvable_host_is_closed() {
        assert!(!tcp_ok("invalid.invalid", 9));
    }
}
