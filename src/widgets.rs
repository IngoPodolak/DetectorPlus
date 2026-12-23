// Building blocks in the original's look, shared by all settings pages:
// white cards with line icons, detail page header (back chevron, grey
// detector name, bold title, intro), amber "Fertig" pill, option lists,
// switches and the job progress bar.

use crate::graphics;
use crate::i18n::tr;
use crate::theme::*;
use eframe::egui::{self, Align2, Color32, FontId, RichText, Sense, Stroke, pos2, vec2};

/// Grey secondary text (follows light/dark).
#[allow(non_snake_case)]
pub fn GREY_TEXT() -> Color32 {
    if is_dark() { Color32::from_rgb(0x9e, 0x9e, 0x9e) } else { Color32::from_rgb(0x99, 0x99, 0x99) }
}

/// Light grey: detector name in headers, things that cannot be used.
#[allow(non_snake_case)]
pub fn LIGHT_GREY() -> Color32 {
    if is_dark() { Color32::from_rgb(0x80, 0x80, 0x80) } else { Color32::from_rgb(0xb2, 0xb2, 0xb2) }
}

/// White settings card: line icon, title, grey value lines and a chevron.
pub fn nav_card(ui: &mut egui::Ui, icon: graphics::Icon, name: &str, lines: &[String]) -> bool {
    let phone = compact(ui);
    // smartphone: icon closer to the edge, smaller texts, lines wrap
    let (ix, tx_off, chev, f1, f2, top, step) = if phone { (30.0, 62.0, 22.0, 18.0, 15.0, 16.0, 22.0) } else { (64.0, 124.0, 56.0, 21.0, 18.0, 24.0, 27.0) };
    let w = ui.available_width();
    let wrap = (w - tx_off - chev - 16.0).max(80.0);
    let galleys: Vec<_> = lines.iter().map(|l| ui.painter().layout(l.clone(), FontId::proportional(f2), GREY_TEXT(), wrap)).collect();
    let title = ui.painter().layout(name.to_string(), FontId::proportional(f1), TEXT(), wrap);
    let lines_h: f32 = galleys.iter().map(|g| g.size().y.max(step - 4.0) + 4.0).sum::<f32>().max(step);
    let h = top * 2.0 + title.size().y + 8.0 + lines_h;
    let (r, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    // hover: soft shadow and the arrow moves a little to the right
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("hover"), resp.hovered(), 0.15);
    let p = ui.painter();
    if hov > 0.0 {
        p.rect_filled(r.translate(vec2(0.0, 3.0 * hov)).expand(1.0), 17.0, Color32::from_black_alpha((20.0 * hov) as u8));
    }
    p.rect_filled(r, 16.0, CARD().lerp_to_gamma(CARD_HOVER(), hov));
    graphics::line_icon(p, pos2(r.left() + ix, r.top() + top + 26.0), icon, TEXT());
    let tx = r.left() + tx_off;
    let ty = r.top() + top;
    let th = title.size().y;
    p.galley(pos2(tx, ty), title, TEXT());
    let mut y = ty + th + 8.0;
    for g in galleys {
        let gh = g.size().y;
        p.galley(pos2(tx, y), g, GREY_TEXT());
        y += gh.max(step - 4.0) + 4.0;
    }
    graphics::chevron(p, pos2(r.right() - chev + 4.0 * hov, r.center().y), TEXT(), false);
    resp.clicked()
}

/// Thin "X" that closes the detector.
pub fn close_x(ui: &mut egui::Ui) -> bool {
    let (xr, xresp) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::click());
    let xs = Stroke::new(2.0_f32, if xresp.hovered() { MUTED() } else { TEXT() });
    ui.painter().line_segment([xr.center() + vec2(-13.0, -13.0), xr.center() + vec2(13.0, 13.0)], xs);
    ui.painter().line_segment([xr.center() + vec2(-13.0, 13.0), xr.center() + vec2(13.0, -13.0)], xs);
    xresp.on_hover_text(tr("Melder schließen", "Close detector")).clicked()
}

#[derive(PartialEq, Clone, Copy, Debug)]
pub enum HeaderAction {
    None,
    Back,
    Close,
}

/// Detail page header: back chevron and "X" in one row, then the detector
/// type in grey, the bold title and an intro text.
pub fn page_header(ui: &mut egui::Ui, detector: &str, title_text: &str, intro: &str) -> HeaderAction {
    let mut a = HeaderAction::None;
    ui.horizontal(|ui| {
        let (r, resp) = ui.allocate_exact_size(vec2(36.0, 40.0), Sense::click());
        graphics::chevron(ui.painter(), r.center(), if resp.hovered() { MUTED() } else { TEXT() }, true);
        if resp.on_hover_text(tr("Zurück", "Back")).clicked() {
            a = HeaderAction::Back;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if close_x(ui) {
                a = HeaderAction::Close;
            }
            // explanation screen for this page
            crate::help::mark(ui, crate::help::key_for_title(title_text));
        });
    });
    let phone = compact(ui);
    ui.add_space(if phone { 4.0 } else { 14.0 });
    ui.label(RichText::new(detector).size(if phone { 14.0 } else { 17.0 }).color(LIGHT_GREY()));
    ui.add_space(4.0);
    ui.label(title(title_text, title_size(ui, 30.0)));
    if !intro.is_empty() {
        ui.add_space(8.0);
        ui.label(RichText::new(intro).size(if phone { 15.5 } else { 18.0 }));
    }
    ui.add_space(if phone { 8.0 } else { 12.0 });
    a
}

/// The wide amber pill at the bottom of a page ("Fertig", "Weiter", …).
pub fn done_button(ui: &mut egui::Ui, label: &str, enabled: bool) -> bool {
    let mut clicked = false;
    ui.vertical_centered(|ui| {
        let w = ui.available_width().min(380.0);
        let b = egui::Button::new(RichText::new(label).size(18.0).color(if enabled { ON_AMBER } else { MUTED() })).fill(if enabled { AMBER } else { CARD_HI() }).corner_radius(26.0).min_size(vec2(w, 52.0));
        clicked = ui.add_enabled(enabled, b).clicked();
    });
    clicked
}

/// Grey rounded input with a "3/13" counter on the right, like the
/// original's "Meldername" field. Returns the text field's response.
pub fn counted_field(ui: &mut egui::Ui, text: &mut String, max: usize, hint: &str, width: f32) -> egui::Response {
    let count = text.chars().count();
    let col = if count >= max { AMBER_TEXT() } else { GREY_TEXT() };
    let mut resp = None;
    egui::Frame::new().fill(CARD_HI()).corner_radius(24.0).inner_margin(egui::Margin { left: 18, right: 18, top: 10, bottom: 10 }).show(ui, |ui| {
        ui.set_width(width - 36.0);
        ui.horizontal(|ui| {
            let counter = format!("{count}/{max}");
            let cw = ui.painter().layout_no_wrap(counter.clone(), FontId::proportional(16.0), col).size().x + 8.0;
            let r = ui.add(egui::TextEdit::singleline(text).char_limit(max).hint_text(hint).frame(false).font(FontId::proportional(17.0)).desired_width((width - 36.0 - cw - 10.0).max(60.0)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(RichText::new(counter).size(16.0).color(col)));
            resp = Some(r);
        });
    });
    resp.unwrap()
}

/// Secondary grey pill.
pub fn grey_button(ui: &mut egui::Ui, label: &str) -> bool {
    ui.add(egui::Button::new(RichText::new(label).size(16.0)).fill(CARD_HI()).corner_radius(22.0).min_size(vec2(160.0, 40.0))).clicked()
}

/// Section title inside a page.
pub fn section(ui: &mut egui::Ui, text: &str) {
    ui.add_space(8.0);
    ui.label(RichText::new(text).size(19.0).strong());
    ui.add_space(4.0);
}

/// Grey help text.
pub fn info(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(15.5).color(MUTED()));
}

/// A white card that fills the width.
pub fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let r = card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui)
    });
    ui.add_space(8.0);
    r.inner
}

/// Label column of a form row.
pub fn form_label(ui: &mut egui::Ui, text: &str) {
    let w = if compact(ui) { 130.0 } else { 290.0 };
    ui.allocate_ui_with_layout(vec2(w, 28.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_width(w);
        ui.set_max_width(w);
        ui.add(egui::Label::new(text).wrap());
    });
}

/// Drop-down row: label, then a list of options.
pub fn combo<T: PartialEq + Copy>(ui: &mut egui::Ui, id: impl std::hash::Hash, label: &str, v: &mut T, opts: &[T], fmt: impl Fn(T) -> String) -> bool {
    let before = *v;
    ui.horizontal(|ui| {
        form_label(ui, label);
        let w = ui.available_width().clamp(120.0, 240.0);
        egui::ComboBox::from_id_salt(id).width(w).selected_text(fmt(*v)).height(360.0).show_ui(ui, |ui| {
            for o in opts {
                ui.selectable_value(v, *o, fmt(*o));
            }
        });
    });
    *v != before
}

/// Round radio option list as in the original's selection pages: one white
/// row per option with a ring that is filled amber when chosen.
pub fn option_list<T: PartialEq + Copy>(ui: &mut egui::Ui, v: &mut T, opts: &[(T, String)]) -> bool {
    let before = *v;
    for (o, text) in opts {
        let w = ui.available_width();
        let (r, resp) = ui.allocate_exact_size(vec2(w, 52.0), Sense::click());
        let p = ui.painter();
        p.rect_filled(r, 12.0, if resp.hovered() { CARD_HOVER() } else { CARD() });
        let c = pos2(r.left() + 30.0, r.center().y);
        p.circle_stroke(c, 10.0, Stroke::new(1.5_f32, TEXT()));
        if *v == *o {
            p.circle_filled(c, 6.0, AMBER_TEXT());
        }
        p.text(pos2(r.left() + 56.0, r.center().y), Align2::LEFT_CENTER, text, FontId::proportional(17.0), TEXT());
        if resp.clicked() {
            *v = *o;
        }
        ui.add_space(4.0);
    }
    *v != before
}

/// Checkbox row in the same style (several may be ticked).
pub fn check_row(ui: &mut egui::Ui, on: &mut bool, text: &str, enabled: bool) -> bool {
    let w = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(vec2(w, 48.0), if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    p.rect_filled(r, 12.0, if resp.hovered() && enabled { CARD_HOVER() } else { CARD() });
    let b = egui::Rect::from_center_size(pos2(r.left() + 30.0, r.center().y), vec2(20.0, 20.0));
    let col = if enabled { TEXT() } else { LIGHT_GREY() };
    if *on {
        p.rect_filled(b, 4.0, if enabled { AMBER } else { CARD_HI() });
        p.line_segment([b.left_center() + vec2(4.0, 0.0), b.center_bottom() + vec2(-1.0, -5.0)], Stroke::new(2.0_f32, if enabled { ON_AMBER } else { TEXT() }));
        p.line_segment([b.center_bottom() + vec2(-1.0, -5.0), b.right_top() + vec2(-4.0, 5.0)], Stroke::new(2.0_f32, if enabled { ON_AMBER } else { TEXT() }));
    } else {
        p.rect_stroke(b, 4.0, Stroke::new(1.5_f32, col), egui::StrokeKind::Inside);
    }
    p.text(pos2(r.left() + 56.0, r.center().y), Align2::LEFT_CENTER, text, FontId::proportional(17.0), col);
    ui.add_space(4.0);
    if enabled && resp.clicked() {
        *on = !*on;
        return true;
    }
    false
}

/// What was tapped in a `lamp_row`.
#[derive(PartialEq, Clone, Copy, Debug)]
pub enum LampTap {
    None,
    /// the row itself: switch the luminaire's light on/off to find it
    Light,
    /// the check box on the right: choose / unchoose
    Check,
}

/// Luminaire row: a bulb that glows while the luminaire is lit, the name,
/// a grey hint and a check box on the right. Tapping the row lights the
/// luminaire (several can be lit), the check box only marks the choice.
pub fn lamp_row(ui: &mut egui::Ui, text: &str, lit: bool, checked: bool, enabled: bool) -> LampTap {
    let w = ui.available_width();
    let phone = compact(ui);
    let h = if phone { 58.0 } else { 62.0 };
    let (r, resp) = ui.allocate_exact_size(vec2(w, h), if enabled { Sense::click() } else { Sense::hover() });
    let box_w = 64.0;
    let cbox = egui::Rect::from_min_max(pos2(r.right() - box_w, r.top()), r.right_bottom());
    let cresp = ui.interact(cbox, resp.id.with("check"), if enabled { Sense::click() } else { Sense::hover() });
    let hov_row = ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.hovered() && !cresp.hovered() && enabled, 0.12);
    let hov_box = ui.ctx().animate_bool_with_time(resp.id.with("hovc"), cresp.hovered() && enabled, 0.12);
    let glow = ui.ctx().animate_bool_with_time(resp.id.with("lit"), lit, 0.25);
    let p = ui.painter();
    let fill = CARD().lerp_to_gamma(AMBER_GLOW(), glow).lerp_to_gamma(CARD_HOVER(), hov_row * (1.0 - glow));
    p.rect_filled(r, 12.0, fill);
    if checked {
        p.rect_stroke(r, 12.0, Stroke::new(1.5_f32, AMBER), egui::StrokeKind::Inside);
    }
    // bulb: glows (with a soft pulse) while the luminaire is lit
    let bc = pos2(r.left() + 30.0, r.center().y - 2.0);
    if glow > 0.0 {
        let pulse = (ui.input(|i| i.time) * 3.0).sin() as f32 * 0.5 + 0.5;
        p.circle_filled(bc, (14.0 + 4.0 * pulse) * glow, AMBER.gamma_multiply(0.35 * glow));
    }
    graphics::pictogram(p, bc, graphics::Pic::Bulb, if enabled { TEXT() } else { LIGHT_GREY() }, 0.85 * (1.0 + 0.12 * hov_row));
    if glow > 0.0 {
        p.circle_filled(bc + vec2(0.0, -2.5), 5.0 * glow, AMBER);
    }
    let col = if enabled { TEXT() } else { LIGHT_GREY() };
    let tx = r.left() + 60.0;
    p.text(pos2(tx, r.center().y - 10.0), Align2::LEFT_CENTER, text, FontId::proportional(if phone { 16.0 } else { 17.0 }), col);
    let hint = if lit { tr("leuchtet – erneut antippen zum Ausschalten", "lit – tap again to switch off") } else { tr("antippen, damit sie leuchtet", "tap to light it") };
    p.text(pos2(tx, r.center().y + 11.0), Align2::LEFT_CENTER, hint, FontId::proportional(13.0), if lit { AMBER_TEXT() } else { GREY_TEXT() });
    // check box
    let b = egui::Rect::from_center_size(cbox.center(), vec2(24.0, 24.0) * (1.0 + 0.12 * hov_box));
    if checked {
        p.rect_filled(b, 5.0, if enabled { AMBER } else { CARD_HI() });
        p.line(vec![b.center() + vec2(-6.0, 0.0), b.center() + vec2(-1.5, 4.5), b.center() + vec2(6.0, -5.0)], Stroke::new(2.2_f32, if enabled { ON_AMBER } else { TEXT() }));
    } else {
        p.rect_stroke(b, 5.0, Stroke::new(1.6_f32, col), egui::StrokeKind::Inside);
    }
    ui.add_space(4.0);
    if !enabled {
        return LampTap::None;
    }
    if cresp.clicked() {
        LampTap::Check
    } else if resp.clicked() {
        LampTap::Light
    } else {
        LampTap::None
    }
}

/// A switch (EIN/AUS) row with a title and an optional grey subtitle.
pub fn toggle_row(ui: &mut egui::Ui, on: &mut bool, text: &str, sub: &str) -> bool {
    let w = ui.available_width();
    let h = if sub.is_empty() { 56.0 } else { 78.0 };
    let (r, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    let p = ui.painter();
    p.rect_filled(r, 12.0, if resp.hovered() { CARD_HOVER() } else { CARD() });
    p.text(pos2(r.left() + 20.0, r.top() + 18.0), Align2::LEFT_TOP, text, FontId::proportional(18.0), TEXT());
    if !sub.is_empty() {
        p.text(pos2(r.left() + 20.0, r.top() + 44.0), Align2::LEFT_TOP, sub, FontId::proportional(15.0), GREY_TEXT());
    }
    let s = egui::Rect::from_center_size(pos2(r.right() - 48.0, r.center().y), vec2(52.0, 30.0));
    p.rect_filled(s, 15.0, if *on { AMBER } else { CARD_HI() });
    let k = if *on { s.right() - 15.0 } else { s.left() + 15.0 };
    p.circle_filled(pos2(k, s.center().y), 12.0, Color32::WHITE);
    p.text(pos2(s.left() - 12.0, s.center().y), Align2::RIGHT_CENTER, if *on { tr("EIN", "ON") } else { tr("AUS", "OFF") }, FontId::proportional(15.0), MUTED());
    ui.add_space(4.0);
    if resp.clicked() {
        *on = !*on;
        return true;
    }
    false
}

/// Percent slider row.
pub fn pct_slider(ui: &mut egui::Ui, label: &str, v: &mut u8, min: u8, max: u8) -> bool {
    let mut ch = false;
    ui.horizontal(|ui| {
        form_label(ui, label);
        ch = ui.add(egui::Slider::new(v, min..=max).suffix(" %")).changed();
    });
    ch
}

/// Progress of a running job (spinner, text, bar). Returns true while busy.
pub fn busy_bar(ui: &mut egui::Ui, busy: Option<(&str, &str, f32)>) -> bool {
    let Some((_, text, frac)) = busy else { return false };
    card(ui, |ui| {
        // long texts wrap inside the card instead of widening the page
        let w = ui.available_width();
        ui.horizontal_top(|ui| {
            ui.spinner();
            ui.add(egui::Label::new(RichText::new(text).size(17.0)).wrap());
        });
        ui.add_space(4.0);
        ui.add(egui::ProgressBar::new(frac.clamp(0.0, 1.0)).fill(AMBER).desired_width(w).desired_height(8.0));
    });
    true
}

/// Message line (green for success, red for an error).
pub fn toast(ui: &mut egui::Ui, t: &Option<(String, bool)>) {
    if let Some((m, ok)) = t {
        ui.label(RichText::new(m).size(16.0).color(if *ok { GREEN } else { CORAL }));
    }
}

/// Zone colour chips used in zone lists (zone 1..4, multizone).
pub fn zone_color(z: u8) -> Color32 {
    match z {
        1 => AMBER,
        2 => SKY,
        3 => GREEN,
        4 => VIOLET,
        _ => CORAL,
    }
}

/// Small filled circle with the zone number.
pub fn zone_dot(ui: &mut egui::Ui, z: Option<u8>) {
    let (r, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
    match z {
        Some(z) => {
            ui.painter().circle_filled(r.center(), 12.0, zone_color(z));
            ui.painter().text(r.center(), Align2::CENTER_CENTER, z.to_string(), FontId::proportional(13.0), ON_AMBER);
        }
        None => {
            ui.painter().circle_stroke(r.center(), 11.0, Stroke::new(1.5_f32, LIGHT_GREY()));
        }
    }
}

/// "15 s", "5 Min.", "Unendlich" … for second values of the original's lists.
pub fn fmt_secs(s: u32) -> String {
    match s {
        0 => tr("Aus", "Off").into(),
        65533 => tr("Impuls 1 s, Pause 20 s", "Pulse 1 s, pause 20 s").into(),
        65534 => tr("Impuls jede Minute", "Pulse every minute").into(),
        65535 => tr("Unendlich", "Infinite").into(),
        s if s < 60 => format!("{s} s"),
        s if s % 60 == 0 => trf!("{} Min.", "{} min", s / 60),
        s => format!("{} min {} s", s / 60, s % 60),
    }
}

pub fn fmt_lux(l: u32) -> String {
    if l == 65535 { tr("Keine Tageslichtsteuerung", "No daylight control").into() } else { format!("{l} lx") }
}
