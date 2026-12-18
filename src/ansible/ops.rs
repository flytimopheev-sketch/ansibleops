use crate::models::{CompCheck, WfStep};

/// Белый список безопасных символов для аргументов shell-команд.
/// Запрещает `; & | ` $ ( ) { } < > \n \r и другие управляющие символы.
pub fn sanitize_shell_arg(input: &str) -> String {
    input
        .chars()
        .filter(|c| {
            c.is_ascii_alphanumeric()
                || matches!(c, '-' | '_' | '.' | '/' | ' ' | ':' | '@' | ',' | '=' | '+')
        })
        .collect()
}

/// Строгий вариант для имени службы/пакета: только первый токен и никаких
/// пробелов. Нужен там, где значение подставляется в одну shell-команду.
pub fn sanitize_token(input: &str) -> String {
    input
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':' | '@'))
        .collect()
}

/// Экранирует произвольную строку для подстановки в POSIX shell.
pub fn shell_quote(input: &str) -> String {
    format!("'{}'", input.replace('\'', "'\\''"))
}

/// Проверяет поле хостов/групп перед запуском ad-hoc команды.
pub fn validate_hosts_input(hosts: &str) -> Result<(), String> {
    let t = hosts.trim();
    if t.is_empty() {
        return Err("Укажите хосты или группу".into());
    }
    if t.starts_with('-') || t.chars().any(|c| c.is_control()) {
        return Err("Недопустимое значение хостов".into());
    }
    if t.len() > 512 {
        return Err("Список хостов слишком длинный".into());
    }
    Ok(())
}

/// Проверяет шаги workflow перед запуском.
pub fn validate_workflow(hosts: &str, steps: &[WfStep]) -> Result<(), String> {
    validate_hosts_input(hosts)?;
    if steps.is_empty() {
        return Err("Добавьте хотя бы один шаг workflow".into());
    }
    for (i, s) in steps.iter().enumerate() {
        match s.kind.as_str() {
            "restart" | "check" => {
                if sanitize_token(&s.param).is_empty() {
                    return Err(format!("Шаг {}: укажите имя службы", i + 1));
                }
            }
            "custom" if s.param.trim().is_empty() => {
                return Err(format!("Шаг {}: укажите команду", i + 1));
            }
            _ => {}
        }
    }
    Ok(())
}

/// Проверяет, что для шаблона операции домена заполнены нужные параметры.
pub fn validate_domain_op(template: &str, name: &str, extra: &str) -> Result<(), String> {
    if template.contains("{n}") && sanitize_shell_arg(name).trim().is_empty() {
        return Err("Укажите имя пользователя/машины".into());
    }
    if template.contains("{e}") && sanitize_shell_arg(extra).trim().is_empty() {
        return Err("Укажите домен/группу".into());
    }
    Ok(())
}

/// Проверяет список compliance-проверок перед запуском.
pub fn validate_compliance(hosts: &str, checks: &[CompCheck]) -> Result<(), String> {
    validate_hosts_input(hosts)?;
    if checks.is_empty() {
        return Err("Добавьте хотя бы одну проверку".into());
    }
    for (i, c) in checks.iter().enumerate() {
        let name = c.name.trim();
        if name.is_empty() {
            return Err(format!("Проверка {}: укажите имя или путь", i + 1));
        }
        match c.kind.as_str() {
            "service" | "package" => {
                if sanitize_token(name).is_empty() {
                    return Err(format!("Проверка {}: недопустимое имя", i + 1));
                }
            }
            "port" => {
                crate::validation::validate_port(name)
                    .map_err(|e| format!("Проверка {}: {e}", i + 1))?;
            }
            "file" => {
                if sanitize_shell_arg(name).trim().is_empty() {
                    return Err(format!("Проверка {}: недопустимый путь", i + 1));
                }
            }
            other => {
                return Err(format!("Проверка {}: неизвестный тип '{other}'", i + 1));
            }
        }
    }
    Ok(())
}

/// Извлекает полезный вывод из stdout ad-hoc `ansible` (после заголовка
/// `host | CHANGED | rc=0 >>`), либо возвращает исходный текст, если заголовка
/// нет (например, при запуске не через Ansible).
pub fn parse_shell_output(stdout: &str) -> String {
    let mut out_lines: Vec<String> = Vec::new();
    let mut saw_header = false;
    let mut capturing = false;
    for line in stdout.lines() {
        if let Some(rest) = adhoc_header_payload(line) {
            saw_header = true;
            capturing = true;
            if !rest.is_empty() {
                out_lines.push(rest.to_string());
            }
            continue;
        }
        if capturing {
            out_lines.push(line.to_string());
        }
    }
    if !saw_header {
        return stdout.trim().to_string();
    }
    out_lines.join("\n").trim().to_string()
}

/// Если строка — заголовок результата ad-hoc Ansible, возвращает текст после
/// `>>` / `=>`.
fn adhoc_header_payload(line: &str) -> Option<&str> {
    let (prefix, rest) = if let Some(pos) = line.find(">>") {
        (&line[..pos], &line[pos + 2..])
    } else {
        let pos = line.find("=>")?;
        (&line[..pos], &line[pos + 2..])
    };
    let prefix = prefix.trim_end();
    let mut parts = prefix.split(" | ");
    let host = parts.next()?.trim();
    if host.is_empty() {
        return None;
    }
    let status = parts.next()?.trim();
    if !matches!(
        status,
        "SUCCESS" | "CHANGED" | "FAILED" | "UNREACHABLE" | "SKIPPED"
    ) {
        return None;
    }
    Some(rest.trim_start())
}

#[derive(Clone, Copy, PartialEq)]
pub enum Safety {
    Safe,
    Confirm,
    Danger,
}

pub struct OpsItem {
    pub name: &'static str,
    pub module: &'static str,
    pub args: &'static str,
    pub safety: Safety,
    #[allow(dead_code)]
    pub need_param: bool,
}

pub fn ops_catalog() -> Vec<OpsItem> {
    vec![
        OpsItem { name: "Проверка места на диске", module: "shell", args: "df -h", safety: Safety::Safe, need_param: false },
        OpsItem { name: "IP / hostname / версия ОС", module: "shell", args: "hostname; hostname -I; cat /etc/os-release | head -3", safety: Safety::Safe, need_param: false },
        OpsItem { name: "Память и нагрузка", module: "shell", args: "free -h; uptime", safety: Safety::Safe, need_param: false },
        OpsItem { name: "Журналы journalctl (50 строк)", module: "shell", args: "journalctl -n 50 --no-pager", safety: Safety::Safe, need_param: false },
        OpsItem { name: "Проверка сертификатов", module: "shell", args: "for c in /etc/ssl/certs/*.pem; do openssl x509 -enddate -noout -in $c 2>/dev/null; done", safety: Safety::Safe, need_param: false },
        OpsItem { name: "Очистка временных файлов", module: "shell", args: "rm -rf /tmp/* /var/tmp/*", safety: Safety::Confirm, need_param: false },
        OpsItem { name: "Обновление пакетов", module: "shell", args: "dnf update -y", safety: Safety::Confirm, need_param: false },
        OpsItem { name: "Перезапуск службы", module: "shell", args: "systemctl restart {p}", safety: Safety::Confirm, need_param: true },
        OpsItem { name: "Остановка службы", module: "shell", args: "systemctl stop {p}", safety: Safety::Confirm, need_param: true },
        OpsItem { name: "Добавить пользователя", module: "shell", args: "useradd -m {p}", safety: Safety::Confirm, need_param: true },
        OpsItem { name: "Изменить SSH-ключ пользователя", module: "shell", args: "echo '{p}' >> /root/.ssh/authorized_keys", safety: Safety::Confirm, need_param: true },
        OpsItem { name: "Перезагрузка хоста", module: "shell", args: "reboot", safety: Safety::Danger, need_param: false },
        OpsItem { name: "Произвольная команда", module: "shell", args: "{p}", safety: Safety::Danger, need_param: true },
    ]
}

pub fn domain_catalog() -> Vec<(&'static str, &'static str, bool, bool)> {
    vec![
        (
            "Просмотр пользователей домена",
            "ipa user-find 2>/dev/null || wbinfo -u",
            false,
            false,
        ),
        (
            "Просмотр групп домена",
            "ipa group-find 2>/dev/null || wbinfo -g",
            false,
            false,
        ),
        (
            "Просмотр компьютеров домена",
            "ipa host-find 2>/dev/null || echo standalone",
            false,
            false,
        ),
        (
            "Создать пользователя",
            "ipa user-add {n} --first=Ops --last=User 2>/dev/null || useradd {n}",
            true,
            false,
        ),
        (
            "Массово отключить учётки",
            "for u in $(echo {n}); do usermod -L $u; done",
            true,
            false,
        ),
        (
            "Массово включить учётки",
            "for u in $(echo {n}); do usermod -U $u; done",
            true,
            false,
        ),
        ("Сброс пароля пользователя", "passwd {n}", true, false),
        (
            "Снять блокировку учётки",
            "faillock --user {n} --reset 2>/dev/null || pam_tally2 --user={n} --reset",
            true,
            false,
        ),
        (
            "Ввести машину в домен",
            "realm join {e} 2>/dev/null || net ads join -S {e}",
            false,
            true,
        ),
        (
            "Вывести машину из домена",
            "realm leave 2>/dev/null || net ads leave",
            false,
            false,
        ),
        (
            "Последнее подключение компьютера",
            "lastlog -u {n} 2>/dev/null || last -n 5",
            true,
            false,
        ),
        (
            "Назначить группу компьютерам",
            "ipa group-add-member {e} --hosts={n} 2>/dev/null || echo group-assign",
            true,
            true,
        ),
        (
            "Действие для подразделения (OU)",
            "ipa host-find --hostname={n} 2>/dev/null || echo ou-action",
            true,
            true,
        ),
    ]
}

pub fn comp_audit_cmd(c: &CompCheck) -> String {
    let name = sanitize_shell_arg(&c.name);
    match c.kind.as_str() {
        "service" => format!("systemctl is-active {}", sanitize_token(&name)),
        "package" => format!("rpm -q {}", sanitize_token(&name)),
        "port" => format!(
            "ss -ltn | awk '{{print $4}}' | grep -Eq ':{}[[:space:]]*$' && echo OPEN || echo CLOSED",
            sanitize_token(&name)
        ),
        _ => format!("test -e '{}' && echo EXISTS || echo MISSING", name),
    }
}

pub fn comp_expected(c: &CompCheck) -> String {
    match c.kind.as_str() {
        "service" => "active".into(),
        "package" => "установлен".into(),
        "port" => "OPEN".into(),
        _ => "EXISTS".into(),
    }
}

pub fn comp_fix(c: &CompCheck) -> String {
    let name = sanitize_shell_arg(&c.name);
    match c.kind.as_str() {
        "service" => format!("systemctl enable --now {}", sanitize_token(&name)),
        "package" => format!("dnf install -y {}", sanitize_token(&name)),
        "port" => format!(
            "firewall-cmd --add-port={}/tcp --permanent && firewall-cmd --reload",
            sanitize_token(&name)
        ),
        _ => format!("touch '{}'", name),
    }
}

pub fn comp_ok(c: &CompCheck, success: bool, out: &str) -> bool {
    let payload = parse_shell_output(out);
    let lines: Vec<&str> = payload
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    match c.kind.as_str() {
        // `systemctl is-active` возвращает "active", "inactive", "failed"...
        // Важно не путать "active" с "inactive".
        "service" => {
            !lines.is_empty() && lines.iter().all(|l| matches!(*l, "active" | "reloading"))
        }
        "package" => {
            success
                && !payload.trim().is_empty()
                && !payload.contains("not installed")
                && !payload.contains("No match")
        }
        "port" => !lines.is_empty() && lines.iter().all(|l| *l == "OPEN"),
        // Файл: MISSING не является успехом, даже если shell вернул rc=0.
        _ => !lines.is_empty() && lines.iter().all(|l| *l == "EXISTS"),
    }
}

pub struct ProfileDef {
    pub name: &'static str,
    pub desc: &'static str,
    pub packages: &'static [&'static str],
    pub services: &'static [&'static str],
    pub hardening: bool,
}

pub fn profiles() -> Vec<ProfileDef> {
    vec![
        ProfileDef {
            name: "Базовая рабочая станция",
            desc: "Минимум для работы: офис, браузер, утилиты",
            packages: &["firefox", "libreoffice", "unzip", "htop"],
            services: &["sshd", "NetworkManager"],
            hardening: false,
        },
        ProfileDef {
            name: "Сервер приложений",
            desc: "Java/Python-стеки, nginx",
            packages: &["nginx", "java-17-openjdk", "python3"],
            services: &["nginx", "sshd"],
            hardening: true,
        },
        ProfileDef {
            name: "Файловый сервер",
            desc: "Samba/NFS + резервное копирование",
            packages: &["samba", "nfs-utils", "rsync"],
            services: &["smb", "nfs-server", "sshd"],
            hardening: true,
        },
        ProfileDef {
            name: "АРМ администратора",
            desc: "Инструменты администрирования",
            packages: &["ansible-core", "git", "tmux", "nmap", "wireshark-cli"],
            services: &["sshd"],
            hardening: true,
        },
        ProfileDef {
            name: "Безопасный профиль",
            desc: "Hardening: firewall, audit, минимум пакетов",
            packages: &["audit", "firewalld", "selinux-policy-targeted"],
            services: &["firewalld", "auditd", "sshd"],
            hardening: true,
        },
        ProfileDef {
            name: "Профиль разработчика",
            desc: "GCC, Rust, Docker",
            packages: &["gcc", "cargo", "docker", "git", "code"],
            services: &["docker", "sshd"],
            hardening: false,
        },
        ProfileDef {
            name: "Профиль терминального сервера",
            desc: "RDP/VNC для удалённых сессий",
            packages: &["xrdp", "tigervnc-server"],
            services: &["xrdp", "sshd"],
            hardening: true,
        },
    ]
}

/// Генерирует playbook профиля с подстановкой целевых хостов (пусто = all).
pub fn profile_yaml_for_hosts(p: &ProfileDef, hosts: &str) -> String {
    let yaml = profile_yaml(p);
    let target = hosts.trim();
    if target.is_empty() || target == "all" {
        yaml
    } else {
        yaml.replace("hosts: all", &format!("hosts: {target}"))
    }
}

pub fn profile_yaml(p: &ProfileDef) -> String {
    let mut y = String::from("---\n- name: Профиль: ");
    y.push_str(&format!(
        "{}\n  hosts: all\n  become: yes\n  tasks:\n",
        p.name
    ));
    for pkg in p.packages {
        y.push_str(&format!(
            "    - name: Пакет {}\n      dnf:\n        name: {}\n        state: present\n",
            pkg, pkg
        ));
    }
    for svc in p.services {
        y.push_str(&format!("    - name: Служба {}\n      service:\n        name: {}\n        state: started\n        enabled: yes\n", svc, svc));
    }
    if p.hardening {
        y.push_str("    - name: Firewall включён\n      service:\n        name: firewalld\n        state: started\n        enabled: yes\n");
        y.push_str("    - name: Запрет root-логина\n      lineinfile:\n        path: /etc/ssh/sshd_config\n        regexp: '^PermitRootLogin'\n        line: 'PermitRootLogin no'\n");
    }
    y
}

pub fn step_command(kind: &str, param: &str) -> (&'static str, String) {
    match kind {
        "ping" => ("ping", String::new()),
        "backup" => (
            "shell",
            "tar czf /root/cfg-backup-$(date +%F-%H%M).tar.gz /etc".into(),
        ),
        "update" => ("shell", "dnf update -y".into()),
        "restart" => (
            "shell",
            format!("systemctl restart {}", sanitize_token(param)),
        ),
        "check" => (
            "shell",
            format!("systemctl is-active {}", sanitize_token(param)),
        ),
        "report" => ("shell", "hostname; uptime; df -h /; free -h".into()),
        _ => ("shell", param.to_string()),
    }
}

pub fn step_label(kind: &str) -> &'static str {
    match kind {
        "ping" => "Проверить доступность",
        "backup" => "Резервная копия /etc",
        "update" => "Обновить пакеты",
        "restart" => "Перезапустить службу",
        "check" => "Проверить службу",
        "report" => "Собрать отчёт",
        _ => "Произвольная команда",
    }
}

pub fn wf_default() -> Vec<WfStep> {
    vec![
        WfStep {
            kind: "ping".into(),
            param: "".into(),
            retries: 1,
            stop_on_fail: true,
            confirm: false,
        },
        WfStep {
            kind: "backup".into(),
            param: "".into(),
            retries: 1,
            stop_on_fail: true,
            confirm: false,
        },
        WfStep {
            kind: "update".into(),
            param: "".into(),
            retries: 2,
            stop_on_fail: true,
            confirm: true,
        },
        WfStep {
            kind: "restart".into(),
            param: "sshd".into(),
            retries: 1,
            stop_on_fail: false,
            confirm: false,
        },
        WfStep {
            kind: "check".into(),
            param: "sshd".into(),
            retries: 2,
            stop_on_fail: true,
            confirm: false,
        },
        WfStep {
            kind: "report".into(),
            param: "".into(),
            retries: 1,
            stop_on_fail: false,
            confirm: false,
        },
    ]
}

/// Оценивает правило заполнения диска по выводу команды.
pub fn eval_disk_rule(param: &str, raw_output: &str) -> Option<String> {
    let payload = parse_shell_output(raw_output);
    let digits: String = payload.chars().filter(|c| c.is_ascii_digit()).collect();
    let n: u32 = digits.parse().ok()?;
    let th: u32 = param.trim().parse().unwrap_or(90);
    if n >= th {
        Some(format!("Диск заполнен на {}% (порог {}%)", n, th))
    } else {
        None
    }
}

/// Оценивает правило активности службы по выводу `systemctl is-active`.
pub fn eval_service_rule(param: &str, raw_output: &str) -> Option<String> {
    let token = sanitize_token(param);
    if token.is_empty() {
        return None;
    }
    let payload = parse_shell_output(raw_output);
    let lines: Vec<&str> = payload
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let is_active = !lines.is_empty() && lines.iter().all(|l| matches!(*l, "active" | "reloading"));
    if is_active {
        None
    } else {
        Some(format!("Служба '{token}' не активна"))
    }
}

// === EVENT-ПРАВИЛА ===
pub fn check_rule(kind: &str, param: &str, hosts: &str, inventory: &str) -> Option<String> {
    let run = |cmd: &str| -> Option<String> {
        let o = std::process::Command::new("ansible")
            .arg(hosts)
            .arg("-i")
            .arg(inventory)
            .arg("-m")
            .arg("shell")
            .arg("-a")
            .arg(cmd)
            .stdin(std::process::Stdio::null())
            .output()
            .ok()?;
        Some(String::from_utf8_lossy(&o.stdout).into_owned())
    };
    match kind {
        "disk" => {
            let raw = run("df / --output=pcent | tail -1 | tr -dc 0-9")?;
            eval_disk_rule(param, &raw)
        }
        "service" => {
            let safe_param = sanitize_token(param);
            if safe_param.is_empty() {
                return None;
            }
            let raw = run(&format!("systemctl is-active {safe_param}"))?;
            eval_service_rule(param, &raw)
        }
        "host" => {
            let r = crate::ansible::diagnostics::check_host(hosts, 22);
            if !r.ping_ok {
                Some(format!("Хост '{}' недоступен", hosts))
            } else {
                None
            }
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_shell_arg_removes_dangerous_chars() {
        let input = "sshd; rm -rf /";
        let output = sanitize_shell_arg(input);
        assert!(!output.contains(';'));
        assert!(!output.contains('&'));
        assert!(!output.contains('|'));
        assert!(!output.contains('$'));
        assert!(!output.contains('('));
        assert!(!output.contains(')'));
        assert!(!output.contains('{'));
        assert!(!output.contains('}'));
        assert!(!output.contains('<'));
        assert!(!output.contains('>'));
        assert!(!output.contains('\n'));
        assert!(!output.contains('\r'));
        assert!(!output.contains('`'));
    }

    #[test]
    fn test_sanitize_shell_arg_keeps_safe_chars() {
        let input = "sshd.service";
        let output = sanitize_shell_arg(input);
        assert_eq!(output, "sshd.service");
    }

    #[test]
    fn test_sanitize_shell_arg_keeps_spaces_and_slashes() {
        let input = "/usr/bin/systemctl restart sshd";
        let output = sanitize_shell_arg(input);
        assert_eq!(output, "/usr/bin/systemctl restart sshd");
    }

    #[test]
    fn test_sanitize_shell_arg_empty() {
        assert_eq!(sanitize_shell_arg(""), "");
    }

    #[test]
    fn test_sanitize_token_stops_at_injection() {
        assert_eq!(sanitize_token("sshd; reboot"), "sshd");
        assert_eq!(sanitize_token("sshd.service"), "sshd.service");
        assert_eq!(sanitize_token(""), "");
    }

    #[test]
    fn test_shell_quote_escapes_single_quotes() {
        assert_eq!(shell_quote("/etc/passwd"), "'/etc/passwd'");
        assert_eq!(shell_quote("a'b"), "'a'\\''b'");
    }

    #[test]
    fn parse_shell_output_skips_ansible_header() {
        let out = "web1 | CHANGED | rc=0 >>\nactive\n";
        assert_eq!(parse_shell_output(out), "active");
        let out = "web1 | CHANGED | rc=0 >> OPEN\n";
        assert_eq!(parse_shell_output(out), "OPEN");
        let out = "web1 | SUCCESS => {\n  \"changed\": false\n}\n";
        assert_eq!(parse_shell_output(out), "{\n  \"changed\": false\n}");
        assert_eq!(parse_shell_output("plain output"), "plain output");
    }

    #[test]
    fn comp_ok_service_does_not_match_inactive() {
        let c = CompCheck {
            kind: "service".into(),
            name: "sshd".into(),
        };
        assert!(comp_ok(&c, true, "active"));
        assert!(comp_ok(&c, false, "web1 | CHANGED | rc=0 >>\nactive\n"));
        assert!(!comp_ok(&c, false, "inactive"));
        assert!(!comp_ok(&c, true, "inactive"));
        assert!(!comp_ok(&c, true, ""));
    }

    #[test]
    fn comp_ok_file_requires_exists() {
        let c = CompCheck {
            kind: "file".into(),
            name: "/etc/hosts".into(),
        };
        assert!(comp_ok(&c, true, "EXISTS"));
        assert!(!comp_ok(&c, true, "MISSING"));
        assert!(!comp_ok(&c, false, "web1 | CHANGED | rc=0 >>\nMISSING\n"));
    }

    #[test]
    fn comp_ok_package_and_port() {
        let pkg = CompCheck {
            kind: "package".into(),
            name: "nginx".into(),
        };
        assert!(comp_ok(&pkg, true, "nginx-1.24.0.x86_64"));
        assert!(!comp_ok(&pkg, false, "package nginx is not installed"));
        assert!(!comp_ok(&pkg, false, ""));
        let port = CompCheck {
            kind: "port".into(),
            name: "80".into(),
        };
        assert!(comp_ok(&port, true, "OPEN"));
        assert!(!comp_ok(&port, true, "CLOSED"));
    }

    #[test]
    fn eval_disk_rule_parses_payload_and_threshold() {
        let raw = "web1 | CHANGED | rc=0 >>\n95\n";
        assert_eq!(
            eval_disk_rule("90", raw).as_deref(),
            Some("Диск заполнен на 95% (порог 90%)")
        );
        assert!(eval_disk_rule("90", "web1 | CHANGED | rc=0 >>\n40\n").is_none());
        assert!(eval_disk_rule("90", "web1 | UNREACHABLE | rc=255 >>").is_none());
    }

    #[test]
    fn eval_service_rule_handles_inactive() {
        let inactive = "web1 | CHANGED | rc=0 >>\ninactive\n";
        let active = "web1 | CHANGED | rc=0 >>\nactive\n";
        assert!(eval_service_rule("sshd", active).is_none());
        assert!(eval_service_rule("sshd", inactive)
            .unwrap()
            .contains("не активна"));
        assert!(eval_service_rule("", active).is_none());
    }

    #[test]
    fn validators_reject_empty_or_invalid_inputs() {
        assert!(validate_hosts_input("").is_err());
        assert!(validate_hosts_input("all").is_ok());
        assert!(validate_hosts_input("-bad").is_err());
        assert!(validate_workflow("all", &[]).is_err());
        let steps = vec![WfStep {
            kind: "restart".into(),
            param: " ;; ".into(),
            retries: 1,
            stop_on_fail: true,
            confirm: false,
        }];
        assert!(validate_workflow("all", &steps).is_err());
        assert!(validate_domain_op("passwd {n}", " ", "").is_err());
        assert!(validate_domain_op("realm join {e}", "", "").is_err());
        assert!(validate_domain_op("df -h", "", "").is_ok());
        let checks = vec![CompCheck {
            kind: "port".into(),
            name: "notaport".into(),
        }];
        assert!(validate_compliance("all", &checks).is_err());
        let checks = vec![CompCheck {
            kind: "service".into(),
            name: "sshd".into(),
        }];
        assert!(validate_compliance("all", &checks).is_ok());
        assert!(validate_compliance("", &checks).is_err());
    }
}
