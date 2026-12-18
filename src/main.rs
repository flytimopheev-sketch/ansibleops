use ansibleops::app::AnsibleApp;
use ansibleops::theme;

fn main() -> eframe::Result<()> {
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

    eframe::run_native(
        theme::APP_NAME,
        options,
        Box::new(|cc| {
            theme::apply_theme(&cc.egui_ctx, 0);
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
            Ok(Box::new(AnsibleApp::new(cc)))
        }),
    )
}
