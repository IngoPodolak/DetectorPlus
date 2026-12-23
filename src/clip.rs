// Copying text to the clipboard. On the desktop egui does it; on Android it
// cannot reach the system clipboard, so the Java shell does it
// (MainActivity.copyText).

use eframe::egui;

/// Android: MainActivity.copyText, set by the Android part.
pub static HOOK: std::sync::OnceLock<fn(&str)> = std::sync::OnceLock::new();

pub fn copy(ctx: &egui::Context, text: String) {
    match HOOK.get() {
        Some(f) => f(&text),
        None => ctx.copy_text(text),
    }
}
