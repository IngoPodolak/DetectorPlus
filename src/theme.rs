// Look of the original app (reference screenshots + Colors.xaml): light grey
// page (#F5F5F5 / Black05 #F6F6F6), white rounded cards, black bold titles,
// grey secondary text (Black50 #7F7F7F), Amber #FFC73C for the active tab
// underline, selected cards and pill buttons. Detail pages are dark (#1C1C1C).
// The names MINT/MINT_DARK are the accent slots (amber).

use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};

// ---------------------------------------------------------------------------
// Light / dark ("Darstellung": Hell, Dunkel, System). The colours that differ
// between the two looks are functions reading the current mode, so the whole
// UI switches at once without restart. Light = the original's colours.

/// The person's choice in the menu ("Darstellung").
#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Darstellung {
    Hell,
    Dunkel,
    System,
}

impl Darstellung {
    pub const ALL: [Darstellung; 3] = [Darstellung::Hell, Darstellung::Dunkel, Darstellung::System];

    pub fn label(self) -> &'static str {
        match self {
            Darstellung::Hell => crate::i18n::tr("Hell", "Light"),
            Darstellung::Dunkel => crate::i18n::tr("Dunkel", "Dark"),
            Darstellung::System => "System",
        }
    }

    /// Word stored in the settings file.
    pub fn key(self) -> &'static str {
        match self {
            Darstellung::Hell => "hell",
            Darstellung::Dunkel => "dunkel",
            Darstellung::System => "system",
        }
    }

    pub fn from_key(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "hell" | "light" => Some(Darstellung::Hell),
            "dunkel" | "dark" => Some(Darstellung::Dunkel),
            "system" | "auto" => Some(Darstellung::System),
            _ => None,
        }
    }
}

/// 0 = System, 1 = Hell, 2 = Dunkel
static MODE: AtomicU8 = AtomicU8::new(0);
/// The dark palette is in use right now.
static DARK: AtomicBool = AtomicBool::new(false);
/// Hint from the Android shell: 0 = none, 1 = light, 2 = dark.
static SYS_HINT: AtomicU8 = AtomicU8::new(0);
/// Look last given to egui: 0 = none yet, 1 = light, 2 = dark.
static APPLIED: AtomicU8 = AtomicU8::new(0);

pub fn mode() -> Darstellung {
    match MODE.load(Relaxed) {
        1 => Darstellung::Hell,
        2 => Darstellung::Dunkel,
        _ => Darstellung::System,
    }
}

/// Sets the choice for this run (the next `sync` switches the look).
pub fn set_mode(m: Darstellung) {
    MODE.store(
        match m {
            Darstellung::System => 0,
            Darstellung::Hell => 1,
            Darstellung::Dunkel => 2,
        },
        Relaxed,
    );
}

fn mode_file() -> std::path::PathBuf {
    crate::fwupdate::data_dir().join("darstellung.txt")
}

/// The choice saved by an earlier start, if any.
pub fn load_saved() -> Option<Darstellung> {
    std::fs::read_to_string(mode_file()).ok().and_then(|s| Darstellung::from_key(&s))
}

/// Remembers the choice for the next start.
pub fn save(m: Darstellung) {
    let f = mode_file();
    if let Some(d) = f.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(f, m.key());
}

/// The Android shell tells whether the phone is set to dark (Some(true)),
/// light (Some(false)) or it does not know (None). When set it wins over
/// what eframe reports as the system theme.
#[allow(dead_code)] // called from the Android start code (lib.rs)
pub fn set_system_dark_hint(dark: Option<bool>) {
    SYS_HINT.store(
        match dark {
            None => 0,
            Some(false) => 1,
            Some(true) => 2,
        },
        Relaxed,
    );
}

/// The dark palette is in use.
pub fn is_dark() -> bool {
    DARK.load(Relaxed)
}

fn wanted_dark(ctx: &egui::Context) -> bool {
    match mode() {
        Darstellung::Hell => false,
        Darstellung::Dunkel => true,
        Darstellung::System => match SYS_HINT.load(Relaxed) {
            1 => false,
            2 => true,
            _ => ctx.system_theme() == Some(egui::Theme::Dark),
        },
    }
}

/// Checked every frame (cheap): switches the look when the choice or the
/// system's theme changed.
pub fn sync(ctx: &egui::Context) {
    let dark = wanted_dark(ctx);
    let want = if dark { 2 } else { 1 };
    if APPLIED.load(Relaxed) != want {
        DARK.store(dark, Relaxed);
        apply_style(ctx);
        APPLIED.store(want, Relaxed);
        ctx.request_repaint();
    }
}

macro_rules! palette {
    ($($(#[$m:meta])* $name:ident = $light:expr, $dark:expr;)*) => {
        $(
            $(#[$m])*
            #[allow(non_snake_case)]
            #[inline]
            pub fn $name() -> Color32 {
                if is_dark() { $dark } else { $light }
            }
        )*
    };
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

palette! {
    /// Page background.
    BG = rgb(0xf5, 0xf5, 0xf5), rgb(0x12, 0x12, 0x12);
    SIDEBAR = rgb(0xf5, 0xf5, 0xf5), rgb(0x12, 0x12, 0x12);
    /// Cards and rows.
    CARD = Color32::WHITE, rgb(0x1e, 0x1e, 0x1e);
    /// Card under the pointer.
    CARD_HOVER = rgb(0xfb, 0xfb, 0xfb), rgb(0x26, 0x26, 0x26);
    /// Round buttons on cards under the pointer.
    CARD_PRESS = rgb(0xf6, 0xf6, 0xf6), rgb(0x2e, 0x2e, 0x2e);
    /// Grey pills, inputs, switch tracks.
    CARD_HI = rgb(0xec, 0xec, 0xec), rgb(0x2a, 0x2a, 0x2a);
    LINE = rgb(0xe5, 0xe5, 0xe5), rgb(0x33, 0x33, 0x33);
    TEXT = rgb(0x1a, 0x1a, 0x1a), rgb(0xec, 0xec, 0xec);
    MUTED = rgb(0x7f, 0x7f, 0x7f), rgb(0x9a, 0x9a, 0x9a);
    /// Dark grey headings (project name, chosen tab).
    STRONG_GREY = rgb(0x4c, 0x4c, 0x4c), rgb(0xcf, 0xcf, 0xcf);
    /// Grey of things that cannot be used right now.
    DISABLED = rgb(0xd0, 0xd0, 0xd0), rgb(0x4a, 0x4a, 0x4a);
    /// Darkest amber (#C38C00) for amber text on light backgrounds; lighter
    /// amber on dark backgrounds.
    AMBER_TEXT = rgb(0xc3, 0x8c, 0x00), rgb(0xff, 0xcf, 0x5a);
    /// Light amber: hovered buttons.
    AMBER_SOFT = rgb(0xfd, 0xde, 0x92), rgb(0x4a, 0x3c, 0x18);
    /// Very light amber behind a lit luminaire.
    AMBER_GLOW = rgb(0xff, 0xf7, 0xdc), rgb(0x3a, 0x30, 0x14);
    /// Highlighted (chosen) row.
    AMBER_ROW = rgb(0xff, 0xf1, 0xcc), rgb(0x40, 0x34, 0x17);
    /// Amber of progress bars with text on them.
    AMBER_BAR = rgb(0xff, 0xc7, 0x3c), rgb(0xa8, 0x79, 0x0f);
    SKY_LIGHT = rgb(0xcd, 0xef, 0xfb), rgb(0x10, 0x34, 0x44);
}

pub const MINT: Color32 = Color32::from_rgb(0xff, 0xc7, 0x3c);
pub const MINT_DARK: Color32 = Color32::from_rgb(0xe1, 0xaa, 0x1e);
pub const AMBER: Color32 = Color32::from_rgb(0xff, 0xc7, 0x3c);
/// Text and marks on amber (buttons, ticks, chips): dark in both looks.
pub const ON_AMBER: Color32 = Color32::from_rgb(0x1a, 0x1a, 0x1a);
pub const SKY: Color32 = Color32::from_rgb(0x00, 0xae, 0xef);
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
    egui::RichText::new(text.into()).size(size).family(bold()).color(TEXT())
}

fn load_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    // `DETECTOR_FONTS=standard`: only the built-in fonts, to check the layout
    // the way it looks on a phone without the PC's fonts
    if std::env::var("DETECTOR_FONTS").is_ok_and(|v| v == "standard") {
        let list = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
        fonts.families.insert(bold(), list);
        ctx.set_fonts(fonts);
        return;
    }
    // Android: the phone's own UI font
    if let Ok(data) = std::fs::read("/system/fonts/Roboto-Regular.ttf") {
        fonts.font_data.insert("android_regular".into(), std::sync::Arc::new(egui::FontData::from_owned(data)));
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "android_regular".into());
    }
    let dir = std::env::var("WINDIR").map(|w| format!("{w}\\Fonts")).unwrap_or_else(|_| "C:\\Windows\\Fonts".into());
    let read = |names: &[&str]| -> Option<Vec<u8>> {
        names.iter().find_map(|n| std::fs::read(format!("{dir}\\{n}")).ok()).or_else(|| {
            // macOS / Linux / Android fallbacks (only used when the file exists)
            ["/System/Library/Fonts/Supplemental/Arial Bold.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", "/system/fonts/Roboto-Bold.ttf"].iter().find_map(|p| std::fs::read(p).ok())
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

/// Fonts and look at start.
pub fn apply(ctx: &egui::Context) {
    load_fonts(ctx);
    DARK.store(wanted_dark(ctx), Relaxed);
    apply_style(ctx);
    APPLIED.store(if is_dark() { 2 } else { 1 }, Relaxed);
}

/// Sizes, spacing and colours for the current palette. The same style is
/// given to egui's light and dark slot, so egui's own following of the
/// system theme never mixes in its default colours.
fn apply_style(ctx: &egui::Context) {
    let dark = is_dark();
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
    *v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = BG();
    v.window_fill = CARD();
    if dark {
        v.window_stroke = Stroke::new(1.0_f32, LINE());
        v.widgets.noninteractive.weak_bg_fill = CARD();
    }
    v.extreme_bg_color = CARD();
    v.faint_bg_color = BG();
    v.override_text_color = Some(TEXT());
    // all texts use TEXT, so on dark the amber of selected and pressed
    // controls is a deeper amber that light text stays readable on
    let (sel_fill, press_fill) = if dark { (Color32::from_rgb(0x7a, 0x5c, 0x10), Color32::from_rgb(0x8a, 0x6a, 0x14)) } else { (AMBER, AMBER) };
    v.selection.bg_fill = sel_fill;
    v.selection.stroke = Stroke::new(1.5_f32, TEXT());
    v.hyperlink_color = if dark { AMBER_TEXT() } else { MINT_DARK };
    // pill shaped controls like the original's dropdowns and buttons
    let r = CornerRadius::same(18);
    v.widgets.noninteractive.bg_fill = CARD();
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, LINE());
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT());
    v.widgets.noninteractive.corner_radius = CornerRadius::same(12);
    v.widgets.inactive.bg_fill = CARD_HI();
    v.widgets.inactive.weak_bg_fill = CARD_HI();
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT());
    v.widgets.inactive.corner_radius = r;
    v.widgets.hovered.bg_fill = AMBER_SOFT();
    v.widgets.hovered.weak_bg_fill = AMBER_SOFT();
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, AMBER);
    v.widgets.hovered.fg_stroke = Stroke::new(1.5_f32, TEXT());
    v.widgets.hovered.corner_radius = r;
    v.widgets.active.bg_fill = press_fill;
    v.widgets.active.weak_bg_fill = press_fill;
    v.widgets.active.fg_stroke = Stroke::new(1.5_f32, TEXT());
    v.widgets.active.corner_radius = r;
    v.widgets.open.weak_bg_fill = CARD_HI();
    if dark {
        // thin outline so radios, inputs and grey pills stand out on dark cards
        v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(0x44, 0x44, 0x44));
        v.widgets.open.bg_fill = CARD_HI();
        v.widgets.open.fg_stroke = Stroke::new(1.0_f32, TEXT());
    }
    v.widgets.open.corner_radius = r;
    v.window_corner_radius = CornerRadius::same(12);
    v.menu_corner_radius = CornerRadius::same(12);
    // both egui slots get this look (see above)
    ctx.set_style_of(egui::Theme::Light, style.clone());
    ctx.set_style_of(egui::Theme::Dark, style);
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(CARD())
        .stroke(Stroke::new(1.0_f32, LINE()))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(egui::Margin::same(18))
}

/// Amber pill button, the original's primary action ("Done", "Start").
pub fn pill(text: &str) -> egui::Button<'static> {
    egui::Button::new(egui::RichText::new(text.to_string()).size(16.0).color(ON_AMBER)).fill(AMBER).corner_radius(24.0).min_size(egui::vec2(220.0, 42.0))
}
