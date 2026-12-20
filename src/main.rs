//! AnsibleOps — точка входа десктопного приложения.
//!
//! Поддерживает современный CLI:
//! ```text
//! ansibleops [--theme <name|index>] [--mock] [--config <path>] [--help] [--version]
//! ```
//!
//! GUI запускается без аргументов. Флаги `--mock` и `--config` проксируются
//! в переменные окружения `ANSIBLEOPS_MOCK` / `ANSIBLEOPS_CONFIG`, которые
//! уже читает библиотека.

use ansibleops::app::AnsibleApp;
use ansibleops::theme;
use std::process::ExitCode;

const HELP: &str = "\
AnsibleOps — desktop control center for Ansible & Terraform

USAGE:
    ansibleops [OPTIONS]

OPTIONS:
    --theme <NAME|INDEX>   Тема оформления: Graphite, Violet, Lavender, Sand,
                           Midnight, Tokyo Night или индекс 0..5
    --mock                 Демо-режим: фиктивный вывод, если ansible-playbook
                           не найден (эквивалент ANSIBLEOPS_MOCK=1)
    --config <PATH>        Путь к config.json (эквивалент ANSIBLEOPS_CONFIG)
    --inventory <PATH>     Инвентарь по умолчанию (сохраняется в конфиг)
    --playbook <PATH>      Playbook по умолчанию (сохраняется в конфиг)
    -h, --help             Показать справку
    -V, --version          Показать версию

ENV:
    ANSIBLEOPS_MOCK=1      Демо-режим без ansible-playbook
    ANSIBLEOPS_CONFIG=...  Путь к конфигурации

EXAMPLES:
    ansibleops
    ansibleops --theme \"Tokyo Night\"
    ansibleops --theme 4 --mock
    ansibleops --config ~/.config/ansibleops/config.json
";

#[derive(Debug, Default)]
struct Cli {
    theme: Option<usize>,
    mock: bool,
    config: Option<String>,
    inventory: Option<String>,
    playbook: Option<String>,
    help: bool,
    version: bool,
}

fn parse_cli(args: impl IntoIterator<Item = String>) -> Result<Cli, String> {
    let mut cli = Cli::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => cli.help = true,
            "-V" | "--version" => cli.version = true,
            "--mock" => cli.mock = true,
            _ => {
                let (flag, inline) = match arg.split_once('=') {
                    Some((flag, value)) => (flag, Some(value)),
                    None => (arg.as_str(), None),
                };
                if !matches!(flag, "--theme" | "--config" | "--inventory" | "--playbook") {
                    return Err(format!("Неизвестный аргумент: {arg}"));
                }
                let value = match inline {
                    Some(value) => Some(value.to_owned()),
                    None => args.next().filter(|value| !value.starts_with('-')),
                }
                .filter(|value| !value.is_empty())
                .ok_or_else(|| format!("{flag} требует значение"))?;
                match flag {
                    "--theme" => cli.theme = Some(parse_theme(&value)?),
                    "--config" => cli.config = Some(value),
                    "--inventory" => cli.inventory = Some(value),
                    "--playbook" => cli.playbook = Some(value),
                    _ => unreachable!(),
                }
            }
        }
    }
    Ok(cli)
}

fn parse_theme(value: &str) -> Result<usize, String> {
    let trimmed = value.trim();
    if let Ok(idx) = trimmed.parse::<usize>() {
        if idx < theme::THEME_COUNT {
            return Ok(idx);
        }
        return Err(format!(
            "Индекс темы {idx} вне диапазона 0..{}",
            theme::THEME_COUNT - 1
        ));
    }
    theme::theme_index_by_name(trimmed).ok_or_else(|| {
        format!(
            "Неизвестная тема «{value}». Доступны: {}",
            theme::THEME_NAMES.join(", ")
        )
    })
}

fn apply_cli_env(cli: &Cli) {
    if cli.mock {
        std::env::set_var("ANSIBLEOPS_MOCK", "1");
    }
    if let Some(config) = &cli.config {
        std::env::set_var("ANSIBLEOPS_CONFIG", config);
    }
    // --inventory / --playbook сохраняются в конфиг при первом запуске
    // через ANSIBLEOPS_* переменные, чтобы не менять сигнатуру AnsibleApp.
    if let Some(inventory) = &cli.inventory {
        std::env::set_var("ANSIBLEOPS_INVENTORY", inventory);
    }
    if let Some(playbook) = &cli.playbook {
        std::env::set_var("ANSIBLEOPS_PLAYBOOK", playbook);
    }
}

fn main() -> ExitCode {
    let cli = match parse_cli(std::env::args().skip(1)) {
        Ok(cli) => cli,
        Err(e) => {
            eprintln!("{e}\nИспользуйте --help для справки.");
            return ExitCode::from(2);
        }
    };

    if cli.help {
        print!("{HELP}");
        return ExitCode::SUCCESS;
    }
    if cli.version {
        println!("{} {}", theme::APP_NAME, theme::APP_VERSION);
        return ExitCode::SUCCESS;
    }

    apply_cli_env(&cli);
    let initial_theme = cli.theme;

    let rt = tokio::runtime::Runtime::new().unwrap_or_else(|e| {
        eprintln!("Не удалось создать runtime Tokio: {e}");
        std::process::exit(1);
    });
    let _guard = rt.enter();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([1100.0, 700.0])
            .with_title(format!("{} v{}", theme::APP_NAME, theme::APP_VERSION)),
        ..Default::default()
    };

    match eframe::run_native(
        theme::APP_NAME,
        options,
        Box::new(move |cc| {
            let mut fonts = egui::FontDefinitions::default();
            let candidates = [
                "C:\\Windows\\Fonts\\seguiemj.ttf",
                "C:\\Windows\\Fonts\\SegoeUIEmoji.ttf",
                "/usr/share/fonts/google-noto-emoji/NotoColorEmoji.ttf",
                "/usr/share/fonts/noto-cjk/NotoColorEmoji.ttf",
                "/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf",
                "/usr/share/fonts/noto/NotoColorEmoji.ttf",
            ];
            for path in candidates {
                if let Ok(data) = std::fs::read(path) {
                    fonts
                        .font_data
                        .insert("emoji".to_owned(), egui::FontData::from_owned(data));
                    fonts
                        .families
                        .entry(egui::FontFamily::Proportional)
                        .or_default()
                        .push("emoji".to_owned());
                    break;
                }
            }
            cc.egui_ctx.set_fonts(fonts);
            Ok(Box::new(AnsibleApp::with_initial_theme(cc, initial_theme)))
        }),
    ) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("AnsibleOps: ошибка запуска GUI: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_accepts_paths_and_rejects_missing_values() {
        let parse = |args: &[&str]| parse_cli(args.iter().copied().map(str::to_owned));
        let cli = parse(&["--theme=Tokyo Night", "--inventory", "my hosts.ini", "--mock"])
            .unwrap();
        assert_eq!(cli.theme, Some(5));
        assert_eq!(cli.inventory.as_deref(), Some("my hosts.ini"));
        assert!(cli.mock);
        assert!(parse(&["--config", "--mock"]).is_err());
        assert!(parse(&["--playbook="]).is_err());
        assert!(parse(&["--unknown"]).is_err());
    }

    #[test]
    fn parse_theme_accepts_names_and_indexes() {
        assert_eq!(parse_theme("0").unwrap(), 0);
        assert_eq!(parse_theme("Graphite").unwrap(), 0);
        assert_eq!(parse_theme("midnight").unwrap(), 4);
        assert_eq!(parse_theme("Tokyo Night").unwrap(), 5);
        assert!(parse_theme("99").is_err());
        assert!(parse_theme("nope").is_err());
    }
}
