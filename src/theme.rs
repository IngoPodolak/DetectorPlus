// Look of the original app (reference screenshots + Colors.xaml): light grey
// page (#F5F5F5 / Black05 #F6F6F6), white rounded cards, black bold titles,
// grey secondary text (Black50 #7F7F7F), Amber #FFC73C for the active tab
// underline, selected cards and pill buttons. Detail pages are dark (#1C1C1C).
// The names MINT/MINT_DARK are the accent slots (amber).

use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle};

pub const BG: Color32 = Color32::from_rgb(0xf5, 0xf5, 0xf5);
pub const SIDEBAR: Color32 = Color32::from_rgb(0xf5, 0xf5, 0xf5);
pub const CARD: Color32 = Color32::WHITE;
pub const CARD_HI: Color32 = Color32::from_rgb(0xec, 0xec, 0xec);
pub const LINE: Color32 = Color32::from_rgb(0xe5, 0xe5, 0xe5);
pub const TEXT: Color32 = Color32::from_rgb(0x1a, 0x1a, 0x1a);
pub const MUTED: Color32 = Color32::from_rgb(0x7f, 0x7f, 0x7f);
pub const MINT: Color32 = Color32::from_rgb(0xff, 0xc7, 0x3c);
pub const MINT_DARK: Color32 = Color32::from_rgb(0xe1, 0xaa, 0x1e);
pub const AMBER: Color32 = Color32::from_rgb(0xff, 0xc7, 0x3c);
/// Darkest amber (#C38C00) for amber text on light backgrounds.
pub const AMBER_TEXT: Color32 = Color32::from_rgb(0xc3, 0x8c, 0x00);
pub const SKY: Color32 = Color32::from_rgb(0x00, 0xae, 0xef);
pub const SKY_LIGHT: Color32 = Color32::from_rgb(0xcd, 0xef, 0xfb);
pub const VIOLET: Color32 = Color32::from_rgb(0x9b, 0x82, 0xb4);
pub const CORAL: Color32 = Color32::from_rgb(0xfd, 0x22, 0x2c);
pub const GREEN: Color32 = Color32::from_rgb(0x46, 0xbe, 0x96);

/// Font family for bold titles. Uses the system's bold UI font when there is
/// one (read at start, nothing is bundled), otherwise the normal font.
pub fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

pub fn bold_font(size: f32) -> FontId {
    FontId::new(size, bold())
}

/// Window narrower than this = smartphone layout (one column, smaller
/// titles, tighter margins).
pub const PHONE_MAX_W: f32 = 700.0;
/// Window lower than this = smartphone turned sideways (landscape): the
/// compact sizes are used too, so more fits on the short screen.
pub const PHONE_MAX_H: f32 = 520.0;

/// Smartphone layout is active (portrait or landscape). Checked every frame,
/// so turning the phone or resizing the window switches it at once.
pub fn compact(ui: &egui::Ui) -> bool {
    compact_ctx(ui.ctx())
}

pub fn compact_ctx(ctx: &egui::Context) -> bool {
    let r = ctx.screen_rect();
    r.width() < PHONE_MAX_W || r.height() < PHONE_MAX_H
}

/// Smartphone held sideways: wide but low.
pub fn landscape_ctx(ctx: &egui::Context) -> bool {
    let r = ctx.screen_rect();
    r.height() < PHONE_MAX_H && r.width() >= r.height()
}

/// Title size scaled down for the smartphone layout.
pub fn title_size(ui: &egui::Ui, size: f32) -> f32 {
    if compact(ui) { (size * 0.72).max(18.0) } else { size }
}

/// Bold title text like the original's headings.
pub fn title(text: impl Into<String>, size: f32) -> egui::RichText {
    egui::RichText::new(text.into()).size(size).family(bold()).color(TEXT)
}

fn load_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let dir = std::env::var("WINDIR").map(|w| format!("{w}\\Fonts")).unwrap_or_else(|_| "C:\\Windows\\Fonts".into());
    let read = |names: &[&str]| -> Option<Vec<u8>> {
        names.iter().find_map(|n| std::fs::read(format!("{dir}\\{n}")).ok()).or_else(|| {
            // macOS / Linux fallbacks
            ["/System/Library/Fonts/Supplemental/Arial Bold.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"].iter().find_map(|p| std::fs::read(p).ok())
        })
    };
    let mut bold_list: Vec<String> = Vec::new();
    if let Some(data) = read(&["segoeuisb.ttf", "segoeuib.ttf", "arialbd.ttf"]) {
        fonts.font_data.insert("sys_bold".into(), std::sync::Arc::new(egui::FontData::from_owned(data)));
        bold_list.push("sys_bold".into());
    }
    if let Some(data) = std::fs::read(format!("{dir}\\segoeui.ttf")).ok() {
        fonts.font_data.insert("sys_regular".into(), std::sync::Arc::new(egui::FontData::from_owned(data)));
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "sys_regular".into());
    }
    bold_list.extend(fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
    fonts.families.insert(bold(), bold_list);
    ctx.set_fonts(fonts);
}

pub fn apply(ctx: &egui::Context) {
    load_fonts(ctx);
    let mut style = (*ctx.style()).clone();
    style.text_styles = [
        (TextStyle::Heading, FontId::new(26.0, FontFamily::Proportional)),
        (TextStyle::Body, FontId::new(15.0, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(15.0, FontFamily::Proportional)),
        (TextStyle::Small, FontId::new(12.5, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace)),
    ]
    .into();
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.button_padding = egui::vec2(16.0, 8.0);
    style.spacing.slider_width = 260.0;
    style.spacing.interact_size.y = 30.0;

    let v = &mut style.visuals;
    *v = egui::Visuals::light();
    v.panel_fill = BG;
    v.window_fill = CARD;
    v.extreme_bg_color = CARD;
    v.faint_bg_color = BG;
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = AMBER;
    v.selection.stroke = Stroke::new(1.5_f32, TEXT);
    v.hyperlink_color = MINT_DARK;
    // pill shaped controls like the original's dropdowns and buttons
    let r = CornerRadius::same(18);
    v.widgets.noninteractive.bg_fill = CARD;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, LINE);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(12);
    v.widgets.inactive.bg_fill = CARD_HI;
    v.widgets.inactive.weak_bg_fill = CARD_HI;
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.inactive.corner_radius = r;
    v.widgets.hovered.bg_fill = Color32::from_rgb(0xfd, 0xde, 0x92);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(0xfd, 0xde, 0x92);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, AMBER);
    v.widgets.hovered.fg_stroke = Stroke::new(1.5_f32, TEXT);
    v.widgets.hovered.corner_radius = r;
    v.widgets.active.bg_fill = AMBER;
    v.widgets.active.weak_bg_fill = AMBER;
    v.widgets.active.fg_stroke = Stroke::new(1.5_f32, TEXT);
    v.widgets.active.corner_radius = r;
    v.widgets.open.weak_bg_fill = CARD_HI;
    v.widgets.open.corner_radius = r;
    v.window_corner_radius = CornerRadius::same(12);
    v.menu_corner_radius = CornerRadius::same(12);
    ctx.set_style(style);
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0_f32, LINE))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(egui::Margin::same(18))
}

/// Amber pill button, the original's primary action ("Done", "Start").
pub fn pill(text: &str) -> egui::Button<'static> {
    egui::Button::new(egui::RichText::new(text.to_string()).size(16.0).color(TEXT)).fill(AMBER).corner_radius(24.0).min_size(egui::vec2(220.0, 42.0))
}
