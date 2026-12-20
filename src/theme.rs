use egui::{Color32, Context, FontId, Rounding, Stroke, TextStyle, Vec2};
use std::sync::RwLock;

pub const APP_NAME: &str = "AnsibleOps";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const APP_REPO: &str = "https://github.com/flytimopheev-sketch/ansibleops";
pub const AUTHOR_EMAIL: &str = "flytimopheev@gmail.com";
pub const AUTHOR_NAME: &str = "flytimopheev";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub bg: Color32,
    pub bg_deep: Color32,
    pub surface: Color32,
    pub surface_hi: Color32,
    pub text: Color32,
    pub text_muted: Color32,
    pub blue: Color32,
    pub purple: Color32,
    pub green: Color32,
    pub red: Color32,
    pub orange: Color32,
    pub cyan: Color32,
    pub light: bool,
}

impl Palette {
    /// Основная тема по умолчанию: тёплый графит вместо почти чёрного фона.
    pub const fn graphite() -> Self {
        Self {
            bg: Color32::from_rgb(48, 54, 70),
            bg_deep: Color32::from_rgb(34, 39, 54),
            surface: Color32::from_rgb(59, 67, 88),
            surface_hi: Color32::from_rgb(76, 86, 111),
            text: Color32::from_rgb(242, 244, 250),
            text_muted: Color32::from_rgb(180, 189, 210),
            blue: Color32::from_rgb(138, 180, 255),
            purple: Color32::from_rgb(201, 167, 255),
            green: Color32::from_rgb(169, 217, 119),
            red: Color32::from_rgb(255, 122, 144),
            orange: Color32::from_rgb(255, 194, 122),
            cyan: Color32::from_rgb(134, 215, 255),
            light: false,
        }
    }

    pub const fn violet() -> Self {
        Self {
            bg: Color32::from_rgb(59, 45, 98),
            bg_deep: Color32::from_rgb(43, 32, 73),
            surface: Color32::from_rgb(75, 59, 121),
            surface_hi: Color32::from_rgb(93, 74, 145),
            text: Color32::from_rgb(242, 237, 255),
            text_muted: Color32::from_rgb(190, 179, 220),
            blue: Color32::from_rgb(162, 187, 255),
            purple: Color32::from_rgb(210, 177, 255),
            green: Color32::from_rgb(174, 226, 153),
            red: Color32::from_rgb(255, 145, 173),
            orange: Color32::from_rgb(255, 197, 145),
            cyan: Color32::from_rgb(158, 225, 255),
            light: false,
        }
    }

    pub const fn lavender() -> Self {
        Self {
            bg: Color32::from_rgb(242, 238, 251),
            bg_deep: Color32::from_rgb(232, 225, 247),
            surface: Color32::from_rgb(255, 255, 255),
            surface_hi: Color32::from_rgb(221, 211, 242),
            text: Color32::from_rgb(33, 26, 53),
            text_muted: Color32::from_rgb(99, 91, 122),
            blue: Color32::from_rgb(58, 92, 180),
            purple: Color32::from_rgb(104, 62, 180),
            green: Color32::from_rgb(52, 120, 52),
            red: Color32::from_rgb(180, 45, 75),
            orange: Color32::from_rgb(175, 90, 30),
            cyan: Color32::from_rgb(25, 110, 165),
            light: true,
        }
    }

    pub const fn sand() -> Self {
        Self {
            bg: Color32::from_rgb(246, 243, 232),
            bg_deep: Color32::from_rgb(236, 231, 214),
            surface: Color32::from_rgb(255, 253, 246),
            surface_hi: Color32::from_rgb(221, 214, 192),
            text: Color32::from_rgb(42, 43, 36),
            text_muted: Color32::from_rgb(106, 107, 92),
            blue: Color32::from_rgb(45, 95, 175),
            purple: Color32::from_rgb(105, 65, 165),
            green: Color32::from_rgb(60, 125, 45),
            red: Color32::from_rgb(180, 55, 65),
            orange: Color32::from_rgb(170, 95, 25),
            cyan: Color32::from_rgb(25, 120, 145),
            light: true,
        }
    }

    /// Современная тёмная тема в духе Slate/Nord: глубокий сине-серый фон,
    /// яркие акценты, отличная читаемость в тёмном помещении.
    pub const fn midnight() -> Self {
        Self {
            bg: Color32::from_rgb(15, 23, 42),
            bg_deep: Color32::from_rgb(2, 6, 23),
            surface: Color32::from_rgb(30, 41, 59),
            surface_hi: Color32::from_rgb(51, 65, 85),
            text: Color32::from_rgb(241, 245, 249),
            text_muted: Color32::from_rgb(148, 163, 184),
            blue: Color32::from_rgb(56, 189, 248),
            purple: Color32::from_rgb(167, 139, 250),
            green: Color32::from_rgb(74, 222, 128),
            red: Color32::from_rgb(248, 113, 113),
            orange: Color32::from_rgb(251, 191, 36),
            cyan: Color32::from_rgb(34, 211, 238),
            light: false,
        }
    }

    /// Тёмная тема в духе Tokyo Night: мягкий индиго-фон, пастельные акценты,
    /// совпадает с фирменным логотипом AnsibleOps.
    pub const fn tokyo_night() -> Self {
        Self {
            bg: Color32::from_rgb(26, 27, 38),
            bg_deep: Color32::from_rgb(22, 22, 30),
            surface: Color32::from_rgb(36, 40, 59),
            surface_hi: Color32::from_rgb(65, 72, 104),
            text: Color32::from_rgb(192, 202, 245),
            text_muted: Color32::from_rgb(154, 165, 206),
            blue: Color32::from_rgb(122, 162, 247),
            purple: Color32::from_rgb(187, 154, 247),
            green: Color32::from_rgb(158, 206, 106),
            red: Color32::from_rgb(247, 118, 142),
            orange: Color32::from_rgb(255, 158, 100),
            cyan: Color32::from_rgb(125, 207, 255),
            light: false,
        }
    }
}

pub static PALETTE: RwLock<Palette> = RwLock::new(Palette::graphite());

pub fn c_bg() -> Color32 {
    PALETTE.read().unwrap_or_else(|e| e.into_inner()).bg
}
pub fn c_bgd() -> Color32 {
    PALETTE.read().unwrap_or_else(|e| e.into_inner()).bg_deep
}
pub fn c_surf() -> Color32 {
    PALETTE.read().unwrap_or_else(|e| e.into_inner()).surface
}
pub fn c_surfh() -> Color32 {
    PALETTE.read().unwrap_or_else(|e| e.into_inner()).surface_hi
}
pub fn c_tx() -> Color32 {
    PALETTE.read().unwrap_or_else(|e| e.into_inner()).text
}
pub fn c_tm() -> Color32 {
    PALETTE.read().unwrap_or_else(|e| e.into_inner()).text_muted
}
pub fn c_blue() -> Color32 {
    PALETTE.read().unwrap_or_else(|e| e.into_inner()).blue
}
pub fn c_purple() -> Color32 {
    PALETTE.read().unwrap_or_else(|e| e.into_inner()).purple
}
pub fn c_green() -> Color32 {
    PALETTE.read().unwrap_or_else(|e| e.into_inner()).green
}
pub fn c_red() -> Color32 {
    PALETTE.read().unwrap_or_else(|e| e.into_inner()).red
}
pub fn c_orange() -> Color32 {
    PALETTE.read().unwrap_or_else(|e| e.into_inner()).orange
}
pub fn c_cyan() -> Color32 {
    PALETTE.read().unwrap_or_else(|e| e.into_inner()).cyan
}

pub const THEME_NAMES: [&str; 6] = [
    "Graphite",
    "Violet",
    "Lavender",
    "Sand",
    "Midnight",
    "Tokyo Night",
];

/// Количество доступных тем оформления.
pub const THEME_COUNT: usize = THEME_NAMES.len();

/// Имя темы по индексу (с защитой от выхода за границы).
pub fn theme_name(idx: usize) -> &'static str {
    THEME_NAMES[idx % THEME_COUNT]
}

/// Индекс темы по имени (регистронезависимо), `None` если не найдена.
pub fn theme_index_by_name(name: &str) -> Option<usize> {
    let needle = name.trim().to_ascii_lowercase();
    THEME_NAMES
        .iter()
        .position(|n| n.to_ascii_lowercase() == needle)
}

/// Единая типографическая шкала: минимум 12 px для читаемых подписей.
pub const TEXT_TITLE: f32 = 22.0;
pub const TEXT_HEADING: f32 = 17.0;
pub const TEXT_BODY: f32 = 14.0;
pub const TEXT_CAPTION: f32 = 12.0;

/// Светлая ли тема активна (Lavender/Sand).
pub fn is_light() -> bool {
    PALETTE.read().unwrap_or_else(|e| e.into_inner()).light
}

/// Тёмная ли тема активна.
pub fn is_dark() -> bool {
    !is_light()
}

/// Читаемый цвет подписи поверх акцентной заливки (primary-кнопки, бейджи).
pub fn on_accent() -> Color32 {
    if is_light() {
        Color32::WHITE
    } else {
        c_bgd()
    }
}

/// Главная кнопка действия: акцентная заливка без рамки и контрастная подпись.
/// Второстепенные действия остаются обычными `ui.button(...)`.
pub fn primary_button(label: impl Into<String>) -> egui::Button<'static> {
    egui::Button::new(
        egui::RichText::new(label.into())
            .size(TEXT_BODY)
            .strong()
            .color(on_accent()),
    )
    .fill(c_blue())
    .stroke(Stroke::NONE)
    .rounding(Rounding::same(9.0))
}

/// Заголовок раздела/карточки: единый размер и цвет вместо разнобоя.
pub fn section_heading(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text.into())
        .size(TEXT_HEADING)
        .strong()
        .color(c_tx())
}

pub fn palette_for(idx: usize) -> Palette {
    match idx % THEME_COUNT {
        0 => Palette::graphite(),
        1 => Palette::violet(),
        2 => Palette::lavender(),
        3 => Palette::sand(),
        4 => Palette::midnight(),
        _ => Palette::tokyo_night(),
    }
}

pub fn apply_theme(ctx: &Context, idx: usize) {
    let p = palette_for(idx);
    *PALETTE.write().unwrap_or_else(|e| e.into_inner()) = p;

    // Явно фиксируем тёмную/светлую тему вместо ThemePreference::System:
    // иначе egui подменяет стиль виджетов системной темой ОС, и при тёмной
    // палитре поля ввода/кнопки остаются светлыми (белый текст на белом фоне).
    let theme = if p.light {
        egui::Theme::Light
    } else {
        egui::Theme::Dark
    };
    ctx.set_theme(theme);

    let mut v = if p.light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    v.panel_fill = p.bg;
    v.window_fill = p.bg;
    v.extreme_bg_color = p.surface;
    v.faint_bg_color = p.surface;
    v.widgets.noninteractive.bg_fill = p.surface;
    v.widgets.noninteractive.weak_bg_fill = p.surface;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.surface_hi);
    v.widgets.inactive.bg_fill = p.surface;
    v.widgets.inactive.weak_bg_fill = p.surface;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.surface_hi);
    v.widgets.hovered.bg_fill = p.surface_hi;
    v.widgets.hovered.weak_bg_fill = p.surface_hi;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.blue.gamma_multiply(0.75));
    v.widgets.active.bg_fill = p.surface_hi;
    v.widgets.active.weak_bg_fill = p.surface_hi;
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.blue);
    v.widgets.noninteractive.fg_stroke.color = p.text;
    v.widgets.inactive.fg_stroke.color = p.text;
    v.widgets.hovered.fg_stroke.color = p.text;
    v.widgets.active.fg_stroke.color = p.text;
    v.widgets.open.bg_fill = p.surface_hi;
    v.widgets.open.weak_bg_fill = p.surface_hi;
    v.widgets.open.bg_stroke = Stroke::new(1.0_f32, p.blue.gamma_multiply(0.75));
    v.widgets.open.fg_stroke.color = p.text;
    v.selection.bg_fill = p.blue.gamma_multiply(0.30);
    v.selection.stroke.color = p.blue;
    v.hyperlink_color = p.blue;
    v.warn_fg_color = p.orange;
    v.error_fg_color = p.red;
    v.window_rounding = Rounding::same(14.0);
    v.menu_rounding = Rounding::same(12.0);
    v.window_shadow = egui::epaint::Shadow {
        offset: Vec2::new(0.0, 8.0),
        blur: 28.0,
        spread: 0.0,
        color: Color32::from_black_alpha(if p.light { 40 } else { 120 }),
    };
    v.popup_shadow = v.window_shadow;
    v.window_stroke = Stroke::new(1.0_f32, p.surface_hi);
    for widget in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        widget.rounding = Rounding::same(9.0);
    }
    ctx.set_visuals_of(theme, v);

    let mut style = (*ctx.style_of(theme)).clone();
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(15.0));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(TEXT_BODY));
    style
        .text_styles
        .insert(TextStyle::Heading, FontId::proportional(TEXT_TITLE));
    style
        .text_styles
        .insert(TextStyle::Small, FontId::proportional(TEXT_CAPTION));
    style
        .text_styles
        .insert(TextStyle::Monospace, FontId::monospace(14.0));
    style.spacing.item_spacing = Vec2::new(10.0, 10.0);
    style.spacing.button_padding = Vec2::new(14.0, 8.0);
    style.spacing.interact_size = Vec2::new(24.0, 24.0);
    style.spacing.slider_width = 150.0;
    style.spacing.combo_width = 170.0;
    style.spacing.scroll = egui::style::ScrollStyle::solid();
    ctx.set_style_of(theme, style);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channel(c: u8) -> f32 {
        let c = c as f32 / 255.0;
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }

    fn luminance(c: Color32) -> f32 {
        0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
        let (la, lb) = (luminance(a), luminance(b));
        let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
        (hi + 0.05) / (lo + 0.05)
    }

    #[test]
    fn theme_names_are_unique() {
        let mut names = THEME_NAMES.to_vec();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), THEME_NAMES.len());
    }

    #[test]
    fn primary_text_has_good_contrast() {
        for idx in 0..THEME_COUNT {
            let p = palette_for(idx);
            let ratio = contrast(p.text, p.bg);
            assert!(ratio >= 7.0, "theme {idx} contrast too low: {ratio:.2}");
            let muted = contrast(p.text_muted, p.bg);
            assert!(
                muted >= 4.5,
                "theme {idx} muted contrast too low: {muted:.2}"
            );
        }
    }

    #[test]
    fn primary_button_label_is_readable() {
        for idx in 0..THEME_COUNT {
            let p = palette_for(idx);
            let on = if p.light { Color32::WHITE } else { p.bg_deep };
            let ratio = contrast(on, p.blue);
            assert!(
                ratio >= 4.5,
                "theme {idx} primary label contrast too low: {ratio:.2}"
            );
        }
    }

    #[test]
    fn apply_theme_pins_theme_and_widget_palette() {
        let ctx = egui::Context::default();
        apply_theme(&ctx, 0);
        assert_eq!(ctx.theme(), egui::Theme::Dark);
        let p = palette_for(0);
        let style = ctx.style();
        assert_eq!(style.visuals.panel_fill, p.bg);
        assert_eq!(style.visuals.extreme_bg_color, p.surface);
        assert_eq!(style.visuals.widgets.inactive.fg_stroke.color, p.text);

        apply_theme(&ctx, 2);
        assert_eq!(ctx.theme(), egui::Theme::Light);
        let p = palette_for(2);
        let style = ctx.style();
        assert_eq!(style.visuals.panel_fill, p.bg);
        assert_eq!(style.visuals.extreme_bg_color, p.surface);
        assert_eq!(style.visuals.widgets.inactive.fg_stroke.color, p.text);
    }

    #[test]
    fn on_accent_text_is_contrasting_for_all_themes() {
        for idx in 0..THEME_COUNT {
            let p = palette_for(idx);
            let on_accent = if p.light { Color32::WHITE } else { p.bg_deep };
            for accent in [p.green, p.red] {
                let ratio = contrast(on_accent, accent);
                assert!(
                    ratio >= 4.5,
                    "theme {idx} on-accent contrast too low: {ratio:.2}"
                );
            }
        }
    }

    #[test]
    fn theme_lookup_helpers_work() {
        assert_eq!(theme_name(0), "Graphite");
        assert_eq!(theme_name(THEME_COUNT), "Graphite");
        assert_eq!(theme_index_by_name("midnight"), Some(4));
        assert_eq!(theme_index_by_name("  Tokyo Night "), Some(5));
        assert_eq!(theme_index_by_name("no-such-theme"), None);
        assert_eq!(THEME_COUNT, 6);
    }

    #[test]
    fn new_dark_themes_are_dark() {
        assert!(!palette_for(4).light);
        assert!(!palette_for(5).light);
        assert!(palette_for(2).light);
        assert!(palette_for(3).light);
    }

    #[test]
    fn accents_are_visible_on_surfaces() {
        for idx in 0..THEME_COUNT {
            let p = palette_for(idx);
            for accent in [p.blue, p.green, p.orange, p.red] {
                assert!(
                    contrast(accent, p.surface) >= 2.2,
                    "theme {idx} accent is too faint"
                );
            }
        }
    }
}
