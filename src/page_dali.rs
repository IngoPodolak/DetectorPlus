// DALI settings tab, zone commissioning and DALI fine-tuning (see MECHANICS.md).
// Broadcast / zone light settings (spec B 7.2), "Melder- und
// Beleuchtungsmodus" (B 7.3), zone commissioning with assignment, multizone
// and the Comfort relays (B 5, B 7.4), and the DALI items of the
// fine-tuning tab (A6). Every change goes to the detector as a job (flows.rs);
// several jobs in a row run one after the other (each starts from the state
// the previous one left).

use crate::detector::{FADE_RATE, FADE_TIME_S, HVAC_OFF, Kind, LUX, TIMER_DALI, Tab};
use crate::flows::{Block, Flow};
use crate::graphics::Icon;
use crate::pages::{Card, PageCtx, Pages};
use crate::sensor::*;
use crate::theme::{AMBER, CORAL, ON_AMBER, card_frame};
use crate::widgets::{self, HeaderAction};
use eframe::egui::{self, RichText, Stroke, vec2};
use std::collections::{BTreeSet, VecDeque};

const OP: &str = "dali:job";
/// Switch-off delay of the orientation light (0 = off, 65535 = infinite).
const ORIENT_DELAY: &[u32] = &[0, 15, 30, 60, 120, 300, 600, 900, 1200, 1500, 1800, 2100, 2400, 2700, 3000, 3300, 3600, 4500, 5400, 7200, 65535];
/// HVAC switch-on delay (HvacOnParameterValues).
const HVAC_ON_S: &[u32] = &[120, 180, 240, 300];
/// Cut-off switch-off delay (SwitchOffDelayStandbyValues).
const STDBY_S: &[u32] = &[15, 30, 120, 300, 600, 900, 1200, 1500, 1800, 2100, 2400, 2700, 3000, 3300, 3600, 4500, 5400, 7200];

// ------------------------------------------------------------ helpers ----

/// Percent -> DALI arc level (value = % × 2.54, 254 max).
fn pct_to_level(p: u8) -> u8 {
    ((p.min(100) as f32) * 2.54).round().min(254.0) as u8
}

/// DALI arc level -> percent (0 stays 0, any other level at least 1 %).
fn level_to_pct(l: u8) -> u8 {
    if l == 0 { 0 } else { ((l.min(254) as f32 / 2.54).round() as u8).clamp(1, 100) }
}

fn dec(x: f32) -> String {
    format!("{x}").replace('.', ",")
}

/// DALI fade time index 0..15 (0 = no fade).
fn fade_time_text(k: u8) -> String {
    if k == 0 { "Keine".into() } else { format!("{} s", dec(FADE_TIME_S[(k as usize - 1).min(14)])) }
}

/// DALI fade rate index 1..15.
fn fade_rate_text(k: u8) -> String {
    format!("{} Schritte/s", dec(FADE_RATE[(k.clamp(1, 15) - 1) as usize]))
}

fn plural(n: usize, one: &str, many: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {many}") }
}

fn max_zones(kind: Kind) -> u8 {
    if kind == Kind::DaliComfort { 4 } else { 3 }
}

fn mode_text(d: &SensorData) -> String {
    format!("{} · {}", if d.zones_mode() { "Zonen" } else { "Broadcast" }, if d.llm() { "Lichtstärkespeicher" } else { "Tageslichtsteuerung" })
}

/// The light settings of one zone record (spec B 7.2).
#[derive(Clone, Copy, PartialEq, Debug, Default)]
struct LightVals {
    lux: u16,
    turn_on: u8,
    auto_on: bool,
    overexp: bool,
    off_delay: u16,
    orient_lvl: u8,
    orient_delay: u16,
}

impl LightVals {
    fn read(d: &SensorData, z: usize) -> Self {
        LightVals {
            lux: d.z16(z, Z_SETPOINT),
            turn_on: d.z8(z, Z_TURNON_LVL),
            auto_on: d.zbit(z, ZF_AUTO_ON),
            overexp: d.zbit(z, ZF_OVEREXP),
            off_delay: d.z16(z, Z_T_OFF),
            orient_lvl: d.z8(z, Z_ORIENT_LVL),
            orient_delay: d.z16(z, Z_T_ORIENT),
        }
    }
    /// The switch-on level is written only without daylight control (or when forced).
    fn write(&self, d: &mut SensorData, z: usize, force_turn_on: bool) {
        d.set_z16(z, Z_SETPOINT, self.lux);
        if self.lux == NO_LUX || force_turn_on {
            d.set_z8(z, Z_TURNON_LVL, self.turn_on);
        }
        d.set_zbit(z, ZF_AUTO_ON, self.auto_on);
        d.set_zbit(z, ZF_OVEREXP, self.overexp);
        d.set_z16(z, Z_T_OFF, self.off_delay);
        d.set_z8(z, Z_ORIENT_LVL, self.orient_lvl);
        d.set_z16(z, Z_T_ORIENT, self.orient_delay);
    }
}

/// Common DALI parameters as the page edits them (percent; "last level" = 255).
#[derive(Clone, Copy, PartialEq, Debug, Default)]
struct ParamVals {
    max: u8,
    min: u8,
    power_last: bool,
    power: u8,
    fail_last: bool,
    fail: u8,
    fade_time: u8,
    fade_rate: u8,
}

impl ParamVals {
    fn from(c: &DaliCommon) -> Self {
        ParamVals {
            max: level_to_pct(c.max),
            min: level_to_pct(c.min),
            power_last: c.power_on == 255,
            power: if c.power_on == 255 { 100 } else { level_to_pct(c.power_on) },
            fail_last: c.sys_fail == 255,
            fail: if c.sys_fail == 255 { 100 } else { level_to_pct(c.sys_fail) },
            fade_time: c.fade_time.min(15),
            fade_rate: c.fade_rate.clamp(1, 15),
        }
    }
    /// Levels whose percent was not touched keep their exact DALI value.
    fn to(&self, o: &DaliCommon) -> DaliCommon {
        let lvl = |p: u8, orig: u8| if orig != 255 && level_to_pct(orig) == p { orig } else { pct_to_level(p) };
        DaliCommon {
            max: lvl(self.max, o.max),
            min: lvl(self.min, o.min),
            power_on: if self.power_last { 255 } else { lvl(self.power, o.power_on) },
            sys_fail: if self.fail_last { 255 } else { lvl(self.fail, o.sys_fail) },
            fade_time: if self.fade_time == o.fade_time.min(15) { o.fade_time } else { self.fade_time },
            fade_rate: if self.fade_rate == o.fade_rate.clamp(1, 15) { o.fade_rate } else { self.fade_rate },
            ext_fade: o.ext_fade,
        }
    }
    fn valid(&self) -> bool {
        self.min <= self.max
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Rel {
    Hvac,
    Cutoff,
    Light230,
}

impl Rel {
    fn func(self) -> u8 {
        match self {
            Rel::Hvac => RELAY_HVAC,
            Rel::Cutoff => RELAY_STANDBY,
            Rel::Light230 => RELAY_LIGHTING,
        }
    }
}

fn relay_fn_name(f: u8) -> &'static str {
    match f {
        RELAY_HVAC => "HLK",
        RELAY_STANDBY => "Cut-Off",
        RELAY_LIGHTING => "230V-Beleuchtung",
        _ => "eine andere Funktion",
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum RelayChoice {
    #[default]
    Unused,
    Internal,
    External(u8),
}

/// External relay device of this function (short address 0..63).
fn ext_sa(d: &SensorData, r: Rel) -> Option<u8> {
    let sa = match r {
        Rel::Hvac => d.hvac_sa,
        Rel::Cutoff => d.cutoff_sa,
        Rel::Light230 => 255,
    };
    (sa < 64).then_some(sa)
}

fn relay_choice(d: &SensorData, r: Rel) -> RelayChoice {
    if d.relay() == r.func() {
        RelayChoice::Internal
    } else if let Some(sa) = ext_sa(d, r) {
        RelayChoice::External(sa)
    } else {
        RelayChoice::Unused
    }
}

fn relay_text(c: RelayChoice) -> String {
    match c {
        RelayChoice::Unused => "Nicht verwendet".into(),
        RelayChoice::Internal => "Internes Relais".into(),
        RelayChoice::External(sa) => format!("Externes Relais A{sa}"),
    }
}

fn relay_lines(d: &SensorData, r: Rel) -> Vec<String> {
    let ch = relay_choice(d, r);
    let mut v = vec![relay_text(ch)];
    if ch != RelayChoice::Unused {
        match r {
            Rel::Hvac => v.push(format!("Ein nach {} · Aus nach {}", widgets::fmt_secs(d.u16(UC_HVAC_ON) as u32), widgets::fmt_secs(d.u16(UC_HVAC_OFF) as u32))),
            Rel::Cutoff => v.push(format!("Ausschaltverzögerung {}", widgets::fmt_secs(d.u16(UC_STDBY) as u32))),
            Rel::Light230 => v.push(format!("{} · {}", widgets::fmt_lux(d.z16(5, Z_SETPOINT) as u32), widgets::fmt_secs(d.z16(5, Z_T_OFF) as u32))),
        }
    }
    v
}

/// Lux / delay summary of a zone.
fn light_short(d: &SensorData, z: usize) -> String {
    let delay = widgets::fmt_secs(d.z16(z, Z_T_OFF) as u32);
    if d.llm() { format!("Ausschaltverzögerung {delay}") } else { format!("{} · {delay}", widgets::fmt_lux(d.z16(z, Z_SETPOINT) as u32)) }
}

fn behaviour_text(d: &SensorData, z: usize) -> &'static str {
    if d.zbit(z, ZF_AUTO_ON) { "Geräte ein- und ausschalten" } else { "Geräte nur ausschalten" }
}

/// "EIN x lx, AUS y lx" or "Nicht feinabgestimmt" (desk calibration).
fn desk_line(d: &SensorData, z: usize) -> String {
    let day = d.z16(z, Z_DAYLIGHT) as u32;
    let max = d.z16(z, Z_DESK_MAX) as u32;
    if day == 0 && max == 0 { "Nicht feinabgestimmt".into() } else { format!("EIN {} lx, AUS {day} lx", (day + max).min(65535)) }
}

/// Lux at the desk with lights off / on: both 0..65535, ON ≥ OFF.
fn desk_values(off: &str, on: &str) -> Result<(u16, u16), String> {
    let p = |s: &str| s.trim().parse::<u32>().ok().filter(|v| *v <= 65535);
    let (Some(a), Some(b)) = (p(off), p(on)) else { return Err("Gib Werte von 0 bis 65535 lx ein.".into()) };
    if b < a {
        return Err(format!("Der Wert bei eingeschalteten Leuchten muss mindestens {a} lx sein."));
    }
    Ok((a as u16, b as u16))
}

/// Device works as an external relay (not a luminaire).
fn is_relay_dev(d: &SensorData, sa: u8) -> bool {
    sa == d.hvac_sa || sa == d.cutoff_sa
}

fn luminaires(d: &SensorData) -> impl Iterator<Item = &BusDevice> {
    d.devices.iter().filter(move |x| !is_relay_dev(d, x.sa))
}

/// Zone of a device as the commissioning shows it: removed devices (overlay)
/// and devices in a zone above the chosen count are free.
fn eff_zone(overlay: &BTreeSet<u8>, count: u8, x: &BusDevice) -> Option<u8> {
    if overlay.contains(&x.sa) {
        return None;
    }
    x.zone.filter(|z| *z >= 1 && *z <= count)
}

fn unassigned(d: &SensorData, overlay: &BTreeSet<u8>, count: u8) -> Vec<u8> {
    luminaires(d).filter(|x| eff_zone(overlay, count, x).is_none()).map(|x| x.sa).collect()
}

fn zone_count(d: &SensorData, overlay: &BTreeSet<u8>, count: u8, z: u8) -> usize {
    luminaires(d).filter(|x| eff_zone(overlay, count, x) == Some(z)).count()
}

fn restore_backup(d: &mut SensorData) {
    for (z, lux, lvl) in std::mem::take(&mut d.backup) {
        d.set_z16(z, Z_SETPOINT, lux);
        d.set_z8(z, Z_TURNON_LVL, lvl);
    }
}

/// SetUserConfigUpdates after the assignment (spec B 5.4).
fn finish_commissioning(d: &mut SensorData, count: u8, llm: bool) {
    restore_backup(d);
    if count == 1 {
        d.set_z16(1, Z_DESK_FACTOR, 90);
    }
    d.set_zones_configuration(true, llm);
}

/// Only one zone in use: its desk values go to zone 1, desk factor 90 %.
fn single_zone_rule(d: &mut SensorData, z: usize) {
    if z != 1 {
        let day = d.z16(z, Z_DAYLIGHT);
        let max = d.z16(z, Z_DESK_MAX);
        if day != 0 {
            d.set_z16(1, Z_DAYLIGHT, day);
        }
        if max != 0 {
            d.set_z16(1, Z_DESK_MAX, max);
        }
    }
    d.set_z16(1, Z_DESK_FACTOR, 90);
}

fn card(icon: Icon, title: &str, lines: Vec<String>, key: &str) -> Card {
    Card { icon, title: title.into(), lines, key: key.into() }
}

/// Cards of the DALI module on a dashboard tab.
fn cards_for(tab: Tab, kind: Kind, d: &SensorData) -> Vec<Card> {
    if !matches!(kind, Kind::DaliStandard | Kind::DaliComfort) {
        return Vec::new();
    }
    let comfort = kind == Kind::DaliComfort;
    let mut v = Vec::new();
    match tab {
        Tab::DaliSettings => {
            if d.zones_mode() {
                let used = d.used_zones();
                for &z in &used {
                    v.push(card(Icon::Bulb, &format!("Zone {z}"), vec![plural(d.zones.in_zone[z - 1] as usize, "Gerät", "Geräte"), light_short(d, z)], &format!("dali:zone:{z}")));
                }
                let total: usize = d.zones.in_zone.iter().map(|n| *n as usize).sum();
                v.push(card(Icon::Link, "Zonen bearbeiten", vec![format!("{} · {}", plural(used.len(), "Zone", "Zonen"), plural(total, "Leuchte", "Leuchten"))], "dali:zones"));
                if comfort {
                    let muz = d.zones.in_muz as usize;
                    v.push(card(Icon::Scenes, "Multizone", vec![if muz == 0 { "Nicht verwendet".into() } else { plural(muz, "Gerät", "Geräte") }], "dali:muz"));
                    if used.len() > 1 {
                        v.push(card(Icon::Curve, "Zoneneinstellungen kopieren", vec!["Einstellungen einer Zone übernehmen".into()], "dali:copy"));
                    }
                }
            } else {
                v.push(card(Icon::Bulb, "Beleuchtung", vec![light_short(d, 1), behaviour_text(d, 1).into()], "dali:bc"));
            }
            if comfort {
                v.push(card(Icon::Hvac, "HLK", relay_lines(d, Rel::Hvac), "dali:hvac"));
                v.push(card(Icon::Clock, "Cut-Off", relay_lines(d, Rel::Cutoff), "dali:cutoff"));
                v.push(card(Icon::Bulb, "230V-Beleuchtung", relay_lines(d, Rel::Light230), "dali:230v"));
            }
            v.push(card(Icon::Radar, "Melder- und Beleuchtungsmodus", vec![mode_text(d)], "dali:mode"));
        }
        Tab::FineTuning => {
            if d.zones_mode() && !d.llm() {
                let mut lines: Vec<String> = d.used_zones().into_iter().map(|z| format!("Zone {z}: {}", desk_line(d, z))).collect();
                if lines.is_empty() {
                    lines.push("Keine Zone mit Leuchten".into());
                }
                v.push(card(Icon::Sun, "Luxwert auf Arbeitsfläche", lines, "dali:desk"));
            }
            if !d.llm() {
                v.push(card(Icon::Curve, "Tageslichtsteuerung beim manuellen Dimmen", vec![if d.bit(UC_DALI_FUNC2, D2_DYN_SETPOINT) { "EIN".into() } else { "AUS".into() }], "dali:dimdlc"));
            }
            let c = d.common;
            v.push(card(
                Icon::Sliders,
                "DALI-Einstellungen",
                vec![format!("Maximum {} % · Minimum {} %", level_to_pct(c.max), level_to_pct(c.min)), format!("Überblendzeit {}", fade_time_text(c.fade_time))],
                "dali:params",
            ));
        }
        _ => {}
    }
    v
}

/// Confirmation box in the page (the original's popups).
fn popup_card(ui: &mut egui::Ui, title: &str, text: &str, yes: &str, no: Option<&str>, enabled: bool) -> Option<bool> {
    let mut r = None;
    card_frame().stroke(Stroke::new(2.0_f32, AMBER)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(title).size(19.0).strong());
        ui.add_space(4.0);
        ui.label(RichText::new(text).size(16.0));
        ui.add_space(10.0);
        ui.add_enabled_ui(enabled, |ui| {
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new(RichText::new(yes).size(16.0).color(ON_AMBER)).fill(AMBER).corner_radius(22.0).min_size(vec2(160.0, 40.0))).clicked() {
                    r = Some(true);
                }
                if let Some(n) = no {
                    if widgets::grey_button(ui, n) {
                        r = Some(false);
                    }
                }
            });
        });
    });
    ui.add_space(8.0);
    r
}

/// u16 seconds field of the UserConfig as a drop-down.
fn combo16(ui: &mut egui::Ui, id: &str, label: &str, d: &mut SensorData, off: usize, opts: &[u32], fmt: fn(u32) -> String) {
    let mut v = d.u16(off) as u32;
    if widgets::combo(ui, id, label, &mut v, opts, fmt) {
        d.set_u16(off, v as u16);
    }
}

fn error_line(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(16.0).color(CORAL));
}

// -------------------------------------------------------------- pages ----

#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    /// Light settings of a zone (broadcast = zone 1).
    Light(usize),
    Mode,
    /// Commissioning: number of zones.
    Count,
    /// Commissioning: zone tiles.
    Overview,
    /// Commissioning: luminaires of one zone.
    Assign(u8),
    Muz,
    Relay(Rel),
    Copy,
    Desk,
    DeskZone(usize),
    Dimming,
    Params,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Popup {
    ModeWarn,
    LastZone(u8),
    Unassigned(usize),
    EmptyZone(u8),
    CancelComm,
    RelayConflict(u8),
}

/// How the data of a queued job is made from the state at its start.
#[derive(Clone, Debug)]
enum Patch {
    Keep,
    Uc(Vec<u8>),
    Data(Box<SensorData>),
    Finish { count: u8, llm: bool },
    Restore,
    SingleZone(usize),
    ZonesConfig { enable: bool, llm: bool },
}

impl Patch {
    fn apply(&self, d: &SensorData) -> SensorData {
        let mut n = d.clone();
        match self {
            Patch::Keep => {}
            Patch::Uc(uc) => n.uc = uc.clone(),
            Patch::Data(x) => n = (**x).clone(),
            Patch::Finish { count, llm } => finish_commissioning(&mut n, *count, *llm),
            Patch::Restore => restore_backup(&mut n),
            Patch::SingleZone(z) => single_zone_rule(&mut n, *z),
            Patch::ZonesConfig { enable, llm } => n.set_zones_configuration(*enable, *llm),
        }
        n
    }
}

/// What happens when all queued jobs succeeded.
#[derive(Clone, Copy, PartialEq, Debug)]
enum After {
    Nothing,
    Pop,
    Top,
    Push(Page),
    DecCount,
}

#[derive(Default)]
pub struct DaliPages {
    stack: Vec<Page>,
    steps: VecDeque<(Flow, Patch)>,
    after: Option<(After, String)>,
    waiting: bool,
    popup: Option<Popup>,
    // light page
    lv: LightVals,
    also: [bool; 5],
    // mode page
    m_zones: bool,
    m_llm: bool,
    // commissioning
    comm: bool,
    count: u8,
    llm: bool,
    base: Option<SensorData>,
    overlay: BTreeSet<u8>,
    // assign / multizone page
    sel: BTreeSet<u8>,
    orig: BTreeSet<u8>,
    lit: BTreeSet<u8>,
    // relay pages
    rchoice: RelayChoice,
    relay_on: bool,
    ed: Option<SensorData>,
    // copy page
    src: usize,
    targets: [bool; 5],
    // desk page
    off_txt: String,
    on_txt: String,
    // dimming
    dim: bool,
    // DALI parameters
    pv: ParamVals,
}

impl DaliPages {
    fn ccount(&self) -> u8 {
        if self.comm { self.count } else { 4 }
    }

    // ---- jobs

    fn start(&mut self, c: &mut PageCtx, steps: Vec<(Flow, Patch)>, after: After, ok: &str) {
        *c.toast = None;
        if steps.is_empty() {
            self.do_after(after, c);
            return;
        }
        self.steps = steps.into();
        self.after = Some((after, ok.to_string()));
        self.next(c);
    }

    fn next(&mut self, c: &mut PageCtx) {
        if let Some((flow, patch)) = self.steps.pop_front() {
            let data = patch.apply(c.data);
            c.job(OP, flow, data);
            self.waiting = true;
        }
    }

    fn poll(&mut self, c: &mut PageCtx) {
        if !self.waiting {
            return;
        }
        let Some(r) = c.finished(OP) else { return };
        self.waiting = false;
        match r {
            Ok(()) => {
                if !self.steps.is_empty() {
                    self.next(c);
                } else if let Some((a, text)) = self.after.take() {
                    if !text.is_empty() {
                        *c.toast = Some((text, true));
                    }
                    self.do_after(a, c);
                }
            }
            Err(e) => {
                self.steps.clear();
                self.after = None;
                *c.toast = Some((e, false));
            }
        }
    }

    fn do_after(&mut self, a: After, c: &mut PageCtx) {
        match a {
            After::Nothing => {}
            After::Pop => {
                self.stack.pop();
                self.lit.clear();
                self.popup = None;
            }
            After::Top => {
                self.stack.clear();
                self.comm = false;
                self.base = None;
                self.overlay.clear();
                self.lit.clear();
                self.popup = None;
            }
            After::Push(p) => self.enter(p, c),
            After::DecCount => self.count = self.count.saturating_sub(1).max(1),
        }
    }

    fn lights_off(&self) -> Option<(Flow, Patch)> {
        if self.lit.is_empty() {
            return None;
        }
        Some((Flow::SendAll(self.lit.iter().map(|&sa| (1029u16, vec![sa, 0, 0], Some(1063u16))).collect()), Patch::Keep))
    }

    // ---- navigation

    fn enter(&mut self, p: Page, c: &PageCtx) {
        self.popup = None;
        let d = c.data;
        match p {
            Page::Light(z) => {
                self.lv = LightVals::read(d, z);
                self.also = [false; 5];
            }
            Page::Mode => {
                self.m_zones = d.zones_mode();
                self.m_llm = d.llm();
            }
            Page::Count => self.count = (d.zone_count_configured() as u8).clamp(1, max_zones(c.model.kind)),
            Page::Overview | Page::Desk => {}
            Page::Assign(z) => {
                let count = self.ccount();
                let s: BTreeSet<u8> = luminaires(d).filter(|x| eff_zone(&self.overlay, count, x) == Some(z)).map(|x| x.sa).collect();
                self.sel = s.clone();
                self.orig = s;
                self.lit.clear();
            }
            Page::Muz => {
                let count = self.ccount();
                let s: BTreeSet<u8> = luminaires(d).filter(|x| x.muz && eff_zone(&self.overlay, count, x).is_some()).map(|x| x.sa).collect();
                self.sel = s.clone();
                self.orig = s;
                self.lit.clear();
            }
            Page::Relay(r) => {
                self.ed = Some(d.clone());
                self.rchoice = relay_choice(d, r);
                self.relay_on = false;
            }
            Page::Copy => {
                self.src = d.used_zones().first().copied().unwrap_or(1);
                self.targets = [false; 5];
            }
            Page::DeskZone(z) => {
                let day = d.z16(z, Z_DAYLIGHT) as u32;
                let sum = (day + d.z16(z, Z_DESK_MAX) as u32).min(65535);
                self.off_txt = day.to_string();
                self.on_txt = sum.to_string();
            }
            Page::Dimming => self.dim = d.bit(UC_DALI_FUNC2, D2_DYN_SETPOINT),
            Page::Params => self.pv = ParamVals::from(&d.common),
        }
        self.stack.push(p);
    }

    fn back(&mut self, c: &mut PageCtx) {
        match self.stack.last().copied() {
            Some(Page::Overview) if self.comm => self.popup = Some(Popup::CancelComm),
            Some(Page::Count) if self.comm && !c.data.backup.is_empty() => {
                self.comm = false;
                self.start(c, vec![(Flow::Upload(vec![Block::UserConfig]), Patch::Restore)], After::Pop, "");
            }
            Some(Page::Assign(_)) | Some(Page::Muz) => {
                let steps: Vec<_> = self.lights_off().into_iter().collect();
                self.start(c, steps, After::Pop, "");
            }
            _ => {
                self.stack.pop();
                self.popup = None;
            }
        }
    }

    fn title_intro(&self, page: Page, c: &PageCtx) -> (String, String) {
        let s = |t: &str, i: &str| (t.to_string(), i.to_string());
        match page {
            Page::Light(z) if c.data.zones_mode() => (format!("Zone {z}"), "Lege fest, wie die Leuchten dieser Zone auf Bewegung und Tageslicht reagieren.".into()),
            Page::Light(_) => s("Beleuchtung", "Eine Einstellung für alle Leuchten am DALI-Bus (Broadcast)."),
            Page::Mode => s("Melder- und Beleuchtungsmodus", "Wähle, ob der Melder die Leuchten in Zonen oder alle gemeinsam steuert, und wie er das Licht regelt."),
            Page::Count => (
                "Anzahl der Zonen wählen".into(),
                format!("Du kannst bis zu {} Zonen anlegen. Danach sucht der Melder die Leuchten am DALI-Bus.", max_zones(c.model.kind)),
            ),
            Page::Overview => s("Leuchten zuweisen", "Öffne eine Zone und wähle ihre Leuchten aus. Jede Leuchte muss einer Zone angehören."),
            Page::Assign(z) => (format!("Zone {z}"), "Tippe auf eine oder mehrere Leuchten, damit sie leuchten und du siehst, welche es sind. Setze bei den gewünschten Leuchten einen Haken und tippe auf „Übernehmen“.".into()),
            Page::Muz => s("Multizone", "Tippe auf Leuchten, damit sie leuchten. Setze bei denen, die zusätzlich zur Multizone gehören, einen Haken und tippe auf „Übernehmen“. Es gehen nur Leuchten, die schon einer Zone angehören."),
            Page::Relay(Rel::Hvac) => s("HLK", "Heizung, Lüftung und Klima über ein Relais mitschalten."),
            Page::Relay(Rel::Cutoff) => s("Cut-Off", "Trennt die Leuchten nach längerer Abwesenheit vom Netz (Standby-Minimierung)."),
            Page::Relay(Rel::Light230) => s("230V-Beleuchtung", "Eine 230-V-Beleuchtung über das interne Relais schalten."),
            Page::Copy => s("Zoneneinstellungen kopieren", "Übernimm die Lichteinstellungen einer Zone für andere Zonen."),
            Page::Desk => s("Luxwert auf Arbeitsfläche", "Miss die Helligkeit auf der Arbeitsfläche, damit die Tageslichtsteuerung genauer regelt. Wähle eine Zone."),
            Page::DeskZone(z) => (format!("Zone {z} feinabstimmen"), "Miss mit einem Luxmeter auf der Arbeitsfläche: einmal bei ausgeschalteten, einmal bei eingeschalteten Leuchten.".into()),
            Page::Dimming => s("Tageslichtsteuerung beim manuellen Dimmen", ""),
            Page::Params => s("DALI-Einstellungen", "Diese Werte gelten für alle Leuchten am DALI-Bus."),
        }
    }

    fn done_label(page: Page) -> Option<&'static str> {
        match page {
            Page::Desk => None,
            Page::Count => Some("Weiter"),
            Page::Assign(_) | Page::Muz => Some("Übernehmen"),
            Page::Copy => Some("Kopieren"),
            _ => Some("Fertig"),
        }
    }

    fn done_enabled(&self, page: Page, c: &PageCtx) -> bool {
        match page {
            Page::Mode => self.m_zones != c.data.zones_mode() || self.m_llm != c.data.llm(),
            Page::Copy => self.targets.iter().any(|t| *t),
            Page::DeskZone(_) => desk_values(&self.off_txt, &self.on_txt).is_ok(),
            Page::Params => self.pv.valid(),
            _ => true,
        }
    }

    fn done(&mut self, c: &mut PageCtx, page: Page) {
        match page {
            Page::Light(z) => {
                let llm = c.data.llm();
                let mut ed = c.data.clone();
                self.lv.write(&mut ed, z, llm);
                if ed.zones_mode() {
                    for o in 1..=4 {
                        if o != z && self.also[o] {
                            self.lv.write(&mut ed, o, llm);
                        }
                    }
                }
                self.save_uc(c, ed);
            }
            Page::Mode => self.mode_done(c, false),
            Page::Count => {
                let base = self.base.clone().unwrap_or_else(|| c.data.clone());
                let search = if base.zones_mode() { 2 } else { 1 };
                self.comm = true;
                self.overlay.clear();
                self.start(c, vec![(Flow::Commission { search }, Patch::Data(Box::new(base)))], After::Push(Page::Overview), "");
            }
            Page::Overview => self.overview_done(c),
            Page::Assign(z) => {
                let added: Vec<u8> = self.sel.difference(&self.orig).copied().collect();
                let removed: Vec<u8> = self.orig.difference(&self.sel).copied().collect();
                let mut steps = Vec::new();
                if !added.is_empty() {
                    steps.push((Flow::Assign(added.iter().map(|&sa| (sa, z, false)).collect()), Patch::Keep));
                }
                for sa in &added {
                    self.overlay.remove(sa);
                }
                for sa in removed {
                    self.overlay.insert(sa);
                }
                steps.extend(self.lights_off());
                self.start(c, steps, After::Pop, if added.is_empty() { "" } else { "Leuchten zugewiesen." });
            }
            Page::Muz => {
                let zone_of = |sa: u8| c.data.devices.iter().find(|x| x.sa == sa).and_then(|x| x.zone).unwrap_or(1);
                let mut list: Vec<(u8, u8, bool)> = self.sel.difference(&self.orig).map(|&sa| (sa, zone_of(sa), true)).collect();
                list.extend(self.orig.difference(&self.sel).map(|&sa| (sa, zone_of(sa), false)));
                let mut steps = Vec::new();
                if !list.is_empty() {
                    steps.push((Flow::Assign(list), Patch::Keep));
                }
                steps.extend(self.lights_off());
                self.start(c, steps, After::Pop, "Multizone gespeichert.");
            }
            Page::Relay(r) => self.relay_done(c, r, false),
            Page::Copy => {
                let mut ed = c.data.clone();
                let lv = LightVals::read(c.data, self.src);
                for t in 1..=4 {
                    if t != self.src && self.targets[t] {
                        lv.write(&mut ed, t, true);
                    }
                }
                self.save_uc(c, ed);
            }
            Page::Desk => {}
            Page::DeskZone(z) => {
                let Ok((off, on)) = desk_values(&self.off_txt, &self.on_txt) else { return };
                let mut steps = vec![(Flow::DeskLux { zone: z as u8, off, on }, Patch::Keep)];
                if c.data.used_zones().len() == 1 {
                    steps.push((Flow::Upload(vec![Block::UserConfig]), Patch::SingleZone(z)));
                }
                // back to normal operation: a short press on T1 for all zones
                let pb = c.data.wired_pb(0);
                steps.push((Flow::Send { ty: 554, payload: vec![0, 0, 0, 1, pb.cfg | PB_ALL_ZONES, pb.f1 | 1, pb.f2 | 1, 0, 0], reply: None }, Patch::Keep));
                self.start(c, steps, After::Pop, "Luxwerte gespeichert.");
            }
            Page::Dimming => {
                let mut ed = c.data.clone();
                ed.set_bit(UC_DALI_FUNC2, D2_DYN_SETPOINT, self.dim);
                self.save_uc(c, ed);
            }
            Page::Params => {
                let o = c.data.common;
                let n = self.pv.to(&o);
                let mut steps = Vec::new();
                if n != o {
                    // a new maximum below the old minimum: lower the minimum first
                    if n.max < o.min {
                        steps.push((Flow::DaliCommon(DaliCommon { min: n.min, ..o }), Patch::Keep));
                    }
                    steps.push((Flow::DaliCommon(n), Patch::Keep));
                }
                self.start(c, steps, After::Pop, "DALI-Einstellungen gespeichert.");
            }
        }
    }

    fn save_uc(&mut self, c: &mut PageCtx, ed: SensorData) {
        if ed.uc == c.data.uc {
            self.do_after(After::Pop, c);
            return;
        }
        self.start(c, vec![(Flow::Upload(vec![Block::UserConfig]), Patch::Uc(ed.uc))], After::Pop, "Einstellungen gespeichert.");
    }

    fn mode_done(&mut self, c: &mut PageCtx, confirmed: bool) {
        let (oz, ol) = (c.data.zones_mode(), c.data.llm());
        if self.m_zones != oz {
            if !confirmed {
                self.popup = Some(Popup::ModeWarn);
                return;
            }
            if oz {
                self.start(c, vec![(Flow::ChangeToBroadcast { llm: self.m_llm }, Patch::Keep)], After::Top, "Der Melder arbeitet jetzt im Broadcast-Modus.");
            } else {
                let mut b = c.data.clone();
                b.set_zones_configuration(false, self.m_llm);
                self.base = Some(b);
                self.llm = self.m_llm;
                self.comm = false;
                self.enter(Page::Count, c);
            }
            return;
        }
        if self.m_llm != ol {
            let mut steps = Vec::new();
            if !ol {
                // CleanUp*: factory reset of the settings (and buttons in zones mode), then read back
                let mut types = vec![0u8];
                if oz {
                    types.extend([2, 3]);
                    if c.model.kind == Kind::DaliComfort {
                        types.push(6);
                        if c.data.fw_at_least(234) {
                            types.push(21);
                        }
                        types.push(10);
                    }
                }
                steps.push((Flow::SendAll(types.into_iter().map(|t| (261u16, vec![t], Some(262u16))).collect()), Patch::Keep));
                steps.push((Flow::Load, Patch::Keep));
            }
            steps.push((Flow::Upload(vec![Block::UserConfig]), Patch::ZonesConfig { enable: oz, llm: self.m_llm }));
            self.start(c, steps, After::Top, "Beleuchtungsmodus geändert.");
        }
    }

    fn overview_done(&mut self, c: &mut PageCtx) {
        let d = c.data;
        let count = self.count;
        let un = unassigned(d, &self.overlay, count).len();
        if un > 0 {
            self.popup = Some(Popup::Unassigned(un));
            return;
        }
        if let Some(z) = (1..=count).find(|&z| zone_count(d, &self.overlay, count, z) == 0) {
            self.popup = Some(Popup::EmptyZone(z));
            return;
        }
        self.start(c, vec![(Flow::Upload(vec![Block::UserConfig]), Patch::Finish { count, llm: self.llm })], After::Top, "Die Zonen sind gespeichert.");
    }

    fn cancel_comm(&mut self, c: &mut PageCtx) {
        let mut steps: Vec<(Flow, Patch)> = self.lights_off().into_iter().collect();
        if !c.data.backup.is_empty() {
            steps.push((Flow::Upload(vec![Block::UserConfig]), Patch::Restore));
        }
        self.start(c, steps, After::Top, "");
    }

    fn relay_done(&mut self, c: &mut PageCtx, r: Rel, confirmed: bool) {
        let d = c.data;
        let func = r.func();
        let hvac = r == Rel::Hvac;
        let cur = relay_choice(d, r);
        let choice = self.rchoice;
        let mut ed = self.ed.clone().unwrap_or_else(|| d.clone());
        let mut steps = Vec::new();
        if choice != cur {
            if choice == RelayChoice::Internal && d.relay() != RELAY_NONE && d.relay() != func && !confirmed {
                self.popup = Some(Popup::RelayConflict(d.relay()));
                return;
            }
            if matches!(cur, RelayChoice::External(_)) && !matches!(choice, RelayChoice::External(_)) {
                steps.push((Flow::ExtRelay { hvac, sa: 255 }, Patch::Keep));
            }
            match choice {
                RelayChoice::Unused => {
                    if ed.relay() == func {
                        ed.set_u8(UC_FUNC0, RELAY_NONE);
                    }
                }
                RelayChoice::Internal => ed.set_u8(UC_FUNC0, func),
                RelayChoice::External(sa) => {
                    if ed.relay() == func {
                        ed.set_u8(UC_FUNC0, RELAY_NONE);
                    }
                    steps.push((Flow::ExtRelay { hvac, sa }, Patch::Keep));
                }
            }
        }
        if ed.uc != d.uc {
            steps.push((Flow::Upload(vec![Block::UserConfig]), Patch::Uc(ed.uc)));
        }
        self.start(c, steps, After::Pop, "Relais gespeichert.");
    }

    fn remove_zone(&mut self, c: &mut PageCtx, z: u8) {
        let count = self.count;
        let list: Vec<(u8, u8, bool)> = luminaires(c.data)
            .filter_map(|x| {
                let ez = eff_zone(&self.overlay, count, x)?;
                (ez > z).then_some((x.sa, ez - 1, x.muz))
            })
            .collect();
        if list.is_empty() {
            self.count = count.saturating_sub(1).max(1);
        } else {
            self.start(c, vec![(Flow::Assign(list), Patch::Keep)], After::DecCount, "Zone entfernt.");
        }
    }

    // ---- drawing

    fn popup_ui(&mut self, ui: &mut egui::Ui, c: &mut PageCtx, busy: bool) {
        let Some(p) = self.popup else { return };
        let page = self.stack.last().copied();
        let un = unassigned(c.data, &self.overlay, self.count).len();
        let (title, text, yes, no): (&str, String, String, Option<&str>) = match p {
            Popup::ModeWarn => ("Meldermodus wechseln?", "Beim Wechsel werden alle Zonen, Zuweisungen und Taster-Einstellungen gelöscht.".into(), "Ja, alle löschen".into(), Some("Nein")),
            Popup::LastZone(z) => ("Letzte Zone", format!("Möchtest du alle {} restlichen Leuchten der Zone {z} zuweisen?", un), "Ja".into(), Some("Nein")),
            Popup::Unassigned(n) => ("Nicht zugewiesene Leuchten", format!("{} noch keiner Zone zugewiesen. Jede Leuchte muss einer Zone angehören.", if n == 1 { "Eine Leuchte ist".to_string() } else { format!("{n} Leuchten sind") }), "OK".into(), None),
            Popup::EmptyZone(z) if self.count > 1 => ("Leere Zone", format!("Zone {z} hat keine Leuchten. Entferne die Zone oder weise ihr Leuchten zu."), format!("Zone {z} entfernen"), Some("Leuchten zuweisen")),
            Popup::EmptyZone(z) => ("Leere Zone", format!("Zone {z} hat keine Leuchten. Weise ihr Leuchten zu."), "Leuchten zuweisen".into(), None),
            Popup::CancelComm => ("Zuweisung beenden?", "Nicht gespeicherte Änderungen gehen verloren. Die Lux-Werte der Zonen werden wiederhergestellt.".into(), "Ja, beenden".into(), Some("Nein")),
            Popup::RelayConflict(f) => ("Internes Relais belegt", format!("Das interne Relais wird schon für {} verwendet. Möchtest du es umstellen?", relay_fn_name(f)), "Ja, umstellen".into(), Some("Nein")),
        };
        let Some(ans) = popup_card(ui, title, &text, &yes, no, !busy) else { return };
        self.popup = None;
        match (p, ans) {
            (Popup::ModeWarn, true) => self.mode_done(c, true),
            (Popup::LastZone(z), true) => {
                let list = unassigned(c.data, &self.overlay, self.count);
                for sa in &list {
                    self.overlay.remove(sa);
                }
                self.start(c, vec![(Flow::Assign(list.into_iter().map(|sa| (sa, z, false)).collect()), Patch::Keep)], After::Nothing, "Leuchten zugewiesen.");
            }
            (Popup::LastZone(z), false) => self.enter(Page::Assign(z), c),
            (Popup::EmptyZone(z), true) if self.count > 1 => self.remove_zone(c, z),
            (Popup::EmptyZone(z), _) => self.enter(Page::Assign(z), c),
            (Popup::CancelComm, true) => self.cancel_comm(c),
            (Popup::RelayConflict(_), true) => {
                if let Some(Page::Relay(r)) = page {
                    self.relay_done(c, r, true);
                }
            }
            _ => {}
        }
    }

    fn body(&mut self, ui: &mut egui::Ui, c: &mut PageCtx, page: Page, busy: bool) {
        match page {
            Page::Light(z) => self.light_body(ui, c, z, busy),
            Page::Mode => self.mode_body(ui, c),
            Page::Count => self.count_body(ui, c),
            Page::Overview => self.overview_body(ui, c, busy),
            Page::Assign(z) => self.assign_body(ui, c, Some(z), busy),
            Page::Muz => self.assign_body(ui, c, None, busy),
            Page::Relay(r) => self.relay_body(ui, c, r, busy),
            Page::Copy => self.copy_body(ui, c),
            Page::Desk => self.desk_body(ui, c, busy),
            Page::DeskZone(_) => self.desk_zone_body(ui, c, busy),
            Page::Dimming => {
                widgets::toggle_row(ui, &mut self.dim, "Tageslichtsteuerung beim manuellen Dimmen", "");
                widgets::info(
                    ui,
                    if self.dim {
                        "EIN: Nach dem Dimmen gilt die neue Helligkeit als Sollwert, und die Tageslichtregelung läuft weiter."
                    } else {
                        "AUS: Nach dem Dimmen bleibt die Helligkeit fest, bis das Licht ausgeht."
                    },
                );
            }
            Page::Params => self.params_body(ui),
        }
    }

    fn switch_zone(&mut self, ui: &mut egui::Ui, c: &mut PageCtx, zc: u8, busy: bool) {
        let mut cmd = None;
        ui.add_enabled_ui(!busy, |ui| {
            ui.horizontal(|ui| {
                if widgets::grey_button(ui, "Einschalten") {
                    cmd = Some(1u8);
                }
                if widgets::grey_button(ui, "Ausschalten") {
                    cmd = Some(0u8);
                }
            });
        });
        if let Some(cmd) = cmd {
            let ok = if cmd == 1 { "Leuchten eingeschaltet." } else { "Leuchten ausgeschaltet." };
            self.start(c, vec![(Flow::Send { ty: 1030, payload: vec![zc, cmd, 0], reply: Some(1064) }, Patch::Keep)], After::Nothing, ok);
        }
    }

    fn light_body(&mut self, ui: &mut egui::Ui, c: &mut PageCtx, z: usize, busy: bool) {
        let zones = c.data.zones_mode();
        let llm = c.data.llm();
        let used = c.data.used_zones();
        widgets::section(ui, if zones { "Zone schalten" } else { "Alle Leuchten schalten" });
        self.switch_zone(ui, c, if zones { (z - 1) as u8 } else { 10 }, busy);
        let lv = &mut self.lv;
        if llm {
            widgets::section(ui, "Lichtstärkespeicher");
            widgets::card(ui, |ui| {
                widgets::pct_slider(ui, "Einschalthelligkeit", &mut lv.turn_on, 1, 100);
            });
        } else {
            widgets::section(ui, "Tageslicht");
            widgets::card(ui, |ui| {
                let mut lux = lv.lux as u32;
                if widgets::combo(ui, ("dali_lux", z), "Erforderter Lux-Wert", &mut lux, &LUX, widgets::fmt_lux) {
                    lv.lux = lux as u16;
                }
                if lv.lux == NO_LUX {
                    widgets::pct_slider(ui, "Einschalthelligkeit", &mut lv.turn_on, 1, 100);
                }
            });
            if lv.lux != NO_LUX {
                widgets::toggle_row(ui, &mut lv.overexp, "Über Lux-Wert ausschalten", "Licht aus, wenn genug Tageslicht da ist");
            }
        }
        widgets::section(ui, "Geräte einschalten");
        widgets::option_list(ui, &mut lv.auto_on, &[(true, "Geräte ein- und ausschalten".to_string()), (false, "Geräte nur ausschalten".to_string())]);
        widgets::section(ui, "Timer");
        widgets::card(ui, |ui| {
            let mut t = lv.off_delay as u32;
            if widgets::combo(ui, ("dali_off", z), "Ausschaltverzögerung", &mut t, &TIMER_DALI, widgets::fmt_secs) {
                lv.off_delay = t as u16;
            }
        });
        widgets::section(ui, "Orientierungslicht");
        widgets::card(ui, |ui| {
            let levels: Vec<u8> = (1..=10).map(|k| k * 10).collect();
            widgets::combo(ui, ("dali_ol", z), "Orientierungslichtstärke", &mut lv.orient_lvl, &levels, |v| format!("{v} %"));
            let mut t = lv.orient_delay as u32;
            if widgets::combo(ui, ("dali_od", z), "Ausschaltverzögerung", &mut t, ORIENT_DELAY, widgets::fmt_secs) {
                lv.orient_delay = t as u16;
            }
        });
        if zones {
            let others: Vec<usize> = used.into_iter().filter(|&o| o != z).collect();
            if !others.is_empty() {
                widgets::section(ui, "Auch für diese Zonen übernehmen");
                for o in others {
                    widgets::check_row(ui, &mut self.also[o], &format!("Zone {o}"), true);
                }
            }
        }
    }

    fn mode_body(&mut self, ui: &mut egui::Ui, c: &mut PageCtx) {
        widgets::section(ui, "Meldermodus");
        widgets::option_list(ui, &mut self.m_zones, &[(true, "Zonen".to_string()), (false, "Broadcast".to_string())]);
        widgets::info(ui, if self.m_zones { "Die Leuchten sind in Zonen eingeteilt; jede Zone hat eigene Einstellungen." } else { "Alle Leuchten am DALI-Bus werden gemeinsam geschaltet." });
        widgets::section(ui, "Beleuchtungsmodus");
        widgets::option_list(ui, &mut self.m_llm, &[(false, "Tageslichtsteuerung".to_string()), (true, "Lichtstärkespeicher".to_string())]);
        widgets::info(
            ui,
            if self.m_llm { "Die Leuchten schalten mit der zuletzt gewählten Helligkeit ein, ohne Regelung auf das Tageslicht." } else { "Die Leuchten regeln ihre Helligkeit nach dem Tageslicht auf den Lux-Wert." },
        );
        let d = c.data;
        if self.m_zones != d.zones_mode() {
            ui.add_space(6.0);
            error_line(ui, "Beim Wechsel des Meldermodus werden Zonen und Taster neu eingerichtet.");
        } else if self.m_llm != d.llm() && !d.llm() {
            ui.add_space(6.0);
            error_line(ui, "Die Melder-Einstellungen werden dabei auf Werkseinstellungen zurückgesetzt.");
        }
    }

    fn count_body(&mut self, ui: &mut egui::Ui, c: &mut PageCtx) {
        let max = max_zones(c.model.kind);
        let opts: Vec<(u8, String)> = (1..=max).map(|n| (n, plural(n as usize, "Zone", "Zonen"))).collect();
        widgets::option_list(ui, &mut self.count, &opts);
        ui.add_space(6.0);
        let d = c.data;
        if d.zones_mode() {
            widgets::info(ui, &format!("{} am DALI-Bus bekannt. Die Suche findet neue Leuchten; bestehende Zuweisungen bleiben erhalten.", plural(luminaires(d).count(), "Leuchte", "Leuchten")));
        } else {
            widgets::info(ui, "Der Melder sucht alle Leuchten am DALI-Bus neu. Während der Zuweisung leuchten sie mit fester Helligkeit.");
        }
        if d.bit(UC_DALI_FUNC2, D2_BURNIN) {
            widgets::info(ui, "Burn-in läuft: Leuchtstofflampen sollten zuerst 100 Stunden mit voller Leistung einbrennen.");
        }
    }

    fn overview_body(&mut self, ui: &mut egui::Ui, c: &mut PageCtx, busy: bool) {
        let d = c.data;
        let count = self.count;
        let un = unassigned(d, &self.overlay, count).len();
        widgets::card(ui, |ui| {
            ui.label(RichText::new(format!("{} gefunden", plural(luminaires(d).count(), "Leuchte", "Leuchten"))).size(18.0).strong());
            ui.label(RichText::new(format!("{un} nicht zugewiesene Leuchten")).size(16.0).color(if un > 0 { CORAL } else { widgets::GREY_TEXT() }));
        });
        let mut open = None;
        for z in 1..=count {
            let n = zone_count(d, &self.overlay, count, z);
            if widgets::nav_card(ui, Icon::Bulb, &format!("Zone {z}"), &[format!("{n} zugewiesene Leuchten")]) {
                open = Some(Page::Assign(z));
            }
            ui.add_space(8.0);
        }
        if c.model.kind == Kind::DaliComfort {
            let muz = luminaires(d).filter(|x| x.muz && eff_zone(&self.overlay, count, x).is_some()).count();
            if widgets::nav_card(ui, Icon::Scenes, "Multizone", &[if muz == 0 { "Nicht verwendet".into() } else { plural(muz, "Leuchte", "Leuchten") }]) {
                open = Some(Page::Muz);
            }
            ui.add_space(8.0);
            for (r, name, icon) in [(Rel::Hvac, "HLK", Icon::Hvac), (Rel::Cutoff, "Cut-Off", Icon::Clock), (Rel::Light230, "230V-Beleuchtung", Icon::Bulb)] {
                if widgets::nav_card(ui, icon, name, &[relay_text(relay_choice(d, r))]) {
                    open = Some(Page::Relay(r));
                }
                ui.add_space(8.0);
            }
        }
        let mut search = false;
        ui.add_enabled_ui(!busy, |ui| {
            if widgets::grey_button(ui, "Neue Leuchten suchen") {
                search = true;
            }
        });
        if busy || self.popup.is_some() {
            return;
        }
        if search {
            self.start(c, vec![(Flow::Commission { search: 2 }, Patch::Keep)], After::Nothing, "Suche beendet.");
        } else if let Some(p) = open {
            match p {
                Page::Assign(z) if z == count && un > 0 => self.popup = Some(Popup::LastZone(z)),
                p => self.enter(p, c),
            }
        }
    }

    /// Assign page of a zone, or the multizone page (zone None).
    /// Luminaires of a zone (or the multizone). Tapping a row lights that
    /// luminaire so it can be found (several may be lit); the check box on
    /// the right marks it; "Übernehmen" assigns the marked ones.
    fn assign_body(&mut self, ui: &mut egui::Ui, c: &mut PageCtx, zone: Option<u8>, busy: bool) {
        let d = c.data;
        let count = self.ccount();
        let devs: Vec<(u8, String, Option<u8>)> = luminaires(d).map(|x| (x.sa, x.label(), eff_zone(&self.overlay, count, x))).collect();
        let mut light: Option<u8> = None;
        let mut check: Option<u8> = None;
        let mut check_all: Vec<u8> = Vec::new();
        let mut lights_out = false;
        let with_zone = |ez: Option<u8>| ez.map(|z| format!(" (Zone {z})")).unwrap_or_default();
        let mut row = |ui: &mut egui::Ui, sa: u8, text: &str, sel: bool, lit: bool| match widgets::lamp_row(ui, text, lit, sel, !busy) {
            widgets::LampTap::Light => light = Some(sa),
            widgets::LampTap::Check => check = Some(sa),
            widgets::LampTap::None => {}
        };
        // the luminaires that already are (or are now marked) in this zone
        widgets::section(ui, &match zone {
            Some(z) => format!("In Zone {z}"),
            None => "In der Multizone".into(),
        });
        let mine: Vec<&(u8, String, Option<u8>)> = devs.iter().filter(|x| self.sel.contains(&x.0)).collect();
        if mine.is_empty() {
            widgets::info(ui, "Noch keine Leuchten markiert.");
        }
        for (sa, label, ez) in mine {
            let text = if zone.is_none() { format!("{label}{}", with_zone(*ez)) } else { label.clone() };
            row(ui, *sa, &text, true, self.lit.contains(sa));
        }
        match zone {
            Some(z) => {
                widgets::section(ui, "Verfügbare Leuchten");
                let free: Vec<&(u8, String, Option<u8>)> = devs.iter().filter(|x| !self.sel.contains(&x.0) && (x.2.is_none() || x.2 == Some(z))).collect();
                if free.is_empty() {
                    widgets::info(ui, "Keine freien Leuchten.");
                }
                for (sa, label, _) in &free {
                    row(ui, *sa, label, false, self.lit.contains(sa));
                }
                let others: Vec<&(u8, String, Option<u8>)> = devs.iter().filter(|x| !self.sel.contains(&x.0) && x.2.is_some() && x.2 != Some(z)).collect();
                if !others.is_empty() {
                    widgets::section(ui, "In anderen Zonen");
                    widgets::info(ui, "Setzt du hier einen Haken, wird die Leuchte in diese Zone verschoben.");
                    for (sa, label, ez) in others {
                        row(ui, *sa, &format!("{label}{}", with_zone(*ez)), false, self.lit.contains(sa));
                    }
                }
                ui.add_space(4.0);
                ui.add_enabled_ui(!busy, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if !free.is_empty() && widgets::grey_button(ui, "Alle freien markieren") {
                            check_all = free.iter().map(|x| x.0).collect();
                        }
                        if !self.lit.is_empty() && widgets::grey_button(ui, "Alle Leuchten aus") {
                            lights_out = true;
                        }
                    });
                });
            }
            None => {
                widgets::section(ui, "Leuchten in Zonen");
                let free: Vec<&(u8, String, Option<u8>)> = devs.iter().filter(|x| !self.sel.contains(&x.0) && x.2.is_some()).collect();
                if free.is_empty() {
                    widgets::info(ui, "Keine weiteren Leuchten mit Zone.");
                }
                for (sa, label, ez) in free {
                    row(ui, *sa, &format!("{label}{}", with_zone(*ez)), false, self.lit.contains(sa));
                }
                let n = devs.iter().filter(|x| x.2.is_none()).count();
                if n > 0 {
                    widgets::info(ui, &format!("{} ohne Zone: Weise sie zuerst einer Zone zu.", plural(n, "Leuchte", "Leuchten")));
                }
                if !self.lit.is_empty() {
                    ui.add_enabled_ui(!busy, |ui| {
                        if widgets::grey_button(ui, "Alle Leuchten aus") {
                            lights_out = true;
                        }
                    });
                }
            }
        }
        if busy {
            return;
        }
        // marking only changes the choice; nothing is sent until "Übernehmen"
        if let Some(sa) = check {
            if !self.sel.remove(&sa) {
                self.sel.insert(sa);
            }
        }
        for sa in check_all {
            self.sel.insert(sa);
        }
        // lighting a luminaire to find it
        if let Some(sa) = light {
            let on = !self.lit.contains(&sa);
            if on {
                self.lit.insert(sa);
            } else {
                self.lit.remove(&sa);
            }
            self.start(c, vec![(Flow::Send { ty: 1029, payload: vec![sa, on as u8, 0], reply: Some(1063) }, Patch::Keep)], After::Nothing, "");
        } else if lights_out {
            let steps: Vec<_> = self.lights_off().into_iter().collect();
            self.lit.clear();
            self.start(c, steps, After::Nothing, "");
        }
    }

    fn relay_body(&mut self, ui: &mut egui::Ui, c: &mut PageCtx, r: Rel, busy: bool) {
        let d = c.data;
        let count = self.ccount();
        let mut opts = vec![(RelayChoice::Unused, "Nicht verwendet".to_string()), (RelayChoice::Internal, "Internes Relais".to_string())];
        let mut in_zones = 0;
        if r != Rel::Light230 {
            let cur = ext_sa(d, r);
            let other = ext_sa(d, if r == Rel::Hvac { Rel::Cutoff } else { Rel::Hvac });
            for x in &d.devices {
                if Some(x.sa) == other {
                    continue;
                }
                if Some(x.sa) == cur || eff_zone(&self.overlay, count, x).is_none() {
                    opts.push((RelayChoice::External(x.sa), format!("Externes Relais A{}", x.sa)));
                } else {
                    in_zones += 1;
                }
            }
        }
        widgets::section(ui, "Relais");
        widgets::option_list(ui, &mut self.rchoice, &opts);
        if r != Rel::Light230 && opts.len() == 2 {
            widgets::info(ui, &format!("Keine freien DALI-Geräte für ein externes Relais{}.", if in_zones > 0 { " (alle Geräte sind in Zonen)" } else { "" }));
        }
        let saved = relay_choice(d, r);
        if r != Rel::Light230 && saved != RelayChoice::Unused && self.rchoice == saved {
            let mut test = false;
            ui.add_space(4.0);
            ui.add_enabled_ui(!busy, |ui| {
                if widgets::grey_button(ui, if self.relay_on { "Relais ausschalten" } else { "Relais einschalten" }) {
                    test = true;
                }
            });
            if test && !busy {
                self.relay_on = !self.relay_on;
                let (ty, reply) = if r == Rel::Hvac { (1032, 1066) } else { (1031, 1065) };
                self.start(c, vec![(Flow::Send { ty, payload: vec![self.relay_on as u8], reply: Some(reply) }, Patch::Keep)], After::Nothing, "");
            }
        }
        if self.rchoice == RelayChoice::Unused {
            return;
        }
        let ed = self.ed.get_or_insert_with(|| d.clone());
        match r {
            Rel::Hvac => {
                widgets::section(ui, "Zeiten");
                widgets::card(ui, |ui| {
                    combo16(ui, "dali_hvon", "Einschaltverzögerung", ed, UC_HVAC_ON, HVAC_ON_S, widgets::fmt_secs);
                    combo16(ui, "dali_hvoff", "Ausschaltverzögerung", ed, UC_HVAC_OFF, &HVAC_OFF, widgets::fmt_secs);
                });
            }
            Rel::Cutoff => {
                widgets::section(ui, "Zeiten");
                widgets::card(ui, |ui| {
                    combo16(ui, "dali_stby", "Cut-Off Ausschaltverzögerung", ed, UC_STDBY, STDBY_S, widgets::fmt_secs);
                });
                widgets::info(ui, "Die Zeit beginnt nach der Ausschaltverzögerung und dem Orientierungslicht.");
            }
            Rel::Light230 => {
                let o = zone_off(5);
                widgets::section(ui, "Beleuchtung am internen Relais");
                widgets::card(ui, |ui| {
                    combo16(ui, "dali_l5lux", "Erforderter Lux-Wert", ed, o + Z_SETPOINT, &LUX[..12], widgets::fmt_lux);
                    combo16(ui, "dali_l5off", "Ausschaltverzögerung", ed, o + Z_T_OFF, &TIMER_DALI, widgets::fmt_secs);
                });
                let mut over = ed.zbit(5, ZF_OVEREXP);
                if widgets::toggle_row(ui, &mut over, "Über Lux-Wert ausschalten", "Licht aus, wenn genug Tageslicht da ist") {
                    ed.set_zbit(5, ZF_OVEREXP, over);
                }
                widgets::section(ui, "Geräte einschalten");
                let mut auto = ed.zbit(5, ZF_AUTO_ON);
                if widgets::option_list(ui, &mut auto, &[(true, "Licht EIN und AUS".to_string()), (false, "Licht nur AUS".to_string())]) {
                    ed.set_zbit(5, ZF_AUTO_ON, auto);
                }
            }
        }
    }

    fn copy_body(&mut self, ui: &mut egui::Ui, c: &mut PageCtx) {
        let used = c.data.used_zones();
        widgets::section(ui, "Von Zone");
        let opts: Vec<(usize, String)> = used.iter().map(|&z| (z, format!("Zone {z} · {}", light_short(c.data, z)))).collect();
        if widgets::option_list(ui, &mut self.src, &opts) {
            self.targets = [false; 5];
        }
        widgets::section(ui, "Nach Zone");
        for &z in used.iter().filter(|&&z| z != self.src) {
            widgets::check_row(ui, &mut self.targets[z], &format!("Zone {z}"), true);
        }
        widgets::info(ui, "Kopiert werden Lux-Wert, Einschalthelligkeit, Einschaltverhalten, Ausschaltverzögerung und Orientierungslicht.");
    }

    fn desk_body(&mut self, ui: &mut egui::Ui, c: &mut PageCtx, busy: bool) {
        let mut open = None;
        for z in c.data.used_zones() {
            if widgets::nav_card(ui, Icon::Sun, &format!("Zone {z}"), &[desk_line(c.data, z)]) {
                open = Some(z);
            }
            ui.add_space(8.0);
        }
        if let Some(z) = open {
            if !busy {
                self.enter(Page::DeskZone(z), c);
            }
        }
    }

    fn desk_zone_body(&mut self, ui: &mut egui::Ui, c: &mut PageCtx, busy: bool) {
        widgets::card(ui, |ui| {
            for (label, txt) in [("Wenn die Leuchten AUS sind", &mut self.off_txt), ("Wenn die Leuchten EIN sind", &mut self.on_txt)] {
                ui.horizontal(|ui| {
                    widgets::form_label(ui, label);
                    ui.add(egui::TextEdit::singleline(txt).desired_width(120.0));
                    ui.label("lx");
                });
            }
        });
        if let Err(e) = desk_values(&self.off_txt, &self.on_txt) {
            error_line(ui, &e);
        }
        widgets::info(ui, "Beim Speichern schaltet der Melder alle Leuchten aus und wieder ein, um die Werte zu übernehmen.");
        widgets::section(ui, "Zum Messen");
        self.switch_zone(ui, c, 10, busy);
    }

    fn params_body(&mut self, ui: &mut egui::Ui) {
        let pv = &mut self.pv;
        widgets::section(ui, "Lichtstärke");
        widgets::card(ui, |ui| {
            widgets::pct_slider(ui, "Maximale Lichtstärke", &mut pv.max, 1, 100);
            widgets::pct_slider(ui, "Minimale Lichtstärke", &mut pv.min, 1, 100);
        });
        if !pv.valid() {
            error_line(ui, "Die minimale Lichtstärke darf nicht über der maximalen liegen.");
        }
        widgets::section(ui, "Einschaltlichtstärke");
        widgets::check_row(ui, &mut pv.power_last, "Letzte Lichtstärke verwenden", true);
        if !pv.power_last {
            widgets::card(ui, |ui| {
                widgets::pct_slider(ui, "Einschaltlichtstärke", &mut pv.power, 0, 100);
            });
        }
        widgets::section(ui, "Lichtstärke bei Systemfehler");
        widgets::check_row(ui, &mut pv.fail_last, "Letzte Lichtstärke beibehalten", true);
        if !pv.fail_last {
            widgets::card(ui, |ui| {
                widgets::pct_slider(ui, "Lichtstärke bei Systemfehler", &mut pv.fail, 0, 100);
            });
        }
        widgets::section(ui, "Überblenden");
        widgets::card(ui, |ui| {
            let times: Vec<u8> = (0..=15).collect();
            widgets::combo(ui, "dali_fadet", "Überblendzeit", &mut pv.fade_time, &times, fade_time_text);
            let rates: Vec<u8> = (1..=15).collect();
            widgets::combo(ui, "dali_fader", "Überblendrate", &mut pv.fade_rate, &rates, fade_rate_text);
        });
        widgets::info(ui, "Die Prozentwerte werden in DALI-Werte von 0 bis 254 umgerechnet.");
    }
}

impl Pages for DaliPages {
    fn cards(&self, tab: Tab, c: &PageCtx) -> Vec<Card> {
        cards_for(tab, c.model.kind, c.data)
    }

    fn open(&mut self, key: &str, c: &mut PageCtx) {
        let Some(rest) = key.strip_prefix("dali:") else { return };
        let kind = c.model.kind;
        if !matches!(kind, Kind::DaliStandard | Kind::DaliComfort) {
            return;
        }
        let comfort = kind == Kind::DaliComfort;
        let page = match rest {
            "bc" => Page::Light(1),
            "mode" => Page::Mode,
            "zones" => Page::Count,
            "muz" if comfort => Page::Muz,
            "copy" if comfort => Page::Copy,
            "hvac" if comfort => Page::Relay(Rel::Hvac),
            "cutoff" if comfort => Page::Relay(Rel::Cutoff),
            "230v" if comfort => Page::Relay(Rel::Light230),
            "desk" => Page::Desk,
            "dimdlc" => Page::Dimming,
            "params" => Page::Params,
            s => match (s.strip_prefix("zone:"), s.strip_prefix("assign:")) {
                (Some(n), _) => match n.parse::<usize>() {
                    Ok(n) if (1..=4).contains(&n) => Page::Light(n),
                    _ => return,
                },
                (_, Some(n)) => match n.parse::<u8>() {
                    Ok(n) if (1..=4).contains(&n) => Page::Assign(n),
                    _ => return,
                },
                _ => return,
            },
        };
        self.reset();
        self.llm = c.data.llm();
        self.enter(page, c);
        // start option for pictures: two luminaires shown as lit, one unmarked
        if matches!(page, Page::Assign(_)) {
            let some: Vec<u8> = luminaires(c.data).map(|x| x.sa).take(2).collect();
            if let Some(last) = self.sel.iter().last().copied() {
                self.sel.remove(&last);
            }
            self.lit.extend(some);
        }
    }

    fn is_open(&self) -> bool {
        !self.stack.is_empty()
    }

    fn ui(&mut self, ui: &mut egui::Ui, c: &mut PageCtx) {
        self.poll(c);
        let Some(page) = self.stack.last().copied() else { return };
        let busy = c.is_busy() || self.waiting;
        let (title, intro) = self.title_intro(page, c);
        let det = c.model.list_label();
        match widgets::page_header(ui, &det, &title, &intro) {
            HeaderAction::Back => {
                if !busy {
                    self.back(c);
                }
                return;
            }
            HeaderAction::Close => {
                *c.close = true;
                self.reset();
                return;
            }
            HeaderAction::None => {}
        }
        widgets::toast(ui, c.toast);
        widgets::busy_bar(ui, c.busy);
        self.popup_ui(ui, c, busy);
        if self.stack.last() != Some(&page) {
            return;
        }
        let done = Self::done_label(page);
        let reserve = if done.is_some() { 86.0 } else { 10.0 };
        let h = (ui.available_height() - reserve).max(120.0);
        egui::ScrollArea::vertical().id_salt(("dali_page", self.stack.len())).auto_shrink([false, false]).max_height(h).show(ui, |ui| self.body(ui, c, page, busy));
        if self.stack.last() != Some(&page) {
            return;
        }
        if let Some(label) = done {
            ui.add_space(12.0);
            let busy = c.is_busy() || self.waiting;
            let enabled = !busy && self.popup.is_none() && self.done_enabled(page, c);
            if widgets::done_button(ui, label, enabled) {
                self.done(c, page);
            }
        }
    }

    fn reset(&mut self) {
        *self = DaliPages::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_and_level() {
        assert_eq!(pct_to_level(100), 254);
        assert_eq!(pct_to_level(50), 127);
        assert_eq!(pct_to_level(0), 0);
        assert_eq!(level_to_pct(254), 100);
        assert_eq!(level_to_pct(1), 1);
        assert_eq!(level_to_pct(0), 0);
        for p in 1..=100 {
            assert_eq!(level_to_pct(pct_to_level(p)), p);
        }
        assert_eq!(fade_time_text(0), "Keine");
        assert_eq!(fade_time_text(1), "0,7 s");
        assert_eq!(fade_rate_text(15), "2,8 Schritte/s");
    }

    #[test]
    fn params_keep_untouched_levels() {
        let o = DaliCommon { max: 250, min: 3, power_on: 255, sys_fail: 200, fade_time: 5, fade_rate: 7, ext_fade: 0 };
        let pv = ParamVals::from(&o);
        assert!(pv.power_last);
        assert_eq!(pv.to(&o), o);
        let mut p2 = pv;
        p2.max = 50;
        p2.power_last = false;
        p2.power = 100;
        let n = p2.to(&o);
        assert_eq!((n.max, n.min, n.power_on), (127, 3, 254));
        p2.min = 60;
        assert!(!p2.valid());
    }

    #[test]
    fn zone_summary_cards() {
        let d = demo_data(Kind::DaliComfort, 1, 234, true);
        let cards = cards_for(Tab::DaliSettings, Kind::DaliComfort, &d);
        let z1 = cards.iter().find(|c| c.key == "dali:zone:1").unwrap();
        assert_eq!(z1.lines[0], "4 Geräte");
        assert_eq!(z1.lines[1], "300 lx · 15 Min.");
        assert!(cards.iter().any(|c| c.key == "dali:zone:3"));
        assert!(cards.iter().any(|c| c.key == "dali:hvac" && c.lines[0] == "Internes Relais"));
        assert!(cards.iter().any(|c| c.key == "dali:mode" && c.lines[0] == "Zonen · Tageslichtsteuerung"));
        let std = demo_data(Kind::DaliStandard, 1, 220, false);
        let sc = cards_for(Tab::DaliSettings, Kind::DaliStandard, &std);
        assert!(!sc.iter().any(|c| c.key == "dali:hvac" || c.key == "dali:muz"));
        let ft = cards_for(Tab::FineTuning, Kind::DaliStandard, &std);
        assert_eq!(ft.iter().map(|c| c.key.as_str()).collect::<Vec<_>>(), ["dali:desk", "dali:dimdlc", "dali:params"]);
        assert!(cards_for(Tab::DaliSettings, Kind::Master230, &std).is_empty());
        // broadcast
        let mut b = std.clone();
        b.set_zones_configuration(false, false);
        let bc = cards_for(Tab::DaliSettings, Kind::DaliStandard, &b);
        assert_eq!(bc[0].key, "dali:bc");
        assert_eq!(bc[0].lines[1], "Geräte ein- und ausschalten");
    }

    #[test]
    fn unassigned_and_counts() {
        let d = demo_data(Kind::DaliStandard, 1, 220, false);
        let mut ov = BTreeSet::new();
        assert!(unassigned(&d, &ov, 2).is_empty());
        ov.insert(0);
        assert_eq!(unassigned(&d, &ov, 2), vec![0]);
        assert_eq!(zone_count(&d, &ov, 2, 1), 2);
        // zone 2 is above a count of 1: its devices are free again
        assert_eq!(unassigned(&d, &ov, 1).len(), 4);
    }

    #[test]
    fn desk_checks() {
        assert_eq!(desk_values("100", "400"), Ok((100, 400)));
        assert!(desk_values("400", "100").is_err());
        assert!(desk_values("x", "100").is_err());
        assert!(desk_values("0", "70000").is_err());
        let mut d = demo_data(Kind::DaliStandard, 1, 220, false);
        assert_eq!(desk_line(&d, 1), "Nicht feinabgestimmt");
        d.set_z16(2, Z_DAYLIGHT, 100);
        d.set_z16(2, Z_DESK_MAX, 300);
        assert_eq!(desk_line(&d, 2), "EIN 400 lx, AUS 100 lx");
        single_zone_rule(&mut d, 2);
        assert_eq!((d.z16(1, Z_DAYLIGHT), d.z16(1, Z_DESK_MAX), d.z16(1, Z_DESK_FACTOR)), (100, 300, 90));
    }

    #[test]
    fn light_values_and_finish() {
        let mut d = demo_data(Kind::DaliStandard, 1, 220, false);
        let mut lv = LightVals::read(&d, 1);
        lv.lux = NO_LUX;
        lv.turn_on = 70;
        lv.auto_on = false;
        lv.write(&mut d, 2, false);
        assert_eq!(LightVals::read(&d, 2), lv);
        lv.lux = 500;
        lv.turn_on = 30;
        lv.write(&mut d, 2, false);
        assert_eq!(d.z8(2, Z_TURNON_LVL), 70);
        // commissioning end: backup restored, single zone -> desk factor 90
        d.backup = vec![(1, 300, 100)];
        d.set_z16(1, Z_SETPOINT, NO_LUX);
        d.set_z8(1, Z_TURNON_LVL, 10);
        d.set_zones_configuration(false, false);
        finish_commissioning(&mut d, 1, true);
        assert_eq!((d.z16(1, Z_SETPOINT), d.z8(1, Z_TURNON_LVL), d.z16(1, Z_DESK_FACTOR)), (300, 100, 90));
        assert!(d.backup.is_empty());
        assert!(d.zones_mode() && d.llm());
    }
}
