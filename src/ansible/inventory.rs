use crate::models::Host;
use anyhow::Result;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Разбирает инвентарь Ansible: INI, YAML или JSON (включая динамический
/// JSON-формат с `_meta.hostvars`).
pub fn parse_inventory(path: &Path) -> Result<Vec<Host>> {
    let content = std::fs::read_to_string(path)?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    parse_inventory_content(&content, &ext)
}

/// Разбирает содержимое инвентаря. `ext` — расширение файла (без точки).
pub fn parse_inventory_content(content: &str, ext: &str) -> Result<Vec<Host>> {
    let ext = ext.to_ascii_lowercase();
    let looks_structured = content
        .lines()
        .find(|l| {
            let t = l.trim();
            !t.is_empty() && !t.starts_with('#') && !t.starts_with(';')
        })
        .map(|l| {
            let t = l.trim();
            t.starts_with('{') || t.starts_with("---") || t == "all:"
        })
        .unwrap_or(false);
    if matches!(ext.as_str(), "yml" | "yaml" | "json") || looks_structured {
        parse_structured_inventory(content)
    } else {
        Ok(parse_ini_inventory(content))
    }
}

/// Разбирает INI-инвентарь Ansible.
///
/// Поддерживаются группы, `[group:vars]` и `[group:children]` (их содержимое
/// не является хостами), комментарии `#`/`;` и переменные `key=value`
/// (включая значения в кавычках).
pub fn parse_ini_inventory(content: &str) -> Vec<Host> {
    let mut hosts: Vec<Host> = Vec::new();
    let mut group = "ungrouped".to_string();
    let mut skip_section = false;
    for raw_line in content.lines() {
        let line = strip_ini_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let name = line[1..line.len() - 1].trim();
            skip_section = name.ends_with(":vars") || name.ends_with(":children");
            group = name
                .split(':')
                .next()
                .unwrap_or("ungrouped")
                .trim()
                .to_string();
            if group.is_empty() {
                group = "ungrouped".into();
            }
            continue;
        }
        if skip_section {
            continue;
        }
        let tokens = split_ini_tokens(line);
        let Some(name) = tokens.first() else {
            continue;
        };
        let mut vars = HashMap::new();
        for kv in tokens.iter().skip(1) {
            if let Some((k, v)) = kv.split_once('=') {
                vars.insert(k.trim().to_string(), unquote(v.trim()).to_string());
            }
        }
        let mut vars = host_from_vars(name, &group, vars);
        if let Some(existing) = hosts.iter_mut().find(|h| h.name == vars.name) {
            existing.vars.extend(vars.vars.drain());
            if existing.ansible_host.is_none() {
                existing.ansible_host = vars.ansible_host.take();
            }
            if existing.ansible_user.is_none() {
                existing.ansible_user = vars.ansible_user.take();
            }
        } else {
            hosts.push(vars);
        }
    }
    hosts
}

/// Убирает inline-комментарий `#`/`;` вне кавычек (комментарий начинается в
/// начале строки или после пробельного символа).
fn strip_ini_comment(line: &str) -> &str {
    let mut quote: Option<char> = None;
    let mut prev_ws = true;
    for (i, c) in line.char_indices() {
        match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                }
            }
            None => {
                if c == '\'' || c == '"' {
                    quote = Some(c);
                } else if (c == '#' || c == ';') && prev_ws {
                    return &line[..i];
                }
            }
        }
        prev_ws = c.is_whitespace();
    }
    line
}

/// Разбивает строку INI на токены с учётом кавычек.
fn split_ini_tokens(line: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    for c in line.chars() {
        match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                } else {
                    current.push(c);
                }
            }
            None => {
                if c == '\'' || c == '"' {
                    quote = Some(c);
                } else if c.is_whitespace() {
                    if !current.is_empty() {
                        tokens.push(std::mem::take(&mut current));
                    }
                } else {
                    current.push(c);
                }
            }
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

fn unquote(value: &str) -> &str {
    const PAIRS: &[(char, char)] = &[('"', '"'), ('\'', '\'')];
    for (open, close) in PAIRS {
        if value.len() >= 2 && value.starts_with(*open) && value.ends_with(*close) {
            return &value[1..value.len() - 1];
        }
    }
    value
}

fn yaml_scalar_to_string(v: &serde_yaml::Value) -> String {
    match v {
        serde_yaml::Value::Null => String::new(),
        serde_yaml::Value::Bool(b) => b.to_string(),
        serde_yaml::Value::Number(n) => n.to_string(),
        serde_yaml::Value::String(s) => s.clone(),
        other => serde_yaml::to_string(other)
            .map(|s| s.trim().to_string())
            .unwrap_or_default(),
    }
}

/// Строит `Host`, вынося `ansible_host`/`ansible_user` в отдельные поля.
fn host_from_vars(name: &str, group: &str, mut vars: HashMap<String, String>) -> Host {
    let ansible_host = vars.remove("ansible_host").filter(|v| !v.is_empty());
    let ansible_user = vars.remove("ansible_user").filter(|v| !v.is_empty());
    Host {
        name: name.to_string(),
        group: group.to_string(),
        ansible_host,
        ansible_user,
        vars,
    }
}

fn parse_structured_inventory(content: &str) -> Result<Vec<Host>> {
    let root: serde_yaml::Value = serde_yaml::from_str(content)
        .map_err(|e| anyhow::anyhow!("ошибка разбора инвентаря: {e}"))?;
    let map = root
        .as_mapping()
        .ok_or_else(|| anyhow::anyhow!("инвентарь должен быть YAML/JSON-объектом"))?;

    let hostvars_meta: HashMap<String, serde_yaml::Value> = map
        .get("_meta")
        .and_then(|m| m.get("hostvars"))
        .and_then(|hv| hv.as_mapping())
        .map(|m| {
            m.iter()
                .filter_map(|(k, v)| k.as_str().map(|s| (s.to_string(), v.clone())))
                .collect()
        })
        .unwrap_or_default();

    // В динамическом JSON-инвентаре `children` — это ссылки на другие
    // группы верхнего уровня. Сначала обрабатываем корневые группы, а затем
    // оставшиеся (например, циклические ссылки).
    let mut referenced: Vec<String> = Vec::new();
    for value in map.values() {
        if let Some(children) = value.get("children").and_then(|c| c.as_sequence()) {
            for c in children {
                if let Some(name) = c.as_str() {
                    referenced.push(name.to_string());
                }
            }
        }
    }

    let mut hosts: Vec<Host> = Vec::new();
    let mut processed: Vec<String> = Vec::new();
    for pass in 0..2 {
        for (key, value) in map {
            let Some(group_name) = key.as_str() else {
                continue;
            };
            if group_name == "_meta" || processed.iter().any(|g| g == group_name) {
                continue;
            }
            if pass == 0 && referenced.iter().any(|g| g == group_name) {
                continue;
            }
            let inherited = HashMap::new();
            walk_group(
                group_name,
                value,
                &inherited,
                &hostvars_meta,
                map,
                &mut hosts,
                &mut processed,
                &mut Vec::new(),
                0,
            )?;
        }
    }
    Ok(hosts)
}

#[allow(clippy::too_many_arguments)]
fn walk_group(
    group_name: &str,
    value: &serde_yaml::Value,
    inherited_vars: &HashMap<String, String>,
    hostvars_meta: &HashMap<String, serde_yaml::Value>,
    root_groups: &serde_yaml::Mapping,
    hosts: &mut Vec<Host>,
    processed_groups: &mut Vec<String>,
    visiting: &mut Vec<String>,
    depth: usize,
) -> Result<()> {
    if depth > 32 || visiting.iter().any(|g| g == group_name) {
        return Ok(());
    }
    if processed_groups.iter().any(|g| g == group_name) {
        return Ok(());
    }
    visiting.push(group_name.to_string());
    processed_groups.push(group_name.to_string());
    let mut group_vars = inherited_vars.clone();
    let mapping = value.as_mapping();
    if let Some(m) = mapping {
        if let Some(vars) = m.get("vars").and_then(|v| v.as_mapping()) {
            for (k, v) in vars {
                if let Some(k) = k.as_str() {
                    group_vars.insert(k.to_string(), yaml_scalar_to_string(v));
                }
            }
        }
        match m.get("hosts") {
            Some(hosts_val) => {
                if let Some(hm) = hosts_val.as_mapping() {
                    for (hk, hv) in hm {
                        let Some(host_name) = hk.as_str() else {
                            continue;
                        };
                        let mut vars = group_vars.clone();
                        if let Some(vm) = hv.as_mapping() {
                            for (k, v) in vm {
                                if let Some(k) = k.as_str() {
                                    vars.insert(k.to_string(), yaml_scalar_to_string(v));
                                }
                            }
                        } else if let Some(s) = hv.as_str() {
                            vars.insert("ansible_host".into(), s.to_string());
                        }
                        if let Some(meta_vars) =
                            hostvars_meta.get(host_name).and_then(|v| v.as_mapping())
                        {
                            for (k, v) in meta_vars {
                                if let Some(k) = k.as_str() {
                                    vars.insert(k.to_string(), yaml_scalar_to_string(v));
                                }
                            }
                        }
                        upsert_host(hosts, host_name, group_name, vars);
                    }
                } else if let Some(hs) = hosts_val.as_sequence() {
                    for h in hs {
                        let Some(host_name) = h.as_str() else {
                            continue;
                        };
                        let mut vars = group_vars.clone();
                        if let Some(meta_vars) =
                            hostvars_meta.get(host_name).and_then(|v| v.as_mapping())
                        {
                            for (k, v) in meta_vars {
                                if let Some(k) = k.as_str() {
                                    vars.insert(k.to_string(), yaml_scalar_to_string(v));
                                }
                            }
                        }
                        upsert_host(hosts, host_name, group_name, vars);
                    }
                }
            }
            None if value.as_sequence().is_some() => {
                if let Some(hs) = value.as_sequence() {
                    for h in hs {
                        if let Some(host_name) = h.as_str() {
                            upsert_host(hosts, host_name, group_name, group_vars.clone());
                        }
                    }
                }
            }
            None => {}
        }
        if let Some(children) = m.get("children") {
            if let Some(children_map) = children.as_mapping() {
                for (child_name, child_val) in children_map {
                    if let Some(child_name) = child_name.as_str() {
                        walk_group(
                            child_name,
                            child_val,
                            &group_vars,
                            hostvars_meta,
                            root_groups,
                            hosts,
                            processed_groups,
                            visiting,
                            depth + 1,
                        )?;
                    }
                }
            } else if let Some(children_seq) = children.as_sequence() {
                for child in children_seq {
                    if let Some(child_name) = child.as_str() {
                        let child_val = root_groups
                            .get(serde_yaml::Value::String(child_name.to_string()))
                            .cloned()
                            .unwrap_or(serde_yaml::Value::Null);
                        walk_group(
                            child_name,
                            &child_val,
                            &group_vars,
                            hostvars_meta,
                            root_groups,
                            hosts,
                            processed_groups,
                            visiting,
                            depth + 1,
                        )?;
                    }
                }
            }
        }
    }
    visiting.pop();
    Ok(())
}

fn upsert_host(hosts: &mut Vec<Host>, name: &str, group: &str, vars: HashMap<String, String>) {
    let mut host = host_from_vars(name, group, vars);
    if let Some(existing) = hosts.iter_mut().find(|h| h.name == host.name) {
        existing.vars.extend(host.vars.drain());
        if existing.ansible_host.is_none() {
            existing.ansible_host = host.ansible_host.take();
        }
        if existing.ansible_user.is_none() {
            existing.ansible_user = host.ansible_user.take();
        }
    } else {
        hosts.push(host);
    }
}

/// Загружает хосты из файла или папки в любом поддерживаемом формате:
/// Ansible INI/YAML/JSON, CSV/TSV, SSH config, Remmina (`.remmina`) и
/// простой список хостов.
pub fn load_hosts_file(path: &Path) -> Result<Vec<Host>, String> {
    if path.is_dir() {
        return load_remmina_folder(path);
    }
    let content = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("imported");
    parse_host_content(&content, &ext, stem).map_err(|e| format!("{}: {e}", path.display()))
}

/// Загружает все `.remmina`-подключения из папки (рекурсивно).
pub fn load_remmina_folder(dir: &Path) -> Result<Vec<Host>, String> {
    if !dir.is_dir() {
        return Err(format!("{} не является папкой", dir.display()));
    }
    let mut files = Vec::new();
    collect_remmina_files(dir, &mut files, 0);
    if files.is_empty() {
        return Err(format!(
            "в папке {} не найдено файлов .remmina",
            dir.display()
        ));
    }
    files.sort();
    let mut hosts = Vec::new();
    let mut errors = Vec::new();
    for file in files {
        match std::fs::read_to_string(&file) {
            Ok(content) => {
                if let Some(host) = parse_remmina_content(&content, file_stem(&file)) {
                    upsert_host_keep_duplicates(&mut hosts, host);
                }
            }
            Err(e) => errors.push(format!("{}: {e}", file.display())),
        }
    }
    if hosts.is_empty() && !errors.is_empty() {
        return Err(errors.join("; "));
    }
    Ok(hosts)
}

fn file_stem(path: &Path) -> &str {
    path.file_stem().and_then(|s| s.to_str()).unwrap_or("host")
}

fn collect_remmina_files(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 8 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_remmina_files(&path, out, depth + 1);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("remmina"))
        {
            out.push(path);
        }
    }
}

fn upsert_host_keep_duplicates(hosts: &mut Vec<Host>, mut host: Host) {
    let base = host.name.clone();
    let mut suffix = 2usize;
    while hosts.iter().any(|h| h.name == host.name) {
        host.name = format!("{base}_{suffix}");
        suffix += 1;
    }
    hosts.push(host);
}

/// Разбирает содержимое файла с хостами. `ext` — расширение без точки,
/// `stem` — имя файла без расширения (для Remmina без поля `name`).
pub fn parse_host_content(content: &str, ext: &str, stem: &str) -> Result<Vec<Host>, String> {
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);
    let ext = ext.trim_start_matches('.').to_ascii_lowercase();
    match ext.as_str() {
        "remmina" => Ok(parse_remmina_content(content, stem).into_iter().collect()),
        "ini" => Ok(parse_ini_inventory(content)),
        "yml" | "yaml" | "json" => {
            parse_inventory_content(content, &ext).map_err(|e| e.to_string())
        }
        "csv" => Ok(parse_delimited_hosts(content, ',')),
        "tsv" => Ok(parse_delimited_hosts(content, '\t')),
        "conf" | "cfg" | "ssh" | "ssh_config" => {
            if looks_like_ssh_config(content) {
                Ok(parse_ssh_config(content))
            } else {
                Ok(parse_plain_hosts(content))
            }
        }
        _ => {
            if looks_like_remmina(content) {
                Ok(parse_remmina_content(content, stem).into_iter().collect())
            } else if looks_like_ssh_config(content) {
                Ok(parse_ssh_config(content))
            } else if content.trim_start().starts_with('{') {
                parse_inventory_content(content, "json").map_err(|e| e.to_string())
            } else if looks_like_yaml_inventory(content) {
                parse_inventory_content(content, "yaml").map_err(|e| e.to_string())
            } else if looks_like_csv(content) {
                Ok(parse_delimited_hosts(content, ','))
            } else {
                Ok(parse_plain_hosts(content))
            }
        }
    }
}

fn looks_like_remmina(content: &str) -> bool {
    let lower = content.to_ascii_lowercase();
    lower.contains("[remmina]")
        || (lower.lines().any(|l| l.trim_start().starts_with("server="))
            && lower
                .lines()
                .any(|l| l.trim_start().starts_with("protocol=")))
}

fn looks_like_yaml_inventory(content: &str) -> bool {
    content
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with('#'))
        .is_some_and(|l| l.starts_with("---") || l == "all:" || l.starts_with("all:"))
}

fn looks_like_csv(content: &str) -> bool {
    content
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with(';'))
        .is_some_and(|l| l.contains(',') && !l.contains('=') && !l.contains(':'))
}

fn ssh_directive_parts(line: &str) -> Option<(&str, &str)> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    if let Some(pos) = line.find(|c: char| c.is_whitespace() || c == '=') {
        let key = &line[..pos];
        let rest = line[pos..].trim_start_matches(|c: char| c.is_whitespace() || c == '=');
        if key.is_empty() {
            None
        } else {
            Some((key, rest))
        }
    } else {
        Some((line, ""))
    }
}

fn looks_like_ssh_config(content: &str) -> bool {
    content
        .lines()
        .filter_map(ssh_directive_parts)
        .any(|(key, _)| key.eq_ignore_ascii_case("host"))
}

fn split_host_port(raw: &str) -> (String, Option<String>) {
    let s = raw.trim();
    if let Some(rest) = s.strip_prefix('[') {
        if let Some(end) = rest.find(']') {
            let host = rest[..end].to_string();
            let port = rest[end + 1..]
                .strip_prefix(':')
                .filter(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
                .map(str::to_string);
            return (host, port);
        }
    }
    if s.matches(':').count() == 1 {
        if let Some((host, port)) = s.split_once(':') {
            if !host.is_empty() && !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()) {
                return (host.to_string(), Some(port.to_string()));
            }
        }
    }
    (s.to_string(), None)
}

struct ParsedAddress {
    host: String,
    user: Option<String>,
    port: Option<String>,
}

fn parse_address_token(token: &str) -> ParsedAddress {
    let mut s = token.trim();
    if let Some(rest) = s.strip_prefix("ssh://") {
        s = rest;
    }
    let (user, rest) = match s.rsplit_once('@') {
        Some((u, h)) if !u.is_empty() => (Some(u.to_string()), h),
        _ => (None, s),
    };
    let (host, port) = split_host_port(rest);
    ParsedAddress { host, user, port }
}

fn sanitize_imported_name(display: &str, host: &str, stem: &str) -> String {
    let clean = |s: &str| -> String {
        let mut out = String::new();
        for c in s.trim().chars() {
            if c.is_alphanumeric() || matches!(c, '.' | '_' | '-') {
                out.push(c);
            } else {
                out.push('_');
            }
        }
        out.trim_matches('_').to_string()
    };
    let candidates = [clean(display), clean(host), clean(stem)];
    candidates
        .into_iter()
        .find(|s| !s.is_empty())
        .unwrap_or_else(|| "host".to_string())
}

fn parse_remmina_content(content: &str, stem: &str) -> Option<Host> {
    let mut map: HashMap<String, String> = HashMap::new();
    for raw in content.lines() {
        let line = raw.trim();
        if line.is_empty()
            || line.starts_with('#')
            || line.starts_with(';')
            || line.starts_with('[')
        {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            let key = key.trim().to_ascii_lowercase();
            let value = value.trim().trim_matches('"').to_string();
            if !key.is_empty() {
                map.insert(key, value);
            }
        }
    }
    let server_raw = map
        .get("server")
        .or_else(|| map.get("host"))
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())?;
    let parsed = parse_address_token(server_raw);
    if parsed.host.is_empty() {
        return None;
    }
    let raw_name = map.get("name").map(|s| s.trim()).unwrap_or("");
    let display = if raw_name.is_empty() {
        parsed.host.clone()
    } else {
        raw_name.to_string()
    };
    let name = sanitize_imported_name(&display, &parsed.host, stem);
    let mut vars = HashMap::new();
    if let Some(port) = map
        .get("port")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or(parsed.port)
    {
        let _ = vars.insert("ansible_port".to_string(), port);
    }
    if let Some(proto) = map
        .get("protocol")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("ssh"))
    {
        let _ = vars.insert("remmina_protocol".to_string(), proto.to_string());
    }
    if display != name {
        let _ = vars.insert("remmina_name".to_string(), display);
    }
    if parsed.host != name {
        let _ = vars.insert("ansible_host".to_string(), parsed.host);
    }
    let user = map
        .get("username")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or(parsed.user);
    if let Some(user) = user {
        let _ = vars.insert("ansible_user".to_string(), user);
    }
    Some(host_from_vars(&name, "remmina", vars))
}

fn parse_ssh_config(content: &str) -> Vec<Host> {
    let mut entries: Vec<(Vec<String>, HashMap<String, String>)> = Vec::new();
    let mut current: Option<usize> = None;
    for raw in content.lines() {
        let Some((key, value)) = ssh_directive_parts(raw) else {
            continue;
        };
        let key_lower = key.to_ascii_lowercase();
        if key_lower == "host" {
            let aliases: Vec<String> = value
                .split_whitespace()
                .map(|p| p.trim_matches('"'))
                .filter(|p| {
                    !p.is_empty() && !p.contains('*') && !p.contains('?') && !p.starts_with('!')
                })
                .map(str::to_string)
                .collect();
            if aliases.is_empty() {
                current = None;
            } else {
                entries.push((aliases, HashMap::new()));
                current = Some(entries.len() - 1);
            }
        } else if let Some(idx) = current {
            if matches!(
                key_lower.as_str(),
                "hostname" | "user" | "port" | "identityfile"
            ) {
                let _ = entries[idx]
                    .1
                    .insert(key_lower, value.trim().trim_matches('"').to_string());
            }
        }
    }
    let mut hosts = Vec::new();
    for (aliases, opts) in entries {
        for alias in aliases {
            let mut vars = HashMap::new();
            if let Some(host) = opts
                .get("hostname")
                .map(|s| s.trim())
                .filter(|s| !s.is_empty() && *s != alias)
            {
                let _ = vars.insert("ansible_host".to_string(), host.to_string());
            }
            if let Some(user) = opts.get("user").map(|s| s.trim()).filter(|s| !s.is_empty()) {
                let _ = vars.insert("ansible_user".to_string(), user.to_string());
            }
            if let Some(port) = opts.get("port").map(|s| s.trim()).filter(|s| !s.is_empty()) {
                let _ = vars.insert("ansible_port".to_string(), port.to_string());
            }
            if let Some(key) = opts
                .get("identityfile")
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
            {
                let _ = vars.insert("ansible_ssh_private_key_file".to_string(), key.to_string());
            }
            upsert_host(&mut hosts, &alias, "ssh", vars);
        }
    }
    hosts
}

fn parse_plain_hosts(content: &str) -> Vec<Host> {
    let mut hosts = Vec::new();
    let mut group = "imported".to_string();
    let mut skip_section = false;
    for raw in content.lines() {
        let line = strip_ini_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let section = line[1..line.len() - 1].trim();
            skip_section = section.ends_with(":vars") || section.ends_with(":children");
            let base = section.split(':').next().unwrap_or("imported").trim();
            group = if base.is_empty() {
                "imported".to_string()
            } else {
                base.to_string()
            };
            continue;
        }
        if skip_section {
            continue;
        }
        let tokens = split_ini_tokens(line);
        let Some(first) = tokens.first() else {
            continue;
        };
        let parsed = parse_address_token(first);
        let name = if parsed.host.is_empty() {
            first.clone()
        } else {
            parsed.host.clone()
        };
        let mut vars = HashMap::new();
        if let Some(user) = parsed.user {
            let _ = vars.insert("ansible_user".to_string(), user);
        }
        if let Some(port) = parsed.port {
            let _ = vars.insert("ansible_port".to_string(), port);
        }
        for token in tokens.iter().skip(1) {
            if let Some((key, value)) = token.split_once('=') {
                let key = key.trim();
                if !key.is_empty() {
                    let _ = vars.insert(key.to_string(), unquote(value.trim()).to_string());
                }
            }
        }
        upsert_host(&mut hosts, &name, &group, vars);
    }
    hosts
}

fn split_delimited_line(line: &str, delim: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut chars = line.chars().peekable();
    let mut in_quotes = false;
    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    current.push('"');
                    let _ = chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                current.push(c);
            }
        } else if c == '"' {
            in_quotes = true;
        } else if c == delim {
            out.push(current.trim().to_string());
            current.clear();
        } else {
            current.push(c);
        }
    }
    out.push(current.trim().to_string());
    out
}

fn normalize_csv_header(raw: &str) -> Option<String> {
    let key = raw
        .trim()
        .trim_matches('"')
        .to_lowercase()
        .replace([' ', '-'], "_");
    match key.as_str() {
        "" => None,
        "name" | "hostname" | "host_name" | "alias" | "имя" | "алиас" => {
            Some("name".into())
        }
        "host" | "address" | "ip" | "ansible_host" | "адрес" | "хост" | "сервер" => {
            Some("host".into())
        }
        "user" | "username" | "ansible_user" | "пользователь" | "логин" => {
            Some("user".into())
        }
        "group" | "группа" => Some("group".into()),
        "port" | "ansible_port" | "порт" => Some("port".into()),
        _ => Some(key),
    }
}

fn is_known_csv_header(raw: &str) -> bool {
    matches!(
        normalize_csv_header(raw).as_deref(),
        Some("name" | "host" | "user" | "group" | "port")
    )
}

fn host_from_import_row(mut row: HashMap<String, String>) -> Option<Host> {
    let host = row.remove("host").filter(|s| !s.is_empty());
    let name = row
        .remove("name")
        .filter(|s| !s.is_empty())
        .or_else(|| host.clone())?;
    let user = row.remove("user").filter(|s| !s.is_empty());
    let group = row
        .remove("group")
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "imported".to_string());
    let port = row.remove("port").filter(|s| !s.is_empty());
    let mut vars: HashMap<String, String> = row
        .into_iter()
        .filter(|(k, v)| !k.is_empty() && !v.is_empty())
        .collect();
    if let Some(port) = port {
        let _ = vars.insert("ansible_port".to_string(), port);
    }
    if let Some(host) = host {
        if host != name {
            let _ = vars.insert("ansible_host".to_string(), host);
        }
    }
    if let Some(user) = user {
        let _ = vars.insert("ansible_user".to_string(), user);
    }
    Some(host_from_vars(&name, &group, vars))
}

fn parse_delimited_hosts(content: &str, delim: char) -> Vec<Host> {
    let mut lines = content
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with(';'));
    let Some(first) = lines.next() else {
        return Vec::new();
    };
    let first_fields = split_delimited_line(first, delim);
    let has_header = first_fields.iter().any(|f| is_known_csv_header(f));
    let mut out = Vec::new();
    if has_header {
        let headers: Vec<Option<String>> = first_fields
            .iter()
            .map(|f| normalize_csv_header(f))
            .collect();
        for line in lines {
            let fields = split_delimited_line(line, delim);
            let mut row = HashMap::new();
            for (i, header) in headers.iter().enumerate() {
                let Some(key) = header else { continue };
                let value = fields.get(i).map(|s| s.trim()).unwrap_or("");
                if !value.is_empty() {
                    let _ = row.insert(key.clone(), value.to_string());
                }
            }
            if let Some(host) = host_from_import_row(row) {
                out.push(host);
            }
        }
    } else {
        for line in std::iter::once(first).chain(lines) {
            let fields = split_delimited_line(line, delim);
            let keys = ["name", "host", "user", "group", "port"];
            let mut row = HashMap::new();
            for (i, key) in keys.iter().enumerate() {
                if let Some(value) = fields.get(i).map(|s| s.trim()).filter(|s| !s.is_empty()) {
                    let _ = row.insert((*key).to_string(), value.to_string());
                }
            }
            if let Some(host) = host_from_import_row(row) {
                out.push(host);
            }
        }
    }
    out
}

fn grouped_hosts(hosts: &[Host]) -> Vec<(String, Vec<&Host>)> {
    let mut groups: Vec<(String, Vec<&Host>)> = Vec::new();
    for host in hosts {
        let group = if host.group.trim().is_empty() {
            "ungrouped"
        } else {
            host.group.trim()
        };
        if let Some((_, list)) = groups.iter_mut().find(|(name, _)| name == group) {
            list.push(host);
        } else {
            groups.push((group.to_string(), vec![host]));
        }
    }
    groups
}

fn quote_ini(value: &str) -> String {
    let value = value.replace(['\r', '\n'], " ");
    if value.is_empty()
        || value
            .chars()
            .any(|c| c.is_whitespace() || matches!(c, '#' | ';' | '"' | '\''))
    {
        format!("\"{}\"", value.replace('"', "'"))
    } else {
        value
    }
}

fn export_ini(hosts: &[Host]) -> String {
    let mut out = String::new();
    for (group, list) in grouped_hosts(hosts) {
        if !out.is_empty() {
            out.push('\n');
        }
        out.push('[');
        out.push_str(&group);
        out.push_str("]\n");
        for host in list {
            out.push_str(&quote_ini(&host.name));
            let mut pairs: Vec<(String, String)> = Vec::new();
            if let Some(ansible_host) = host.ansible_host.as_deref().filter(|s| !s.is_empty()) {
                pairs.push(("ansible_host".into(), ansible_host.to_string()));
            }
            if let Some(ansible_user) = host.ansible_user.as_deref().filter(|s| !s.is_empty()) {
                pairs.push(("ansible_user".into(), ansible_user.to_string()));
            }
            let mut keys: Vec<&String> = host.vars.keys().collect();
            keys.sort();
            for key in keys {
                if matches!(key.as_str(), "ansible_host" | "ansible_user") {
                    continue;
                }
                if let Some(value) = host.vars.get(key).filter(|s| !s.is_empty()) {
                    pairs.push((key.clone(), value.clone()));
                }
            }
            for (key, value) in pairs {
                out.push(' ');
                out.push_str(&key);
                out.push('=');
                out.push_str(&quote_ini(&value));
            }
            out.push('\n');
        }
    }
    out
}

fn export_yaml(hosts: &[Host]) -> Result<String, String> {
    let mut root = serde_yaml::Mapping::new();
    for (group, list) in grouped_hosts(hosts) {
        let mut hosts_map = serde_yaml::Mapping::new();
        for host in list {
            let mut host_vars = serde_yaml::Mapping::new();
            if let Some(ansible_host) = host.ansible_host.as_deref().filter(|s| !s.is_empty()) {
                let _ = host_vars.insert(
                    serde_yaml::Value::String("ansible_host".into()),
                    serde_yaml::Value::String(ansible_host.to_string()),
                );
            }
            if let Some(ansible_user) = host.ansible_user.as_deref().filter(|s| !s.is_empty()) {
                let _ = host_vars.insert(
                    serde_yaml::Value::String("ansible_user".into()),
                    serde_yaml::Value::String(ansible_user.to_string()),
                );
            }
            let mut keys: Vec<&String> = host.vars.keys().collect();
            keys.sort();
            for key in keys {
                if matches!(key.as_str(), "ansible_host" | "ansible_user") {
                    continue;
                }
                if let Some(value) = host.vars.get(key) {
                    let _ = host_vars.insert(
                        serde_yaml::Value::String(key.clone()),
                        serde_yaml::Value::String(value.clone()),
                    );
                }
            }
            let _ = hosts_map.insert(
                serde_yaml::Value::String(host.name.clone()),
                serde_yaml::Value::Mapping(host_vars),
            );
        }
        let mut group_map = serde_yaml::Mapping::new();
        let _ = group_map.insert(
            serde_yaml::Value::String("hosts".into()),
            serde_yaml::Value::Mapping(hosts_map),
        );
        let _ = root.insert(
            serde_yaml::Value::String(group),
            serde_yaml::Value::Mapping(group_map),
        );
    }
    serde_yaml::to_string(&serde_yaml::Value::Mapping(root)).map_err(|e| e.to_string())
}

fn export_json(hosts: &[Host]) -> Result<String, String> {
    let mut root = serde_json::Map::new();
    let mut hostvars = serde_json::Map::new();
    for host in hosts {
        let mut hv = serde_json::Map::new();
        if let Some(ansible_host) = host.ansible_host.as_deref().filter(|s| !s.is_empty()) {
            let _ = hv.insert(
                "ansible_host".into(),
                serde_json::Value::String(ansible_host.to_string()),
            );
        }
        if let Some(ansible_user) = host.ansible_user.as_deref().filter(|s| !s.is_empty()) {
            let _ = hv.insert(
                "ansible_user".into(),
                serde_json::Value::String(ansible_user.to_string()),
            );
        }
        for (key, value) in &host.vars {
            if matches!(key.as_str(), "ansible_host" | "ansible_user") {
                continue;
            }
            let _ = hv.insert(key.clone(), serde_json::Value::String(value.clone()));
        }
        let _ = hostvars.insert(host.name.clone(), serde_json::Value::Object(hv));
    }
    let meta = serde_json::json!({ "hostvars": serde_json::Value::Object(hostvars) });
    let _ = root.insert("_meta".into(), meta);
    for (group, list) in grouped_hosts(hosts) {
        let names: Vec<serde_json::Value> = list
            .iter()
            .map(|host| serde_json::Value::String(host.name.clone()))
            .collect();
        let _ = root.insert(group, serde_json::json!({ "hosts": names }));
    }
    serde_json::to_string_pretty(&serde_json::Value::Object(root)).map_err(|e| e.to_string())
}

fn delimited_cell(value: &str, delim: char) -> String {
    if value.contains(delim) || value.contains(['"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn export_delimited(hosts: &[Host], delim: char) -> String {
    let mut out = String::new();
    out.push_str(
        &[
            "name",
            "ansible_host",
            "ansible_user",
            "group",
            "ansible_port",
        ]
        .iter()
        .map(|s| delimited_cell(s, delim))
        .collect::<Vec<_>>()
        .join(&delim.to_string()),
    );
    out.push('\n');
    for host in hosts {
        let port = host
            .vars
            .get("ansible_port")
            .map(String::as_str)
            .unwrap_or("");
        let row = [
            host.name.as_str(),
            host.ansible_host.as_deref().unwrap_or(""),
            host.ansible_user.as_deref().unwrap_or(""),
            host.group.as_str(),
            port,
        ];
        out.push_str(
            &row.iter()
                .map(|s| delimited_cell(s, delim))
                .collect::<Vec<_>>()
                .join(&delim.to_string()),
        );
        out.push('\n');
    }
    out
}

/// Экспортирует хосты в строку выбранного формата.
pub fn export_hosts_to_string(hosts: &[Host], format: &str) -> Result<String, String> {
    let format = format.trim().trim_start_matches('.').to_ascii_lowercase();
    match format.as_str() {
        "ini" | "ansible" | "txt" | "list" => Ok(export_ini(hosts)),
        "yml" | "yaml" => export_yaml(hosts),
        "json" => export_json(hosts),
        "csv" => Ok(export_delimited(hosts, ',')),
        "tsv" => Ok(export_delimited(hosts, '\t')),
        _ => Err(format!("Неподдерживаемый формат экспорта: {format}")),
    }
}

/// Экспортирует хосты в файл (формат определяется расширением).
pub fn export_hosts_to_file(hosts: &[Host], path: &Path) -> Result<(), String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("ini");
    let content = export_hosts_to_string(hosts, ext)?;
    std::fs::write(path, content).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn test_parse_inventory() {
        let f = unique_temp("inv.ini");
        std::fs::write(
            &f,
            "[web]\nweb1 ansible_host=1.2.3.4 ansible_user=admin\n\ndb1\n",
        )
        .unwrap();
        let hosts = parse_inventory(&f).unwrap();
        let _ = std::fs::remove_file(&f);
        assert_eq!(hosts.len(), 2);
        assert_eq!(hosts[0].group, "web");
        assert_eq!(hosts[0].ansible_host.as_deref(), Some("1.2.3.4"));
        assert_eq!(hosts[0].ansible_user.as_deref(), Some("admin"));
        assert_eq!(hosts[1].group, "web");
    }

    #[test]
    fn test_inventory_skips_vars_and_children_sections() {
        let content = "[web]\nweb1\n\n[all:vars]\nansible_user=root\nntp=pool.ntp.org\n\n[prod:children]\nweb\n";
        let hosts = parse_ini_inventory(content);
        assert_eq!(hosts.len(), 1);
        assert_eq!(hosts[0].name, "web1");
        assert_eq!(hosts[0].group, "web");
    }

    #[test]
    fn test_empty_inventory() {
        let content = "# only comments\n; and empty sections\n";
        let hosts = parse_ini_inventory(content);
        assert!(hosts.is_empty());
        let f = unique_temp("empty.ini");
        std::fs::write(&f, "").unwrap();
        let hosts = parse_inventory(&f).unwrap();
        let _ = std::fs::remove_file(&f);
        assert!(hosts.is_empty());
    }

    #[test]
    fn ini_handles_inline_comments_and_quoted_values() {
        let content = r#"
[web]
web1 ansible_host=10.0.0.1 # основной веб
web2 ansible_host=10.0.0.2 ansible_user=deploy note="hello # world" ; комментарий
"#;
        let hosts = parse_ini_inventory(content);
        assert_eq!(hosts.len(), 2);
        assert_eq!(hosts[0].ansible_host.as_deref(), Some("10.0.0.1"));
        assert!(!hosts[0].vars.contains_key("#"));
        assert_eq!(hosts[1].ansible_user.as_deref(), Some("deploy"));
        assert_eq!(
            hosts[1].vars.get("note").map(String::as_str),
            Some("hello # world")
        );
    }

    #[test]
    fn parses_yaml_inventory_with_children_and_vars() {
        let content = r#"
all:
  vars:
    ansible_user: deploy
  hosts:
    bastion:
      ansible_host: 192.168.1.10
  children:
    web:
      vars:
        env: prod
      hosts:
        web1:
          ansible_host: 192.168.1.11
        web2:
      children:
        web_extra:
          hosts:
            web3:
              ansible_user: root
"#;
        let hosts = parse_structured_inventory(content).unwrap();
        let names: Vec<&str> = hosts.iter().map(|h| h.name.as_str()).collect();
        assert!(names.contains(&"bastion"));
        assert!(names.contains(&"web1"));
        assert!(names.contains(&"web2"));
        assert!(names.contains(&"web3"));
        let web2 = hosts.iter().find(|h| h.name == "web2").unwrap();
        assert_eq!(web2.group, "web");
        assert_eq!(web2.ansible_user.as_deref(), Some("deploy"));
        assert_eq!(web2.vars.get("env").map(String::as_str), Some("prod"));
        let web3 = hosts.iter().find(|h| h.name == "web3").unwrap();
        assert_eq!(web3.group, "web_extra");
        assert_eq!(web3.ansible_user.as_deref(), Some("root"));
        assert_eq!(web3.vars.get("env").map(String::as_str), Some("prod"));
    }

    #[test]
    fn parses_json_dynamic_inventory() {
        let content = r#"{
            "_meta": { "hostvars": { "db1": { "ansible_host": "10.0.0.5" } } },
            "web": { "hosts": ["web1", "web2"] },
            "db": { "children": ["dbgroup"], "vars": { "role": "db" } },
            "dbgroup": { "hosts": ["db1"] }
        }"#;
        let hosts = parse_inventory_content(content, "json").unwrap();
        assert_eq!(hosts.len(), 3);
        let db1 = hosts.iter().find(|h| h.name == "db1").unwrap();
        assert_eq!(db1.ansible_host.as_deref(), Some("10.0.0.5"));
        let web1 = hosts.iter().find(|h| h.name == "web1").unwrap();
        assert_eq!(web1.group, "web");
    }

    #[test]
    fn invalid_yaml_inventory_returns_error() {
        assert!(parse_inventory_content("all: [\n  broken", "yaml").is_err());
    }

    #[test]
    fn parses_remmina_connection() {
        let content = r#"
[remmina]
name=My Server
protocol=SSH
server=10.0.0.5:2222
username=admin
password=secret
"#;
        let hosts = parse_host_content(content, "remmina", "fallback").unwrap();
        assert_eq!(hosts.len(), 1);
        let host = &hosts[0];
        assert_eq!(host.name, "My_Server");
        assert_eq!(host.group, "remmina");
        assert_eq!(host.ansible_host.as_deref(), Some("10.0.0.5"));
        assert_eq!(host.ansible_user.as_deref(), Some("admin"));
        assert_eq!(
            host.vars.get("ansible_port").map(String::as_str),
            Some("2222")
        );
        assert_eq!(
            host.vars.get("remmina_name").map(String::as_str),
            Some("My Server")
        );
        assert!(!host.vars.values().any(|v| v == "secret"));
    }

    #[test]
    fn parses_remmina_content_without_extension() {
        let content = "[remmina]\nname=web1\nserver=192.168.10.5\nusername=root\n";
        let hosts = parse_host_content(content, "txt", "connection").unwrap();
        assert_eq!(hosts.len(), 1);
        assert_eq!(hosts[0].name, "web1");
        assert_eq!(hosts[0].ansible_host.as_deref(), Some("192.168.10.5"));
    }

    #[test]
    fn parses_ssh_config_hosts_and_skips_wildcards() {
        let content = r#"
Host web1
    HostName 10.0.0.10
    User deploy
    Port 2222
    IdentityFile ~/.ssh/id_deploy

Host bastion backup?
    HostName 10.0.0.11

Host *
    User ignored
"#;
        let hosts = parse_host_content(content, "conf", "ssh_config").unwrap();
        let names: Vec<&str> = hosts.iter().map(|h| h.name.as_str()).collect();
        assert_eq!(names, vec!["web1", "bastion"]);
        let web1 = &hosts[0];
        assert_eq!(web1.group, "ssh");
        assert_eq!(web1.ansible_host.as_deref(), Some("10.0.0.10"));
        assert_eq!(web1.ansible_user.as_deref(), Some("deploy"));
        assert_eq!(
            web1.vars.get("ansible_port").map(String::as_str),
            Some("2222")
        );
        assert_eq!(
            web1.vars
                .get("ansible_ssh_private_key_file")
                .map(String::as_str),
            Some("~/.ssh/id_deploy")
        );
    }

    #[test]
    fn parses_csv_and_tsv_with_headers_and_quotes() {
        let csv = r#"
name,host,user,group,port,env
"web,1",10.0.0.1,admin,web,22,prod
db1,10.0.0.2,postgres,db,,stage
"#;
        let hosts = parse_host_content(csv, "csv", "hosts").unwrap();
        assert_eq!(hosts.len(), 2);
        assert_eq!(hosts[0].name, "web,1");
        assert_eq!(hosts[0].ansible_host.as_deref(), Some("10.0.0.1"));
        assert_eq!(hosts[0].ansible_user.as_deref(), Some("admin"));
        assert_eq!(hosts[0].group, "web");
        assert_eq!(
            hosts[0].vars.get("ansible_port").map(String::as_str),
            Some("22")
        );
        assert_eq!(hosts[0].vars.get("env").map(String::as_str), Some("prod"));

        let tsv = "name\thost\tuser\tgroup\nweb2\t10.0.0.3\troot\tprod\n";
        let hosts = parse_host_content(tsv, "tsv", "hosts").unwrap();
        assert_eq!(hosts.len(), 1);
        assert_eq!(hosts[0].name, "web2");
        assert_eq!(hosts[0].group, "prod");
    }

    #[test]
    fn parses_plain_host_list_with_groups_user_and_port() {
        let content = r#"
[prod]
admin@10.0.0.5:2222
web2
web3 ansible_host=10.0.0.7 ansible_user=deploy

[prod:vars]
ansible_user=ignored
"#;
        let hosts = parse_host_content(content, "txt", "hosts").unwrap();
        assert_eq!(hosts.len(), 3);
        assert_eq!(hosts[0].name, "10.0.0.5");
        assert_eq!(hosts[0].group, "prod");
        assert_eq!(hosts[0].ansible_user.as_deref(), Some("admin"));
        assert_eq!(
            hosts[0].vars.get("ansible_port").map(String::as_str),
            Some("2222")
        );
        assert_eq!(hosts[1].name, "web2");
        assert_eq!(hosts[2].name, "web3");
        assert_eq!(hosts[2].ansible_host.as_deref(), Some("10.0.0.7"));
        assert_eq!(hosts[2].ansible_user.as_deref(), Some("deploy"));
    }

    #[test]
    fn exports_and_reimports_hosts_in_supported_formats() {
        let hosts = vec![
            Host {
                name: "web1".into(),
                group: "web".into(),
                ansible_host: Some("10.0.0.1".into()),
                ansible_user: Some("admin".into()),
                vars: HashMap::from([
                    ("ansible_port".into(), "2222".into()),
                    ("env".into(), "prod".into()),
                ]),
            },
            Host {
                name: "db1".into(),
                group: "db".into(),
                ansible_host: Some("10.0.0.2".into()),
                ansible_user: None,
                vars: HashMap::new(),
            },
        ];

        for format in ["ini", "yml", "yaml", "json", "csv", "tsv", "txt"] {
            let content = export_hosts_to_string(&hosts, format).unwrap();
            let parsed = parse_host_content(&content, format, "export").unwrap();
            assert_eq!(parsed.len(), 2, "format {format}: {content}");
            let web1 = parsed
                .iter()
                .find(|h| h.name == "web1")
                .unwrap_or_else(|| panic!("web1 missing in {format}: {content}"));
            assert_eq!(web1.group, "web", "format {format}");
            assert_eq!(web1.ansible_host.as_deref(), Some("10.0.0.1"));
            assert_eq!(web1.ansible_user.as_deref(), Some("admin"));
            assert_eq!(
                web1.vars.get("ansible_port").map(String::as_str),
                Some("2222"),
                "format {format}"
            );
        }
    }

    #[test]
    fn export_to_file_and_load_hosts_file_detect_format() {
        let file = unique_temp("remmina.remmina");
        let content = "[remmina]\nname=Test Host\nserver=192.168.50.7\nusername=root\n";
        std::fs::write(&file, content).unwrap();
        let hosts = load_hosts_file(&file).unwrap();
        assert_eq!(hosts.len(), 1);
        assert_eq!(hosts[0].name, "Test_Host");
        assert_eq!(hosts[0].ansible_host.as_deref(), Some("192.168.50.7"));

        let out = unique_temp("export.json");
        export_hosts_to_file(&hosts, &out).unwrap();
        let loaded = load_hosts_file(&out).unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].name, "Test_Host");
        let _ = std::fs::remove_file(&file);
        let _ = std::fs::remove_file(&out);
    }

    fn unique_temp(name: &str) -> std::path::PathBuf {
        let dir = std::env::current_dir()
            .unwrap()
            .join("target/test-tmp/inventory");
        std::fs::create_dir_all(&dir).unwrap();
        dir.join(format!(
            "ansibleops_inv_test_{}_{}_{}",
            std::process::id(),
            Uuid::new_v4(),
            name
        ))
    }
}
