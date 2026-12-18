use crate::models::Host;
use anyhow::Result;
use std::collections::HashMap;
use std::path::Path;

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
