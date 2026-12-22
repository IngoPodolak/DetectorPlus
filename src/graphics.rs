// Hand-drawn vector graphics: app mark, detector and adapter icons, coverage
// diagram, signal bars, curves. Everything is painted, no bitmaps, and no
// brand logo is reproduced.

use crate::theme::*;
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Shape, Stroke, pos2, vec2};
use std::f32::consts::{PI, TAU};

/// Neutral app mark: a black tile with a detector dome seen from the side.
pub fn app_mark(p: &egui::Painter, rect: Rect) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.5;
    p.rect_filled(rect, 8.0, Color32::BLACK);
    p.rect_stroke(rect, 8.0, Stroke::new(1.0_f32, LINE()), egui::StrokeKind::Inside);
    let base = pos2(c.x, c.y - s * 0.25);
    p.line_segment([base + vec2(-s * 0.6, 0.0), base + vec2(s * 0.6, 0.0)], Stroke::new(s * 0.12, Color32::WHITE));
    arc(p, base, s * 0.42, 0.0, PI, Stroke::new(s * 0.12, AMBER));
}

/// The BLE-IR adapter: a small box with an IR lens and a radio mark.
pub fn adapter_icon(p: &egui::Painter, c: Pos2, col: Color32) {
    let r = Rect::from_center_size(c, vec2(30.0, 44.0));
    p.rect_filled(r, 7.0, CARD_HI());
    p.rect_stroke(r, 7.0, Stroke::new(1.5_f32, col), egui::StrokeKind::Inside);
    p.circle_filled(r.center_top() + vec2(0.0, 11.0), 5.0, CORAL.gamma_multiply(0.8));
    arc(p, r.center_bottom() + vec2(0.0, -10.0), 6.0, PI * 1.2, PI * 1.8, Stroke::new(1.5_f32, col));
    arc(p, r.center_bottom() + vec2(0.0, -10.0), 10.0, PI * 1.25, PI * 1.75, Stroke::new(1.5_f32, col));
}

pub fn arc(p: &egui::Painter, c: Pos2, r: f32, a0: f32, a1: f32, stroke: Stroke) {
    let n = 24;
    let pts: Vec<Pos2> = (0..=n)
        .map(|i| {
            let a = a0 + (a1 - a0) * i as f32 / n as f32;
            c + vec2(a.cos(), a.sin()) * r
        })
        .collect();
    p.add(Shape::line(pts, stroke));
}

/// Filled pie slice from angle a0 to a1 (radians, 0 = right, clockwise on screen).
pub fn pie(p: &egui::Painter, c: Pos2, r: f32, a0: f32, a1: f32, fill: Color32) {
    if r <= 0.5 {
        return;
    }
    let n = 32;
    let mut pts = vec![c];
    for i in 0..=n {
        let a = a0 + (a1 - a0) * i as f32 / n as f32;
        pts.push(c + vec2(a.cos(), a.sin()) * r);
    }
    // a fan is convex only for <= 180°, our sectors are 120°
    p.add(Shape::convex_polygon(pts, fill, Stroke::NONE));
}

/// Line icon of a ceiling detector with signal bars (list cards): a mounting
/// plate, the dome below it and up to three bars for the signal strength.
pub fn detector_line_icon(p: &egui::Painter, c: Pos2, col: Color32, rssi: i32) {
    let st = Stroke::new(1.8_f32, col);
    let plate = Rect::from_min_max(c + vec2(-18.0, -4.0), c + vec2(12.0, 4.0));
    p.rect_stroke(plate, 2.0, st, egui::StrokeKind::Middle);
    arc(p, c + vec2(-3.0, 4.0), 10.0, 0.0, PI, st);
    let bars = (((rssi + 100) as f32 / 15.0).clamp(1.0, 3.0)).round() as i32;
    for k in 0..3 {
        let x = c.x + 15.0 + k as f32 * 5.0;
        let h = 5.0 + k as f32 * 4.0;
        let col_k = if k < bars { col } else { col.gamma_multiply(0.25) };
        p.line_segment([pos2(x, c.y - 4.0), pos2(x, c.y - 4.0 - h)], Stroke::new(1.8_f32, col_k));
    }
}

/// Detector icon seen from below: a ring, a lens and lens facets.
pub fn detector_icon(p: &egui::Painter, c: Pos2, r: f32, accent: Color32, motion: bool) {
    p.circle_filled(c, r, CARD_HI());
    p.circle_stroke(c, r, Stroke::new(1.5_f32, accent));
    p.circle_filled(c, r * 0.55, CARD_HI());
    let facets = if motion { 6 } else { 8 };
    for i in 0..facets {
        let a = i as f32 / facets as f32 * TAU;
        p.line_segment([c, c + vec2(a.cos(), a.sin()) * r * 0.55], Stroke::new(1.0_f32, accent.gamma_multiply(0.6)));
    }
    p.circle_filled(c, r * 0.16, accent);
}

#[allow(dead_code)]
pub fn signal_bars(p: &egui::Painter, rect: Rect, rssi: i32) {
    // rssi -100..-40 dBm -> 0..4 bars
    let bars = (((rssi + 100) as f32 / 15.0).clamp(0.0, 4.0)).round() as i32;
    let w = rect.width() / 4.0;
    for i in 0..4 {
        let h = rect.height() * (i + 1) as f32 / 4.0;
        let r = Rect::from_min_max(pos2(rect.left() + i as f32 * w + 1.0, rect.bottom() - h), pos2(rect.left() + (i + 1) as f32 * w - 1.0, rect.bottom()));
        p.rect_filled(r, 1.5, if i < bars { MINT } else { LINE() });
    }
}

pub const SECTOR_COLORS: [Color32; 3] = [MINT, SKY, VIOLET];

/// Top-down coverage diagram: three 120° sectors (A, B, C) whose radius
/// follows the sensitivity of each sector.
pub fn coverage(p: &egui::Painter, rect: Rect, range_m: f32, sens: [u8; 3], scale_fn: impl Fn(u8) -> f32, light_on: bool) -> (Pos2, f32) {
    let c = rect.center();
    let max_r = rect.width().min(rect.height()) * 0.46;
    // grid rings every 5 m
    p.rect_filled(rect, 12.0, SIDEBAR());
    let px_per_m = max_r / range_m.max(1.0);
    let mut m = 5.0;
    while m <= range_m + 0.1 {
        p.circle_stroke(c, m * px_per_m, Stroke::new(1.0_f32, LINE()));
        p.text(c + vec2(m * px_per_m * 0.707 + 2.0, -m * px_per_m * 0.707), Align2::LEFT_BOTTOM, format!("{} m", m as i32), FontId::proportional(10.0), MUTED());
        m += 5.0;
    }
    for (i, s) in sens.iter().enumerate() {
        // sector A starts at the top (-90°)
        let a0 = -PI / 2.0 + i as f32 * TAU / 3.0;
        let a1 = a0 + TAU / 3.0;
        let r = max_r * scale_fn(*s);
        let col = SECTOR_COLORS[i];
        pie(p, c, r, a0, a1, col.gamma_multiply(0.22));
        arc(p, c, r, a0, a1, Stroke::new(2.0_f32, col));
        let mid = (a0 + a1) / 2.0;
        p.text(c + vec2(mid.cos(), mid.sin()) * (max_r * 0.5).max(r * 0.6), Align2::CENTER_CENTER, ["A", "B", "C"][i], FontId::proportional(16.0), col);
    }
    if light_on {
        p.circle_filled(c, 26.0, AMBER.gamma_multiply(0.25));
    }
    detector_icon(p, c, 14.0, if light_on { AMBER } else { MINT }, false);
    (c, px_per_m)
}

/// Small person marker used by the walk test.
pub fn person(p: &egui::Painter, at: Pos2, detected: bool) {
    let col = if detected { AMBER } else { TEXT() };
    p.circle_filled(at + vec2(0.0, -9.0), 4.5, col);
    p.rect_filled(Rect::from_center_size(at + vec2(0.0, 2.0), vec2(8.0, 12.0)), 3.0, col);
    if detected {
        p.circle_stroke(at, 16.0, Stroke::new(1.5_f32, AMBER));
    }
}

/// Padlock for protected detectors.
pub fn lock(p: &egui::Painter, c: Pos2, col: Color32) {
    arc(p, c + vec2(0.0, -2.0), 4.0, PI, TAU, Stroke::new(1.8_f32, col));
    p.rect_filled(Rect::from_center_size(c + vec2(0.0, 3.0), vec2(11.0, 8.0)), 2.0, col);
}

/// A light bulb drawn with simple shapes.
pub fn bulb(p: &egui::Painter, c: Pos2, r: f32, on: bool) {
    let col = if on { AMBER } else { LINE() };
    if on {
        for i in 0..8 {
            let a = i as f32 / 8.0 * TAU;
            p.line_segment([c + vec2(a.cos(), a.sin()) * r * 1.3, c + vec2(a.cos(), a.sin()) * r * 1.7], Stroke::new(2.0_f32, AMBER));
        }
    }
    p.circle_filled(c, r, col);
    p.rect_filled(Rect::from_center_size(c + vec2(0.0, r * 1.05), vec2(r * 0.8, r * 0.5)), 2.0, MUTED());
}

/// Thin line icons for the settings list cards (own drawings in the
/// original's thin-line style).
#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Bulb,
    Clock,
    Hvac,
    Radar,
    Sun,
    Button,
    Link,
    Scenes,
    Moon,
    Palette,
    Curve,
    Sliders,
    Walk,
    Info,
    Phone,
    Mail,
    Globe,
}

pub fn line_icon(p: &egui::Painter, c: Pos2, icon: Icon, col: Color32) {
    let s = Stroke::new(1.6_f32, col);
    let r = Rect::from_center_size;
    match icon {
        Icon::Bulb => {
            p.circle_stroke(c + vec2(0.0, -5.0), 11.0, s);
            for k in 0..3 {
                let y = c.y + 9.0 + k as f32 * 3.5;
                p.line_segment([pos2(c.x - 5.0, y), pos2(c.x + 5.0, y)], s);
            }
        }
        Icon::Clock => {
            p.circle_stroke(c, 14.0, s);
            p.line_segment([c, c + vec2(-6.0, -6.0)], s);
            p.line_segment([c + vec2(0.0, -14.0), c + vec2(0.0, -11.0)], s);
        }
        Icon::Hvac => {
            p.line_segment([c + vec2(-14.0, 4.0), c + vec2(14.0, 4.0)], s);
            for k in -1..=1 {
                let x = c.x + k as f32 * 6.0;
                p.add(Shape::line(
                    (0..=8).map(|i| pos2(x + ((i as f32) * 0.9).sin() * 1.8, c.y - 2.0 - i as f32 * 1.5)).collect(),
                    s,
                ));
                p.line_segment([pos2(x, c.y + 4.0), pos2(x + k as f32 * 3.0 + 1.0, c.y + 13.0)], s);
            }
        }
        Icon::Radar => {
            p.circle_filled(c + vec2(0.0, 8.0), 3.0, col);
            for k in 1..=3 {
                arc(p, c + vec2(0.0, 8.0), k as f32 * 6.5, -PI * 0.8, -PI * 0.2, s);
            }
        }
        Icon::Sun => {
            p.circle_stroke(c, 6.5, s);
            for i in 0..8 {
                let a = i as f32 / 8.0 * TAU;
                let d = vec2(a.cos(), a.sin());
                p.line_segment([c + d * 10.0, c + d * 14.0], s);
            }
        }
        Icon::Button => {
            p.rect_stroke(r(c, vec2(24.0, 30.0)), 4.0, s, egui::StrokeKind::Middle);
            p.rect_stroke(r(c, vec2(12.0, 16.0)), 2.0, s, egui::StrokeKind::Middle);
        }
        Icon::Link => {
            p.circle_stroke(c + vec2(-7.0, 0.0), 7.0, s);
            p.circle_stroke(c + vec2(7.0, 0.0), 7.0, s);
            p.circle_filled(c + vec2(-14.0, 10.0), 2.0, col);
            p.circle_filled(c + vec2(14.0, -10.0), 2.0, col);
        }
        Icon::Scenes => {
            p.rect_stroke(r(c + vec2(-4.0, 4.0), vec2(20.0, 16.0)), 3.0, s, egui::StrokeKind::Middle);
            p.line_segment([c + vec2(-8.0, -8.0), c + vec2(12.0, -8.0)], s);
            p.line_segment([c + vec2(12.0, -8.0), c + vec2(12.0, 6.0)], s);
            p.line_segment([c + vec2(-4.0, -12.0), c + vec2(16.0, -12.0)], s);
        }
        Icon::Moon => {
            arc(p, c, 13.0, PI * 0.35, PI * 1.65, s);
            arc(p, c + vec2(6.0, 0.0), 9.5, PI * 0.62, PI * 1.38, s);
        }
        Icon::Palette => {
            p.circle_stroke(c, 14.0, s);
            for (k, a) in [-2.2_f32, -1.4, -0.6].iter().enumerate() {
                p.circle_filled(c + vec2(a.cos(), a.sin()) * 8.0, 2.2 + k as f32 * 0.2, col);
            }
        }
        Icon::Curve => {
            p.line_segment([c + vec2(-14.0, 12.0), c + vec2(14.0, 12.0)], s);
            p.add(Shape::line((0..=20).map(|i| { let t = i as f32 / 20.0; pos2(c.x - 14.0 + t * 28.0, c.y + 10.0 - (t * PI).sin() * 20.0) }).collect(), s));
        }
        Icon::Sliders => {
            for (k, x) in [-0.3_f32, 0.4, -0.1].iter().enumerate() {
                let y = c.y - 9.0 + k as f32 * 9.0;
                p.line_segment([pos2(c.x - 14.0, y), pos2(c.x + 14.0, y)], s);
                p.circle_filled(pos2(c.x + x * 28.0, y), 3.5, CARD());
                p.circle_stroke(pos2(c.x + x * 28.0, y), 3.5, s);
            }
        }
        Icon::Walk => {
            p.circle_stroke(c + vec2(2.0, -11.0), 3.5, s);
            p.line_segment([c + vec2(1.0, -6.0), c + vec2(-1.0, 4.0)], s);
            p.line_segment([c + vec2(-1.0, 4.0), c + vec2(-7.0, 14.0)], s);
            p.line_segment([c + vec2(-1.0, 4.0), c + vec2(6.0, 14.0)], s);
            p.line_segment([c + vec2(-8.0, -1.0), c + vec2(0.0, -4.0)], s);
            p.line_segment([c + vec2(0.0, -4.0), c + vec2(8.0, 1.0)], s);
        }
        Icon::Info => {
            p.circle_stroke(c, 14.0, s);
            p.circle_filled(c + vec2(0.0, -6.0), 1.8, col);
            p.line_segment([c + vec2(0.0, -2.0), c + vec2(0.0, 7.0)], s);
        }
        Icon::Phone => {
            p.rect_stroke(r(c, vec2(16.0, 28.0)), 3.0, s, egui::StrokeKind::Middle);
            p.line_segment([c + vec2(-3.0, 10.0), c + vec2(3.0, 10.0)], s);
        }
        Icon::Mail => {
            let b = r(c, vec2(28.0, 20.0));
            p.rect_stroke(b, 2.0, s, egui::StrokeKind::Middle);
            p.line_segment([b.left_top(), c + vec2(0.0, 2.0)], s);
            p.line_segment([b.right_top(), c + vec2(0.0, 2.0)], s);
        }
        Icon::Globe => {
            p.circle_stroke(c, 14.0, s);
            p.line_segment([c + vec2(-14.0, 0.0), c + vec2(14.0, 0.0)], s);
            p.line_segment([c + vec2(0.0, -14.0), c + vec2(0.0, 14.0)], s);
            p.add(Shape::ellipse_stroke(c, vec2(6.5, 14.0), s));
        }
    }
}

/// Chevron "›" as a thin line, like the original's list cards.
pub fn chevron(p: &egui::Painter, c: Pos2, col: Color32, back: bool) {
    let d = if back { -1.0 } else { 1.0 };
    p.line_segment([c + vec2(-4.0 * d, -12.0), c + vec2(4.0 * d, 0.0)], Stroke::new(1.8_f32, col));
    p.line_segment([c + vec2(4.0 * d, 0.0), c + vec2(-4.0 * d, 12.0)], Stroke::new(1.8_f32, col));
}

/// Screwdriver-and-wrench mark of the floating tools button.
pub fn tools(p: &egui::Painter, c: Pos2, col: Color32) {
    let s = Stroke::new(2.0_f32, col);
    // screwdriver from top right to bottom left
    p.line_segment([c + vec2(13.0, -13.0), c + vec2(-3.0, 3.0)], s);
    p.add(Shape::convex_polygon(
        vec![c + vec2(-2.0, 1.0), c + vec2(1.0, 4.0), c + vec2(-9.0, 14.0), c + vec2(-14.0, 9.0)],
        Color32::TRANSPARENT,
        s,
    ));
    // wrench from top left to bottom right
    p.circle_stroke(c + vec2(-10.0, -10.0), 4.5, s);
    p.line_segment([c + vec2(-6.5, -6.5), c + vec2(8.0, 8.0)], s);
    p.circle_stroke(c + vec2(11.0, 11.0), 3.5, s);
}

/// Amber "X" of the open tools button, turned by `turn` (0..1 = 0..90°).
pub fn close_mark(p: &egui::Painter, c: Pos2, r: f32, turn: f32, col: Color32) {
    let s = Stroke::new(2.4_f32, col);
    let a = PI / 4.0 + turn * PI / 2.0;
    for k in 0..2 {
        let ang = a + k as f32 * PI / 2.0;
        let d = vec2(ang.cos(), ang.sin()) * r;
        p.line_segment([c - d, c + d], s);
    }
}

/// Line pictograms that can be scaled (`k` = 1.0 is about 24 px), used by
/// the tools menu and the start page, so they can grow under the pointer.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pic {
    Check,
    Wrench,
    Horn,
    Doc,
    DocT,
    DocUp,
    Knob,
    Gear,
    Dome,
    Remote,
    Flask,
    Sun,
    Bulb,
    Book,
    Info,
    Cloud,
    Home,
}

pub fn pictogram(p: &egui::Painter, c: Pos2, pic: Pic, col: Color32, k: f32) {
    let s = Stroke::new(1.5 * k.max(0.8), col);
    let v = |x: f32, y: f32| c + vec2(x * k, y * k);
    let rr = |cx: f32, cy: f32, w: f32, h: f32| Rect::from_center_size(v(cx, cy), vec2(w * k, h * k));
    match pic {
        Pic::Check => {
            p.rect_stroke(rr(0.0, 0.0, 18.0, 18.0), 2.0 * k, s, egui::StrokeKind::Middle);
            p.line(vec![v(-5.0, 0.0), v(-1.0, 4.0), v(6.0, -4.0)], s);
        }
        Pic::Wrench => {
            // ring with an open jaw towards the top left
            let jaw = PI * 1.25;
            arc(p, v(-5.0, -5.0), 5.5 * k, jaw + 0.95, jaw - 0.95 + TAU, s);
            // the two jaw tips
            for side in [-1.0f32, 1.0] {
                let a = jaw + side * 0.95;
                let tip = v(-5.0 + a.cos() * 5.5, -5.0 + a.sin() * 5.5);
                p.line_segment([tip, tip + vec2(-2.2 * k, -2.2 * k)], s);
            }
            p.line_segment([v(-1.5, -1.5), v(8.0, 8.0)], s);
            p.circle_filled(v(8.0, 8.0), 1.8 * k, col);
        }
        Pic::Horn => {
            p.add(Shape::convex_polygon(vec![v(-9.0, -3.0), v(-3.0, -3.0), v(7.0, -9.0), v(7.0, 9.0), v(-3.0, 3.0), v(-9.0, 3.0)], Color32::TRANSPARENT, s));
            p.line_segment([v(-5.0, 3.0), v(-3.0, 10.0)], s);
            arc(p, v(7.0, 0.0), 4.0 * k, -PI / 2.0, PI / 2.0, s);
        }
        Pic::Doc | Pic::DocT | Pic::DocUp => {
            p.add(Shape::convex_polygon(vec![v(-7.0, -10.0), v(3.0, -10.0), v(8.0, -5.0), v(8.0, 10.0), v(-7.0, 10.0)], Color32::TRANSPARENT, s));
            p.line_segment([v(3.0, -10.0), v(3.0, -5.0)], s);
            p.line_segment([v(3.0, -5.0), v(8.0, -5.0)], s);
            match pic {
                Pic::DocT => {
                    p.line_segment([v(-3.5, -1.0), v(4.5, -1.0)], s);
                    p.line_segment([v(0.5, -1.0), v(0.5, 6.0)], s);
                }
                Pic::DocUp => {
                    p.line_segment([v(0.5, 6.0), v(0.5, -2.0)], s);
                    p.line(vec![v(-3.0, 1.5), v(0.5, -2.0), v(4.0, 1.5)], s);
                }
                _ => {}
            }
        }
        Pic::Knob => {
            arc(p, c, 10.0 * k, PI * 0.75, PI * 2.25, s);
            for x in [-4.0, 0.0, 4.0] {
                p.line_segment([v(x, -5.0), v(x, 5.0)], s);
            }
            p.circle_filled(v(-4.0, 2.0), 1.6 * k, col);
            p.circle_filled(v(0.0, -2.0), 1.6 * k, col);
            p.circle_filled(v(4.0, 1.0), 1.6 * k, col);
        }
        Pic::Gear => {
            p.circle_stroke(c, 4.0 * k, s);
            let teeth: Vec<Pos2> = (0..32)
                .map(|i| {
                    let a = i as f32 / 32.0 * TAU;
                    let r = if (i / 2) % 2 == 0 { 10.0 } else { 7.5 };
                    v(a.cos() * r, a.sin() * r)
                })
                .collect();
            p.add(Shape::closed_line(teeth, s));
        }
        Pic::Dome => {
            p.line_segment([v(-12.0, 2.0), v(12.0, 2.0)], s);
            arc(p, v(0.0, 2.0), 8.0 * k, PI, TAU, s);
            p.circle_stroke(v(0.0, 3.5), 2.5 * k, s);
        }
        Pic::Remote => {
            p.rect_stroke(rr(0.0, -2.0, 11.0, 16.0), 2.5 * k, s, egui::StrokeKind::Middle);
            p.circle_filled(v(0.0, -6.0), 1.6 * k, col);
            p.line_segment([v(0.0, 6.0), v(0.0, 11.0)], s);
        }
        Pic::Flask => {
            p.line(vec![v(-3.0, -10.0), v(-3.0, -3.0), v(-9.0, 9.0), v(9.0, 9.0), v(3.0, -3.0), v(3.0, -10.0)], s);
            p.line_segment([v(-5.0, -10.0), v(5.0, -10.0)], s);
            p.line_segment([v(-6.0, 3.0), v(6.0, 3.0)], s);
        }
        Pic::Sun => {
            p.circle_stroke(c, 4.5 * k, s);
            for i in 0..8 {
                let a = i as f32 / 8.0 * TAU;
                let d = vec2(a.cos(), a.sin());
                p.line_segment([c + d * 8.0 * k, c + d * 11.0 * k], s);
            }
        }
        Pic::Bulb => {
            p.circle_stroke(v(0.0, -3.0), 7.5 * k, s);
            p.line_segment([v(-3.5, 7.0), v(3.5, 7.0)], s);
            p.line_segment([v(-2.5, 10.0), v(2.5, 10.0)], s);
        }
        Pic::Book => {
            p.line(vec![v(0.0, -7.0), v(-10.0, -9.0), v(-10.0, 8.0), v(0.0, 10.0), v(10.0, 8.0), v(10.0, -9.0), v(0.0, -7.0), v(0.0, 10.0)], s);
        }
        Pic::Info => {
            p.circle_stroke(c, 10.0 * k, s);
            p.circle_filled(v(0.0, -5.0), 1.5 * k, col);
            p.line_segment([v(0.0, -1.5), v(0.0, 6.0)], s);
        }
        Pic::Cloud => {
            arc(p, v(-4.0, 1.0), 5.5 * k, PI * 0.5, PI * 1.6, s);
            arc(p, v(2.0, -2.0), 7.0 * k, PI * 1.1, PI * 2.0, s);
            arc(p, v(7.0, 3.0), 4.0 * k, -PI * 0.5, PI * 0.5, s);
            p.line_segment([v(-4.0, 6.5), v(7.0, 7.0)], s);
        }
        Pic::Home => {
            p.line(vec![v(-10.0, -1.0), v(0.0, -10.0), v(10.0, -1.0)], s);
            p.line(vec![v(-7.0, -3.0), v(-7.0, 9.0), v(7.0, 9.0), v(7.0, -3.0)], s);
            p.rect_stroke(rr(0.0, 5.0, 5.0, 8.0), 0.0, s, egui::StrokeKind::Middle);
        }
    }
}

/// Pictogram of a tools-menu entry, by the entry's key.
pub fn tool_pic(key: &str) -> Pic {
    match key {
        "tools:test" => Pic::Check,
        "tools:maintenance" => Pic::Wrench,
        "tools:notifications" => Pic::Horn,
        "tools:manual" => Pic::Doc,
        "tools:savetemplate" => Pic::DocT,
        "tools:applytemplate" => Pic::DocUp,
        "tools:resetdali" => Pic::Knob,
        "tools:factory" => Pic::Gear,
        _ => Pic::Info,
    }
}

/// A light running around a rounded frame: the comet tail of the selected
/// detector card (the original turns a frame around the chosen detector).
/// The Detector+ app icon (dark rounded square, amber detector dome with two
/// detection waves and a white plus), drawn at `size`×`size` pixels. Used for
/// the window and the installer packages.
pub fn app_icon(size: u32) -> image::RgbaImage {
    let s = 256.0 / size as f32;
    let amber = [0xff, 0xc7, 0x3c];
    let seg = |px: f32, py: f32, a: (f32, f32), b: (f32, f32)| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let t = (((px - a.0) * dx + (py - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        ((px - a.0 - t * dx).powi(2) + (py - a.1 - t * dy).powi(2)).sqrt()
    };
    // which layers cover one sample point (in 256-units)
    let layers = |x: f32, y: f32| -> [bool; 5] {
        // rounded square
        let (qx, qy) = ((x - 128.0).abs() - 72.0, (y - 128.0).abs() - 72.0);
        let out = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0);
        let bg = out <= 56.0 && (0.0..256.0).contains(&x) && (0.0..256.0).contains(&y);
        let (cx, cy) = (x - 128.0, y - 92.0);
        let d = (cx * cx + cy * cy).sqrt();
        let dome = cy >= 0.0 && d <= 66.0;
        let ang = cy.atan2(cx).to_degrees();
        let arc = |r: f32| {
            let end = |a: f32| (128.0 + r * a.to_radians().cos(), 92.0 + r * a.to_radians().sin());
            ((30.0..=150.0).contains(&ang) && (d - r).abs() <= 6.0) || {
                let (e1, e2) = (end(30.0), end(150.0));
                ((x - e1.0).powi(2) + (y - e1.1).powi(2)).sqrt() <= 6.0 || ((x - e2.0).powi(2) + (y - e2.1).powi(2)).sqrt() <= 6.0
            }
        };
        let plus = seg(x, y, (210.0, 26.0), (210.0, 62.0)) <= 5.0 || seg(x, y, (192.0, 44.0), (228.0, 44.0)) <= 5.0;
        [bg, dome, arc(90.0), arc(114.0), plus]
    };
    let colors: [([u8; 3], f32); 5] = [([0x1a, 0x1a, 0x1a], 1.0), (amber, 1.0), (amber, 1.0), (amber, 0.55), ([0xff, 0xff, 0xff], 1.0)];
    let n = 4;
    image::RgbaImage::from_fn(size, size, |px, py| {
        let mut cov = [0.0f32; 5];
        for i in 0..n {
            for j in 0..n {
                let x = (px as f32 + (i as f32 + 0.5) / n as f32) * s;
                let y = (py as f32 + (j as f32 + 0.5) / n as f32) * s;
                for (k, on) in layers(x, y).iter().enumerate() {
                    if *on {
                        cov[k] += 1.0 / (n * n) as f32;
                    }
                }
            }
        }
        // paint the layers over each other ("over" blending)
        let (mut r, mut g, mut b, mut a) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for (k, (c, op)) in colors.iter().enumerate() {
            let al = cov[k] * op;
            r = c[0] as f32 * al + r * (1.0 - al);
            g = c[1] as f32 * al + g * (1.0 - al);
            b = c[2] as f32 * al + b * (1.0 - al);
            a = al + a * (1.0 - al);
        }
        let un = |v: f32| if a > 0.0 { (v / a).round().clamp(0.0, 255.0) as u8 } else { 0 };
        image::Rgba([un(r), un(g), un(b), (a * 255.0).round() as u8])
    })
}

pub fn running_frame(p: &egui::Painter, r: Rect, radius: f32, phase: f32, col: Color32) {
    // points along the rounded rectangle, evenly spaced
    let rr = radius.min(r.width() / 2.0).min(r.height() / 2.0);
    let mut pts: Vec<Pos2> = Vec::new();
    let corners = [(r.right_top() + vec2(-rr, rr), -PI / 2.0), (r.right_bottom() + vec2(-rr, -rr), 0.0), (r.left_bottom() + vec2(rr, -rr), PI / 2.0), (r.left_top() + vec2(rr, rr), PI)];
    for (cc, a0) in corners {
        for i in 0..=12 {
            let a = a0 + i as f32 / 12.0 * PI / 2.0;
            pts.push(cc + vec2(a.cos(), a.sin()) * rr);
        }
    }
    // resample by length
    let mut len = vec![0.0f32];
    for i in 1..=pts.len() {
        let a = pts[i - 1];
        let b = pts[i % pts.len()];
        len.push(len[i - 1] + a.distance(b));
    }
    let total = *len.last().unwrap();
    let at = |d: f32| -> Pos2 {
        let d = d.rem_euclid(total);
        let i = len.iter().position(|&l| l > d).unwrap_or(1).max(1);
        let (a, b) = (pts[(i - 1) % pts.len()], pts[i % pts.len()]);
        let t = (d - len[i - 1]) / (len[i] - len[i - 1]).max(0.001);
        a + (b - a) * t
    };
    // two comets opposite each other, fading tails
    for start in [phase * total, phase * total + total / 2.0] {
        let tail = total * 0.3;
        let n = 40;
        for j in 0..n {
            let f0 = j as f32 / n as f32;
            let f1 = (j + 1) as f32 / n as f32;
            let a = at(start - tail * (1.0 - f0));
            let b = at(start - tail * (1.0 - f1));
            p.line_segment([a, b], Stroke::new(1.2 + 2.8 * f1, col.gamma_multiply(f1 * f1)));
        }
        p.circle_filled(at(start), 2.6, col);
    }
}

/// Colour for a correlated colour temperature, for previews only.
pub fn kelvin_color(k: u32) -> Color32 {
    let t = ((k as f32 - 1800.0) / (6500.0 - 1800.0)).clamp(0.0, 1.0);
    let warm = (255.0, 170.0, 80.0);
    let cold = (190.0, 215.0, 255.0);
    Color32::from_rgb(
        (warm.0 + (cold.0 - warm.0) * t) as u8,
        (warm.1 + (cold.1 - warm.1) * t) as u8,
        (warm.2 + (cold.2 - warm.2) * t) as u8,
    )
}

