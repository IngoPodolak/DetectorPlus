// Buttons tab ("Taster") of the 230 V master, the DALI standard and the DALI
// comfort detector: wired inputs, Bluetooth buttons, DALI-2 push buttons and
// rotaries, press-and-hold timing. Rules: settings spec Part C, sections 0-4
// (push-button record, function mapping, function lists, per-kind pages).

use crate::detector::{Kind, Tab};
use crate::flows::{Block, Flow};
use crate::graphics::{self, Icon};
use crate::i18n::tr;
use crate::pages::{Card, PageCtx, Pages};
use crate::sensor::*;
use crate::theme::*;
use crate::widgets::{self, HeaderAction, GREY_TEXT, LIGHT_GREY};
use eframe::egui::{self, Align2, FontId, RichText, Sense, Stroke, pos2, vec2};

// ------------------------------------------------------------ functions ----

/// Function of a button input as offered in the lists (the original's
/// InputDeviceFunction). The "external trigger" value has no UI path in the
/// original and stores 0, so it is not offered here.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Func {
    #[default]
    NoAction,
    /// On and dimming up/down (byte 1).
    OnDim,
    /// On/off and dimming up/down (byte 2).
    OnOffDim,
    OnlyOff,
    Warmer,
    Cooler,
    WarmerCooler,
    /// Tunable white preset 1..=4.
    TwPreset(u8),
    Scene,
    Daylight,
    NightOn,
    NightOff,
    DoorOpen,
    DoorClosed,
    Level,
    OnlyOn,
    /// On/off of the 230 V Bluetooth buttons (byte 2).
    OnOff,
}

/// UI function -> (FUNCTION byte, parameter). `scene` is the scene index
/// 0..15 (scene number - 1), `level` the light level in percent.
pub fn encode(f: Func, scene: u8, level: u8) -> (u8, u8) {
    match f {
        Func::NoAction => (FN_NONE, 0),
        Func::OnDim => (FN_ONLY_ON, 0),
        Func::OnOffDim | Func::OnOff => (FN_ON_OFF, 0),
        Func::OnlyOff => (FN_ONLY_OFF, 255),
        Func::Warmer => (FN_TW_WARMER, 0),
        Func::Cooler => (FN_TW_COOLER, 0),
        Func::WarmerCooler => (FN_TW_DIM, 0),
        Func::TwPreset(n) => (FN_TW1 + n.clamp(1, 4) - 1, 0),
        Func::Scene => (FN_SCENE, scene.min(15)),
        Func::Daylight => (FN_AUTO, 0),
        Func::NightOn => (FN_NIGHT_ON, 0),
        Func::NightOff => (FN_NIGHT_OFF, 0),
        Func::DoorOpen => (FN_FDOOR_OPEN, 0),
        Func::DoorClosed => (FN_FDOOR_CLOSED, 0),
        Func::Level => (FN_LEVEL, level.clamp(10, 100)),
        Func::OnlyOn => (FN_ONLY_ON, 255),
    }
}

/// Stored (FUNCTION byte, parameter) -> UI function. Byte 1 with parameter
/// 255 is "only on", otherwise "on + dim"; unknown bytes read as on/off.
pub fn decode(byte: u8, param: u8) -> Func {
    match byte {
        FN_NONE => Func::NoAction,
        FN_ONLY_ON if param == 255 => Func::OnlyOn,
        FN_ONLY_ON => Func::OnDim,
        FN_ON_OFF => Func::OnOffDim,
        FN_ONLY_OFF => Func::OnlyOff,
        FN_TW_DIM => Func::WarmerCooler,
        FN_TW_WARMER => Func::Warmer,
        FN_TW_COOLER => Func::Cooler,
        FN_SCENE => Func::Scene,
        FN_FDOOR_OPEN => Func::DoorOpen,
        FN_FDOOR_CLOSED => Func::DoorClosed,
        11..=14 => Func::TwPreset(byte - FN_TW1 + 1),
        FN_AUTO => Func::Daylight,
        FN_NIGHT_ON => Func::NightOn,
        FN_NIGHT_OFF => Func::NightOff,
        FN_LEVEL => Func::Level,
        _ => Func::OnOffDim,
    }
}

/// Functions that always act on all zones (CFG zones forced to "all").
pub fn forces_all(f: Func) -> bool {
    matches!(f, Func::Scene | Func::TwPreset(_) | Func::NightOn | Func::NightOff | Func::DoorOpen | Func::DoorClosed)
}

/// Second switch function that belongs to the first (automatic pairing).
pub fn paired(f: Func) -> Option<Func> {
    match f {
        Func::NightOn => Some(Func::NightOff),
        Func::NightOff => Some(Func::NightOn),
        Func::DoorOpen => Some(Func::DoorClosed),
        Func::DoorClosed => Some(Func::DoorOpen),
        _ => None,
    }
}

/// An input being edited.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Draft {
    pub switch: bool,
    pub f1: Func,
    pub f2: Func,
    pub scene1: u8,
    pub scene2: u8,
    pub level1: u8,
    pub level2: u8,
    /// Ticked zone / channel bits (without the switch bit).
    pub cfg: u8,
}

impl Default for Draft {
    fn default() -> Self {
        Draft { switch: false, f1: Func::OnOffDim, f2: Func::NoAction, scene1: 0, scene2: 0, level1: 100, level2: 100, cfg: PB_ZONE1 }
    }
}

impl Draft {
    pub fn from_pb(pb: Pb) -> Draft {
        let f1 = decode(pb.f1, pb.p1);
        let f2 = decode(pb.f2, pb.p2);
        let lvl = |f: Func, p: u8| if f == Func::Level { p.clamp(10, 100) / 10 * 10 } else { 100 };
        let sc = |f: Func, p: u8| if f == Func::Scene { p.min(15) } else { 0 };
        Draft { switch: pb.cfg & PB_SWITCH != 0, f1, f2, scene1: sc(f1, pb.p1), scene2: sc(f2, pb.p2), level1: lvl(f1, pb.p1), level2: lvl(f2, pb.p2), cfg: pb.cfg & !PB_SWITCH }
    }
}

/// How the CFG byte is formed.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum CfgMode {
    /// OR of the ticked zones; scene/TW/night/door force all zones, the
    /// default daylight control adds the multizone bit.
    Zones,
    /// Broadcast mode: all zones (30).
    Broadcast,
    /// A fixed value (DALI standard Bluetooth buttons: 14).
    Fixed(u8),
}

/// The 5-byte record of an edited input.
pub fn build_record(d: &Draft, mode: CfgMode) -> Pb {
    let (f1, p1) = encode(d.f1, d.scene1, d.level1);
    let (f2, p2) = if d.switch { encode(d.f2, d.scene2, d.level2) } else { (FN_NONE, 0) };
    let funcs: &[Func] = if d.switch { &[d.f1, d.f2] } else { &[d.f1] };
    let mut cfg = match mode {
        CfgMode::Broadcast => PB_ALL_ZONES,
        CfgMode::Fixed(v) => v,
        CfgMode::Zones => {
            let mut c = d.cfg & (PB_ALL_ZONES | PB_RELAY | PB_MUZ);
            if funcs.iter().any(|f| forces_all(*f)) {
                c |= PB_ALL_ZONES;
            }
            if funcs.contains(&Func::Daylight) {
                c |= PB_MUZ;
            }
            c
        }
    };
    if d.switch {
        cfg |= PB_SWITCH;
    }
    Pb { cfg, f1, f2, p1, p2 }
}

/// What the function lists depend on.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Avail {
    pub tw: bool,
    pub scenes: bool,
    pub warm_cool: bool,
    pub llm: bool,
    pub presets: [bool; 4],
}

/// FunctionsForPushButton: (function, selectable).
pub fn push_button_funcs(a: &Avail) -> Vec<(Func, bool)> {
    let mut v = vec![(Func::OnDim, true), (Func::OnOffDim, true), (Func::OnlyOn, true), (Func::OnlyOff, true)];
    if !a.llm {
        v.push((Func::Scene, a.scenes));
        v.push((Func::Daylight, true));
    }
    v.push((Func::Level, true));
    if a.tw {
        v.push((Func::Warmer, true));
        v.push((Func::Cooler, true));
        if a.warm_cool {
            v.push((Func::WarmerCooler, true));
        }
        for n in 1..=4u8 {
            v.push((Func::TwPreset(n), a.presets[n as usize - 1]));
        }
    }
    v
}

/// FunctionsForBlePushButtons: as above; in broadcast mode only on/off + dim.
pub fn ble_funcs(a: &Avail, broadcast: bool) -> Vec<(Func, bool)> {
    push_button_funcs(a).into_iter().map(|(f, en)| (f, en && (!broadcast || f == Func::OnOffDim))).collect()
}

/// FunctionsForP47PushButton(isForBle = true), DALI standard.
pub fn p47_ble_funcs() -> Vec<(Func, bool)> {
    vec![(Func::OnDim, true), (Func::OnOffDim, true), (Func::OnlyOn, true), (Func::OnlyOff, true)]
}

/// FunctionsFor230VBlePushButton.
pub fn v230_ble_funcs() -> Vec<(Func, bool)> {
    vec![(Func::OnOff, true), (Func::OnlyOn, true)]
}

/// FunctionsForSwitches ("on" is the on + dim value, "off" only off).
pub fn switch_funcs(a: &Avail) -> Vec<(Func, bool)> {
    if a.llm {
        return vec![(Func::NoAction, true), (Func::OnDim, true), (Func::OnlyOff, true), (Func::Level, true)];
    }
    vec![
        (Func::NoAction, true),
        (Func::OnDim, true),
        (Func::OnlyOff, true),
        (Func::Scene, a.scenes),
        (Func::NightOn, true),
        (Func::NightOff, true),
        (Func::Daylight, true),
        (Func::Level, true),
        (Func::DoorOpen, true),
        (Func::DoorClosed, true),
    ]
}

/// List label of a function (`switch`: wording of the switch lists).
pub fn func_label(f: Func, switch: bool) -> String {
    match f {
        Func::NoAction => tr("Keine Aktion", "No action").into(),
        Func::OnDim if switch => tr("EIN", "ON").into(),
        Func::OnlyOff if switch => tr("AUS", "OFF").into(),
        Func::OnDim => tr("EIN und Dimmen (hoch/runter)", "ON and dim (up/down)").into(),
        Func::OnOffDim => tr("EIN/AUS und Dimmen (hoch/runter)", "ON/OFF and dim (up/down)").into(),
        Func::OnlyOff => tr("Nur ausschalten", "Switch off only").into(),
        Func::OnlyOn => tr("Nur einschalten", "Switch on only").into(),
        Func::OnOff => tr("EIN/AUS schalten", "Switch ON/OFF").into(),
        Func::Warmer => tr("Wärmer dimmen", "Dim warmer").into(),
        Func::Cooler => tr("Kühler dimmen", "Dim cooler").into(),
        Func::WarmerCooler => tr("Wärmer/kühler dimmen", "Dim warmer/cooler").into(),
        Func::TwPreset(n) => trf!("Tunable White Voreinstellung {n}", "Tunable White preset {n}"),
        Func::Scene => tr("Lichtszene", "Light scene").into(),
        Func::Daylight => tr("Standard Tageslichtsteuerung", "Standard daylight control").into(),
        Func::NightOn => tr("Nachtmodus EIN", "Night mode ON").into(),
        Func::NightOff => tr("Nachtmodus AUS", "Night mode OFF").into(),
        Func::DoorOpen => tr("Falttür offen", "Folding door open").into(),
        Func::DoorClosed => tr("Falttür geschlossen", "Folding door closed").into(),
        Func::Level => tr("EIN bei festem Lichtwert", "ON at fixed light level").into(),
    }
}

/// Short text for summaries.
fn func_short(f: Func, scene: u8, level: u8) -> String {
    match f {
        Func::NoAction => tr("Keine Aktion", "No action").into(),
        Func::OnDim => tr("EIN + Dimmen", "ON + dim").into(),
        Func::OnOffDim => tr("EIN/AUS + Dimmen", "ON/OFF + dim").into(),
        Func::OnlyOff => tr("Nur AUS", "OFF only").into(),
        Func::OnlyOn => tr("Nur EIN", "ON only").into(),
        Func::OnOff => tr("EIN/AUS", "ON/OFF").into(),
        Func::Scene => trf!("Lichtszene {}", "Light scene {}", scene + 1),
        Func::Level => trf!("EIN mit {level} %", "ON at {level} %"),
        Func::TwPreset(n) => trf!("TW-Voreinstellung {n}", "TW preset {n}"),
        f => func_label(f, false),
    }
}

/// "Zone 1, Zone 2", "Alle Zonen", "Multizone", "Internes Relais".
pub fn zones_text(cfg: u8) -> String {
    let mut v: Vec<String> = Vec::new();
    if cfg & PB_ALL_ZONES == PB_ALL_ZONES {
        v.push(tr("Alle Zonen", "All zones").into());
    } else {
        for n in 1..=4u8 {
            if cfg & (1 << n) != 0 {
                v.push(trf!("Zone {n}", "Zone {n}"));
            }
        }
    }
    if cfg & PB_MUZ != 0 {
        v.push(tr("Multizone", "Multizone").into());
    }
    if cfg & PB_RELAY != 0 {
        v.push(tr("Internes Relais", "Internal relay").into());
    }
    if v.is_empty() { tr("Keine Zone", "No zone").into() } else { v.join(", ") }
}

fn channels_text(cfg: u8) -> String {
    match (cfg & PB_ZONE1 != 0, cfg & PB_ZONE2 != 0) {
        (true, true) => tr("Kanal 1 und 2", "Channel 1 and 2").into(),
        (false, true) => tr("Kanal 2", "Channel 2").into(),
        (true, false) => tr("Kanal 1", "Channel 1").into(),
        _ => tr("Kein Kanal", "No channel").into(),
    }
}

fn hold_text(ms: u16) -> String {
    match ms {
        500 => tr("0,5 Sekunden", "0.5 seconds").into(),
        1000 => tr("1 Sekunde", "1 second").into(),
        1600 => tr("1,6 Sekunden", "1.6 seconds").into(),
        v => {
            let s = format!("{}", v as f32 / 1000.0);
            if crate::i18n::en() { format!("{s} seconds") } else { format!("{} Sekunden", s.replace('.', ",")) }
        }
    }
}

const HOLD: [u16; 3] = [500, 1000, 1600];
const LEARN_SECS: u64 = 30;
const LEVELS: [u8; 10] = [10, 20, 30, 40, 50, 60, 70, 80, 90, 100];
/// 230 V motion detectors without Bluetooth buttons.
const NO_BLE: [&str; 6] = ["353-602111", "353-702111", "353-600111", "353-601111", "353-700111", "353-701111"];

// ---------------------------------------------------------- data helpers ----

fn avail(d: &SensorData) -> Avail {
    let mut presets = [false; 4];
    for (k, p) in d.tw_presets.iter().enumerate() {
        presets[k] = p.0 != 0 && p.0 != 65535;
    }
    Avail { tw: d.tw_available(), scenes: !scene_list(d).is_empty(), warm_cool: d.fw_at_least(221), llm: d.llm(), presets }
}

/// Scene indices that at least one luminaire takes part in.
fn scene_list(d: &SensorData) -> Vec<u8> {
    (0..16u8).filter(|&s| d.devices.iter().any(|x| x.scenes[s as usize] != 255)).collect()
}

fn zone_bits(d: &SensorData) -> u8 {
    d.used_zones().iter().fold(0u8, |a, n| a | (1 << *n))
}

/// Bits the zone checkboxes offer (zones with devices, multizone, relay).
fn offered_bits(d: &SensorData, relay: bool) -> u8 {
    let mut b = zone_bits(d);
    if d.zones.in_muz > 0 {
        b |= PB_MUZ;
    }
    if relay && d.relay() == RELAY_LIGHTING {
        b |= PB_RELAY;
    }
    b
}

fn ch2_lighting(c: &PageCtx) -> bool {
    c.model.channels > 1 && c.data.z8(2, Z_TYPE) != ZT_HVAC
}

fn broadcast(c: &PageCtx) -> bool {
    !c.data.zones_mode()
}

fn ble_shown(c: &PageCtx) -> bool {
    let on = c.data.bit(UC_FUNC1, F1_BLE_PB);
    match c.model.kind {
        Kind::Master230 => on && !NO_BLE.contains(&c.model.article) && c.data.fw_at_least(217),
        Kind::DaliStandard => on && c.data.fw_at_least(218),
        Kind::DaliComfort => true,
        _ => false,
    }
}

fn mac_text(m: [u8; 3]) -> String {
    format!("{:02X}:{:02X}:{:02X}", m[0], m[1], m[2])
}

/// Input device holds push-button instances (instance type 1).
fn is_pb_input(t: &[u8]) -> bool {
    t.contains(&1)
}

/// Input device is a rotary (instance type 2, as the detector reports it).
fn is_rotary_input(t: &[u8]) -> bool {
    t.contains(&2)
}

fn dali2_inputs(d: &SensorData) -> usize {
    (0..4).filter(|&m| d.dali_pb_sa(m) != 255).map(|m| (0..4).filter(|&k| d.dali_pb(m, k).1 != 255).count()).sum()
}

fn rotary_count(d: &SensorData) -> usize {
    d.rotaries.iter().filter(|r| r.0 != 255).count()
}

/// Summary of a record on the comfort / DALI pages.
fn pb_summary(pb: Pb, bc: bool) -> String {
    let d = Draft::from_pb(pb);
    let zones = if bc { "Broadcast".to_string() } else { zones_text(pb.cfg) };
    if d.switch {
        format!("{} {} / {} · {}", tr("Schalter:", "Switch:"),func_short(if d.f1 == Func::OnDim { Func::OnlyOn } else { d.f1 }, d.scene1, d.level1), func_short(if d.f2 == Func::OnlyOff { Func::OnlyOff } else { d.f2 }, d.scene2, d.level2), zones)
    } else if pb.f1 == FN_NONE {
        tr("Nicht belegt", "Not assigned").into()
    } else {
        format!("{} · {}", func_short(d.f1, d.scene1, d.level1), zones)
    }
}

fn v230_ble_summary(pb: Pb) -> String {
    let f = if pb.f1 == FN_ONLY_ON { tr("Nur EIN schalten", "Switch ON only") } else { tr("EIN/AUS schalten", "Switch ON/OFF") };
    format!("{f} · {}", channels_text(pb.cfg))
}

// ------------------------------------------------------------- widgets ----

/// Scrollable body above the footer (`reserve` = footer height).
fn body(ui: &mut egui::Ui, salt: &str, reserve: f32, add: impl FnOnce(&mut egui::Ui)) {
    let h = (ui.available_height() - reserve).max(120.0);
    egui::ScrollArea::vertical().id_salt(salt).auto_shrink([false, false]).max_height(h).show(ui, add);
    ui.add_space(10.0);
}

/// Radio list with greyed (not selectable) entries.
fn func_list(ui: &mut egui::Ui, v: &mut Func, opts: &[(Func, bool)], switch: bool) {
    for (f, en) in opts {
        let w = ui.available_width();
        let (r, resp) = ui.allocate_exact_size(vec2(w, 52.0), if *en { Sense::click() } else { Sense::hover() });
        let p = ui.painter();
        p.rect_filled(r, 12.0, if resp.hovered() && *en { CARD_HOVER() } else { CARD() });
        let col = if *en { TEXT() } else { LIGHT_GREY() };
        let cc = pos2(r.left() + 30.0, r.center().y);
        p.circle_stroke(cc, 10.0, Stroke::new(1.5_f32, col));
        if *v == *f {
            p.circle_filled(cc, 6.0, if *en { AMBER_TEXT() } else { LIGHT_GREY() });
        }
        p.text(pos2(r.left() + 56.0, r.center().y), Align2::LEFT_CENTER, func_label(*f, switch), FontId::proportional(17.0), col);
        if *en && resp.clicked() {
            *v = *f;
        }
        ui.add_space(4.0);
    }
}

/// White list row with title, grey subtitle and chevron; amber when highlighted.
fn list_row(ui: &mut egui::Ui, title_text: &str, sub: &str, hl: bool) -> bool {
    let w = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(vec2(w, 66.0), Sense::click());
    let p = ui.painter();
    let fill = if hl { AMBER_ROW() } else if resp.hovered() { CARD_HOVER() } else { CARD() };
    p.rect_filled(r, 12.0, fill);
    p.text(pos2(r.left() + 20.0, r.top() + 12.0), Align2::LEFT_TOP, title_text, FontId::proportional(18.0), TEXT());
    p.text(pos2(r.left() + 20.0, r.top() + 38.0), Align2::LEFT_TOP, sub, FontId::proportional(15.0), GREY_TEXT());
    graphics::chevron(p, pos2(r.right() - 30.0, r.center().y), TEXT(), false);
    ui.add_space(4.0);
    resp.clicked()
}

fn grey(ui: &mut egui::Ui, label: &str, enabled: bool) -> bool {
    ui.add_enabled(enabled, egui::Button::new(RichText::new(label).size(16.0)).fill(CARD_HI()).corner_radius(22.0).min_size(vec2(180.0, 40.0))).clicked()
}

/// Ticked, not changeable row (fixed zone choice).
fn fixed_row(ui: &mut egui::Ui, text: &str) {
    let mut on = true;
    widgets::check_row(ui, &mut on, text, false);
}

/// Zone checkboxes of the comfort pages: zones with devices, multizone,
/// internal relay. `forced`: the function acts on all zones anyway.
fn zone_checks(ui: &mut egui::Ui, cfg: &mut u8, d: &SensorData, relay: bool, forced: bool) {
    let zones = d.used_zones();
    if zones.is_empty() {
        widgets::info(ui, tr("Keine Zone mit Leuchten gefunden. Weise zuerst Leuchten den Zonen zu.", "No zone with luminaires found. Assign luminaires to the zones first."));
    }
    for n in zones {
        let bit = 1u8 << n;
        let mut on = forced || *cfg & bit != 0;
        if widgets::check_row(ui, &mut on, &trf!("Zone {n}", "Zone {n}"), !forced) {
            *cfg = if on { *cfg | bit } else { *cfg & !bit };
        }
    }
    let mut extra = vec![];
    if d.zones.in_muz > 0 {
        extra.push((PB_MUZ, tr("Multizone", "Multizone")));
    }
    if relay && d.relay() == RELAY_LIGHTING {
        extra.push((PB_RELAY, tr("Internes Relais", "Internal relay")));
    }
    for (bit, name) in extra {
        let mut on = *cfg & bit != 0;
        if widgets::check_row(ui, &mut on, name, true) {
            *cfg = if on { *cfg | bit } else { *cfg & !bit };
        }
    }
    if forced {
        widgets::info(ui, tr("Diese Funktion wirkt immer auf alle Zonen.", "This function always acts on all zones."));
    }
}

// ---------------------------------------------------------------- pages ----

#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    /// 230 V wired button T1 / T2.
    Wired230(usize),
    /// DALI standard wired button T1.
    StdT1,
    /// Press-and-hold timing.
    Timing,
    /// DALI comfort: 230 V inputs T1..T4.
    WiredList,
    WiredBehaviour(usize),
    WiredPush(usize),
    WiredSwitch1(usize),
    WiredSwitch2(usize),
    BleList,
    BleAdd,
    BleFunc { dev: usize, input: usize, mac: [u8; 3], new: bool },
    Dali2List,
    Dali2Add,
    Dali2Func { dev: usize, k: usize, sa: u8, instance: u8, new: bool },
    RotaryList,
    RotaryFunc { idx: usize, sa: u8, new: bool },
}

#[derive(Clone, PartialEq, Debug)]
enum Popup {
    Info(String, String),
    RemoveBle { dev: usize, input: usize },
    RemoveDali { dev: usize, k: usize, sa: u8 },
    RemoveRotary { idx: usize, sa: u8, cfg: u8 },
    AskScan,
    NoneFound { again: bool },
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum After {
    /// Saved: keep this many pages.
    Pop(usize),
    /// Bluetooth buttons switched on.
    Activated,
    /// A button was pressed during a learn run.
    Learned { dali: bool, identify: bool },
    /// DALI-2 input device search.
    Scan,
    /// Rotary search.
    RotaryScan,
}

#[derive(Default)]
pub struct ButtonPages {
    stack: Vec<Page>,
    draft: Draft,
    /// Wired record of the simple T1/T2 pages.
    rec: Pb,
    hold: u16,
    popup: Option<Popup>,
    /// Running job: (op tag, what to do when it ends, start time).
    pending: Option<(String, After, f64)>,
    /// Pressed button to highlight: (MAC or [short address], input/instance, until).
    highlight: Option<(Vec<u8>, u8, f64)>,
    dali2_started: bool,
    scan_fails: u8,
}

impl ButtonPages {
    fn start(&mut self, c: &mut PageCtx, op: &str, flow: Flow, d: SensorData, after: After) {
        c.job(op, flow, d);
        self.pending = Some((op.to_string(), after, c.now));
    }

    /// Stack length that keeps the list page matching `p` (0 = close).
    fn keep(&self, p: impl Fn(&Page) -> bool) -> usize {
        self.stack.iter().position(p).map(|i| i + 1).unwrap_or(0)
    }

    fn learn(&mut self, c: &mut PageCtx, dali: bool, identify: bool) {
        *c.toast = None;
        let d = c.data.clone();
        self.start(c, if dali { "btn:learn-dali" } else { "btn:learn-ble" }, Flow::Learn { dali, secs: LEARN_SECS }, d, After::Learned { dali, identify });
    }

    /// Draft for an input that has no function yet.
    fn new_draft(c: &PageCtx) -> Draft {
        let mut d = Draft::default();
        match c.model.kind {
            Kind::Master230 => {
                d.f1 = Func::OnOff;
                d.cfg = PB_ZONE1;
            }
            Kind::DaliStandard => d.cfg = 14,
            _ => {
                let z = zone_bits(c.data);
                d.cfg = if broadcast(c) || z == 0 { PB_ALL_ZONES } else { z };
            }
        }
        d
    }

    fn poll(&mut self, c: &mut PageCtx) {
        let Some((op, after, since)) = self.pending.clone() else { return };
        let Some(r) = c.finished(&op) else {
            // the job was never run (no connection): give the page back
            if !c.is_busy() && c.now - since > 10.0 {
                self.pending = None;
            }
            return;
        };
        self.pending = None;
        if let Err(e) = r {
            *c.toast = Some((e, false));
            return;
        }
        match after {
            After::Pop(n) => {
                self.stack.truncate(n);
                *c.toast = Some((tr("Gespeichert.", "Saved.").into(), true));
            }
            After::Activated => *c.toast = Some((tr("Bluetooth-Taster sind eingeschaltet.", "Bluetooth buttons are switched on.").into(), true)),
            After::Scan => {
                let n = c.data.count_103.0;
                if n == 0 && c.data.inputs.is_empty() {
                    self.scan_fails = self.scan_fails.saturating_add(1);
                    self.popup = Some(Popup::NoneFound { again: self.scan_fails >= 2 });
                } else {
                    self.scan_fails = 0;
                    self.dali2_started = true;
                    *c.toast = Some((trf!("{} DALI-2-Eingabegeräte gefunden.", "{} DALI-2 input devices found.", n.max(c.data.inputs.len() as u8)), true));
                }
            }
            After::RotaryScan => {
                let n = c.data.inputs.iter().filter(|(_, t)| is_rotary_input(t)).count();
                *c.toast = Some((trf!("{n} Drehregler gefunden.", "{n} rotaries found."), true));
            }
            After::Learned { dali, identify } => self.learned(c, dali, identify),
        }
    }

    fn learned(&mut self, c: &mut PageCtx, dali: bool, identify: bool) {
        let Some((id, input)) = c.data.learned.clone() else {
            *c.toast = Some((tr("Kein Tastendruck erkannt.", "No button press detected.").into(), false));
            return;
        };
        if identify {
            let known = if dali {
                let sa = *id.first().unwrap_or(&255);
                (0..4).any(|m| c.data.dali_pb_sa(m) == sa) || c.data.rotaries.iter().any(|r| r.0 == sa)
            } else {
                id.len() >= 3 && (0..4).any(|m| c.data.ble_mac(m)[..] == id[..3])
            };
            *c.toast = Some((if known { tr("Taster erkannt – er ist markiert.", "Button recognized – it is highlighted.").into() } else { tr("Dieser Taster ist noch nicht eingerichtet.", "This button is not set up yet.").into() }, known));
            self.highlight = Some((id, input, c.now + 5.0));
            return;
        }
        // the add page is replaced by the function page (or closed on a popup)
        if matches!(self.stack.last(), Some(Page::BleAdd | Page::Dali2Add)) {
            self.stack.pop();
        }
        if dali {
            let sa = *id.first().unwrap_or(&255);
            let d = c.data;
            let dev = (0..4).find(|&m| d.dali_pb_sa(m) == sa).or_else(|| (0..4).find(|&m| d.dali_pb_sa(m) == 255));
            let slot = dev.and_then(|m| (0..4).find(|&k| d.dali_pb(m, k).1 == input).or_else(|| (0..4).find(|&k| d.dali_pb(m, k).1 == 255)).map(|k| (m, k)));
            let Some((dev, k)) = slot else {
                self.popup = Some(Popup::Info(tr("Kein freier Platz", "No free slot").into(), tr("Der Melder unterstützt nur 4 DALI-2-Taster mit höchstens 4 Eingängen pro Gerät.", "The detector supports only 4 DALI-2 push buttons with up to 4 inputs per device.").into()));
                return;
            };
            let (pb, inst) = d.dali_pb(dev, k);
            let new = inst == 255 || d.dali_pb_sa(dev) != sa;
            self.draft = if new { Self::new_draft(c) } else { Draft::from_pb(pb) };
            self.stack.push(Page::Dali2Func { dev, k, sa, instance: input, new });
        } else {
            if id.len() < 3 {
                *c.toast = Some((tr("Unbekannte Antwort des Melders.", "Unknown response from the detector.").into(), false));
                return;
            }
            let mac = [id[0], id[1], id[2]];
            let input = (input as usize).min(3);
            let Some(dev) = c.data.ble_slot_for(mac) else {
                self.popup = Some(Popup::Info(tr("Maximale Anzahl an Bluetooth-Tastern erreicht", "Maximum number of Bluetooth buttons reached").into(), tr("Du kannst nur 4 Bluetooth-Taster hinzufügen. Entferne zuerst einen anderen Taster.", "You can add only 4 Bluetooth buttons. Remove another button first.").into()));
                return;
            };
            let pb = if c.data.ble_mac(dev) == mac { c.data.ble_pb(dev, input) } else { Pb::default() };
            let new = pb == Pb::default();
            self.draft = if new { Self::new_draft(c) } else { Draft::from_pb(pb) };
            self.stack.push(Page::BleFunc { dev, input, mac, new });
        }
    }

    fn highlighted(&self, id: &[u8], input: Option<u8>, now: f64) -> bool {
        match &self.highlight {
            Some((h, i, until)) => now < *until && h[..] == *id && input.is_none_or(|x| x == *i),
            None => false,
        }
    }

    fn heading(&self, p: Page, c: &PageCtx) -> (String, String) {
        let s = |a: &str, b: &str| (a.to_string(), b.to_string());
        let how = tr("Lege fest, wie sich der Taster verhält.", "Set how the push button behaves.");
        match p {
            Page::Wired230(i) => (trf!("Taster T{}", "Push button T{}", i + 1), how.into()),
            Page::StdT1 => s(tr("Taster T1", "Push button T1"), how),
            Page::Timing => s(tr("Tastverzögerung", "Press delay"), tr("Wähle, wie lange du einen Taster gedrückt halten musst, bevor das Licht gedimmt wird (heller, dunkler, wärmer, kühler). Das gilt für alle Taster.", "Choose how long a button must be held before the light is dimmed (brighter, darker, warmer, cooler). This applies to all buttons.")),
            Page::WiredList => s(tr("230V Tastereingänge", "230V button inputs"), tr("Wähle einen Eingang, um seine Funktion festzulegen.", "Choose an input to set its function.")),
            Page::WiredBehaviour(i) => (trf!("230V Tastereingang T{}", "230V button input T{}", i + 1), tr("Was ist an diesem Eingang angeschlossen?", "What is connected to this input?").into()),
            Page::WiredPush(i) => (trf!("Taster T{}", "Push button T{}", i + 1), tr("Aktion beim Drücken", "Action on press").into()),
            Page::WiredSwitch1(i) => (trf!("Schalter T{}", "Switch T{}", i + 1), tr("Aktion, wenn der Schalter geschlossen wird", "Action when the switch is closed").into()),
            Page::WiredSwitch2(i) => {
                let night = matches!(self.draft.f1, Func::NightOn | Func::NightOff);
                (trf!("Schalter T{}", "Switch T{}", i + 1), if night { tr("Funktion bei Deaktivierung", "Function on deactivation").into() } else { tr("Aktion, wenn der Schalter geöffnet wird", "Action when the switch is opened").into() })
            }
            Page::BleList => {
                if c.data.bit(UC_FUNC1, F1_BLE_PB) {
                    s(tr("Bluetooth-Taster", "Bluetooth buttons"), tr("Tippe auf einen Eingang, um seine Funktion zu ändern.", "Tap an input to change its function."))
                } else {
                    s(tr("Bluetooth-Taster", "Bluetooth buttons"), "")
                }
            }
            Page::BleAdd => s(tr("Bluetooth-Eingang hinzufügen", "Add Bluetooth input"), tr("Drücke kurz die Taste des Bluetooth-Tasters, die du einrichten möchtest.", "Briefly press the key of the Bluetooth button you want to set up.")),
            Page::BleFunc { input, .. } => (trf!("Bluetooth-Eingang {}", "Bluetooth input {}", input + 1), tr("Lege fest, was dieser Eingang bewirkt.", "Set what this input does.").into()),
            Page::Dali2List => s(tr("DALI-2 Taster", "DALI-2 push buttons"), tr("Taster-Module am DALI-Bus und ihre Eingänge.", "Push-button modules on the DALI bus and their inputs.")),
            Page::Dali2Add => s(tr("DALI-2-Eingang hinzufügen", "Add DALI-2 input"), tr("Drücke kurz die Taste am DALI-2-Taster, die du einrichten möchtest.", "Briefly press the key on the DALI-2 push button you want to set up.")),
            Page::Dali2Func { instance, sa, .. } => (trf!("DALI-2-Eingang {} (A{sa})", "DALI-2 input {} (A{sa})", instance + 1), tr("Dieser DALI-2-Eingang steuert", "This DALI-2 input controls").into()),
            Page::RotaryList => s(tr("DALI-2-Drehregler", "DALI-2 rotaries"), tr("Höchstens 4 Drehregler können dem Melder zugewiesen werden.", "A maximum of 4 rotaries can be assigned to the detector.")),
            Page::RotaryFunc { idx, sa, .. } => (trf!("Drehregler {} (A{sa})", "Rotary {} (A{sa})", idx + 1), tr("Lege fest, was dieser Drehregler steuert.", "Set what this rotary controls.").into()),
        }
    }

    // ---- simple pages

    fn p_wired230(&mut self, ui: &mut egui::Ui, c: &mut PageCtx, free: bool, i: usize) {
        let two = ch2_lighting(c);
        body(ui, "b230", 80.0, |ui| {
            widgets::section(ui, tr("Verhalten des Tasters", "Button behavior"));
            widgets::option_list(ui, &mut self.rec.f1, &[(FN_ONLY_ON, tr("Nur EIN schalten", "Switch ON only").into()), (FN_ON_OFF, tr("EIN/AUS schalten", "Switch ON/OFF").into())]);
            widgets::info(ui, tr("„Nur EIN schalten“: Mit dem Taster schaltest du das Licht nur ein. „EIN/AUS schalten“: Du schaltest das Licht damit ein und aus.", "“Switch ON only”: the button only switches the light on. “Switch ON/OFF”: the button switches the light on and off."));
            if two {
                widgets::section(ui, tr("Dieser Taster steuert", "This button controls"));
                if i == 0 {
                    fixed_row(ui, tr("Steuert Kanal 1", "Controls channel 1"));
                    let mut ch2 = self.rec.cfg & PB_ZONE2 != 0;
                    widgets::check_row(ui, &mut ch2, tr("Steuert Kanal 2", "Controls channel 2"), true);
                    self.rec.cfg = if ch2 { PB_ZONE1 | PB_ZONE2 } else { PB_ZONE1 };
                } else {
                    fixed_row(ui, tr("Steuert Kanal 2", "Controls channel 2"));
                }
            }
        });
        if widgets::done_button(ui, tr("Fertig", "Done"), free) {
            let mut pb = self.rec;
            pb.cfg = if i == 0 { if two && pb.cfg & PB_ZONE2 != 0 { PB_ZONE1 | PB_ZONE2 } else { PB_ZONE1 } } else { PB_ZONE2 };
            let mut d = c.data.clone();
            d.set_wired_pb(i, pb);
            let n = self.stack.len() - 1;
            self.start(c, "btn:save", Flow::Upload(vec![Block::Wired]), d, After::Pop(n));
        }
    }

    fn p_std_t1(&mut self, ui: &mut egui::Ui, c: &mut PageCtx, free: bool) {
        body(ui, "bstd", 80.0, |ui| {
            widgets::section(ui, tr("Verhalten des Tasters", "Button behavior"));
            widgets::option_list(ui, &mut self.rec.f1, &[(FN_ONLY_ON, tr("Nur Einschalten und Hoch-/Herunterdimmen", "Switch on only and dim up/down").into()), (FN_ON_OFF, tr("EIN-/AUS schalten und Hoch-/Herunterdimmen", "Switch ON/OFF and dim up/down").into())]);
            widgets::info(ui, tr("Kurz drücken schaltet, gedrückt halten dimmt.", "A short press switches, press and hold dims."));
            widgets::section(ui, tr("Dieser Taster steuert", "This button controls"));
            fixed_row(ui, tr("Alle Zonen", "All zones"));
        });
        if widgets::done_button(ui, tr("Fertig", "Done"), free) {
            let mut pb = self.rec;
            pb.cfg = PB_ALL_ZONES;
            let mut d = c.data.clone();
            d.set_wired_pb(0, pb);
            let n = self.stack.len() - 1;
            self.start(c, "btn:save", Flow::Upload(vec![Block::Wired]), d, After::Pop(n));
        }
    }

    fn p_timing(&mut self, ui: &mut egui::Ui, c: &mut PageCtx, free: bool) {
        body(ui, "btiming", 80.0, |ui| {
            let opts: Vec<(u16, String)> = HOLD.iter().map(|&v| (v, hold_text(v))).collect();
            widgets::option_list(ui, &mut self.hold, &opts);
        });
        if widgets::done_button(ui, tr("Fertig", "Done"), free && HOLD.contains(&self.hold)) {
            let mut d = c.data.clone();
            d.set_u16(UC_T_SP, self.hold);
            d.set_u16(UC_T_LP, self.hold);
            let n = self.stack.len() - 1;
            self.start(c, "btn:save", Flow::Upload(vec![Block::UserConfig]), d, After::Pop(n));
        }
    }

    // ---- DALI comfort 230 V inputs

    fn p_wired_list(&mut self, ui: &mut egui::Ui, c: &mut PageCtx) {
        let bc = broadcast(c);
        let mut open = None;
        body(ui, "bwlist", 80.0, |ui| {
            for k in 0..4 {
                let pb = c.data.wired_pb(k);
                if list_row(ui, &trf!("230V Tastereingang T{}", "230V button input T{}", k + 1), &pb_summary(pb, bc), false) {
                    open = Some(k);
                }
            }
        });
        if widgets::done_button(ui, tr("Fertig", "Done"), true) {
            self.stack.pop();
            return;
        }
        if let Some(k) = open {
            self.draft = Draft::from_pb(c.data.wired_pb(k));
            self.stack.push(Page::WiredBehaviour(k));
        }
    }

    fn p_wired_behaviour(&mut self, ui: &mut egui::Ui, c: &mut PageCtx, k: usize) {
        body(ui, "bwbeh", 80.0, |ui| {
            widgets::option_list(ui, &mut self.draft.switch, &[(false, tr("Taster (1 Schaltzustand)", "Push button (1 switching state)").into()), (true, tr("Schalter (2 Schaltzustände)", "Switch (2 switching states)").into())]);
            widgets::info(ui, tr("Ein Taster federt nach dem Drücken zurück. Ein Schalter bleibt in seiner Stellung (geschlossen oder geöffnet).", "A push button springs back after being pressed. A switch stays in its position (closed or open)."));
        });
        if widgets::done_button(ui, tr("Weiter", "Next"), true) {
            let stored = c.data.wired_pb(k);
            let sw = self.draft.switch;
            let mut d = Draft::from_pb(stored);
            d.switch = sw;
            let a = avail(c.data);
            if sw {
                let list = switch_funcs(&a);
                let ok = |f: Func| list.iter().any(|(x, en)| *x == f && *en);
                if stored.f1 == FN_ON_OFF && stored.f2 == FN_NONE {
                    d.f1 = Func::OnDim;
                } else if d.f1 == Func::OnlyOn {
                    d.f1 = Func::OnDim;
                }
                if !ok(d.f1) {
                    d.f1 = Func::OnDim;
                }
                if !ok(d.f2) {
                    d.f2 = Func::NoAction;
                }
                self.draft = d;
                self.stack.push(Page::WiredSwitch1(k));
            } else {
                let list = push_button_funcs(&a);
                if !list.iter().any(|(x, en)| *x == d.f1 && *en) {
                    d.f1 = Func::OnOffDim;
                }
                if d.cfg & (PB_ALL_ZONES | PB_MUZ | PB_RELAY) == 0 {
                    d.cfg = Self::new_draft(c).cfg;
                }
                self.draft = d;
                self.stack.push(Page::WiredPush(k));
            }
        }
    }

    /// Scene / level pickers below a function list.
    fn sub_pickers(ui: &mut egui::Ui, d: &SensorData, f: Func, scene: &mut u8, level: &mut u8, salt: &str) {
        if f == Func::Scene {
            let list = scene_list(d);
            widgets::section(ui, tr("Lichtszene", "Light scene"));
            widgets::info(ui, &trf!("{} Lichtszenen gefunden", "{} light scenes found", list.len()));
            if !list.is_empty() && !list.contains(scene) {
                *scene = list[0];
            }
            widgets::combo(ui, (salt, "scene"), tr("Lichtszene", "Light scene"), scene, &list, |s| trf!("Lichtszene {}", "Light scene {}", s + 1));
        }
        if f == Func::Level {
            widgets::section(ui, tr("Lichtstärke", "Light level"));
            widgets::combo(ui, (salt, "level"), tr("Lichtstärke", "Light level"), level, &LEVELS, |v| format!("{v} %"));
        }
    }

    fn func_info(ui: &mut egui::Ui) {
        widgets::info(ui, tr("Ausgegraute Funktionen musst du zuerst einrichten (z. B. Lichtszenen oder Tunable White). Dimmen, wärmer und kühler wirken, solange du den Taster gedrückt hältst.", "Greyed-out functions must be set up first (e.g. light scenes or Tunable White). Dimming, warmer and cooler act as long as you hold the button."));
    }

    /// Zone part of a comfort function page; returns the CFG mode.
    fn zone_part(ui: &mut egui::Ui, c: &PageCtx, draft: &mut Draft, relay: bool, title_text: &str) -> CfgMode {
        widgets::section(ui, title_text);
        if broadcast(c) {
            fixed_row(ui, tr("Broadcast", "Broadcast"));
            return CfgMode::Broadcast;
        }
        let forced = forces_all(draft.f1) || (draft.switch && forces_all(draft.f2));
        zone_checks(ui, &mut draft.cfg, c.data, relay, forced);
        CfgMode::Zones
    }

    /// Record from the draft with zones limited to what is offered; None if no zone.
    fn record(&self, c: &PageCtx, mode: CfgMode, relay: bool) -> Option<Pb> {
        let mut d = self.draft;
        if mode == CfgMode::Zones {
            d.cfg &= offered_bits(c.data, relay);
        }
        let pb = build_record(&d, mode);
        (pb.cfg & (PB_ALL_ZONES | PB_MUZ | PB_RELAY) != 0).then_some(pb)
    }

    fn p_wired_push(&mut self, ui: &mut egui::Ui, c: &mut PageCtx, free: bool, k: usize) {
        let a = avail(c.data);
        let list = push_button_funcs(&a);
        let mut mode = CfgMode::Zones;
        body(ui, "bwpush", 80.0, |ui| {
            widgets::section(ui, tr("Aktion beim Drücken", "Action on press"));
            func_list(ui, &mut self.draft.f1, &list, false);
            Self::sub_pickers(ui, c.data, self.draft.f1, &mut self.draft.scene1, &mut self.draft.level1, "wp");
            Self::func_info(ui);
            mode = Self::zone_part(ui, c, &mut self.draft, true, tr("Dieser Taster steuert", "This button controls"));
        });
        let rec = self.record(c, mode, true);
        if widgets::done_button(ui, tr("Fertig", "Done"), free && rec.is_some()) {
            if let Some(pb) = rec {
                let mut d = c.data.clone();
                d.set_wired_pb(k, pb);
                let n = self.keep(|p| *p == Page::WiredList);
                self.start(c, "btn:save", Flow::Upload(vec![Block::Wired]), d, After::Pop(n));
            }
        }
    }

    fn p_wired_switch1(&mut self, ui: &mut egui::Ui, c: &mut PageCtx, k: usize) {
        let list = switch_funcs(&avail(c.data));
        body(ui, "bws1", 80.0, |ui| {
            widgets::section(ui, tr("Aktion, wenn der Schalter geschlossen wird", "Action when the switch is closed"));
            func_list(ui, &mut self.draft.f1, &list, true);
            Self::sub_pickers(ui, c.data, self.draft.f1, &mut self.draft.scene1, &mut self.draft.level1, "ws1");
            Self::func_info(ui);
        });
        if widgets::done_button(ui, tr("Weiter", "Next"), true) {
            if let Some(p) = paired(self.draft.f1) {
                self.draft.f2 = p;
            } else if paired(self.draft.f2).is_some() {
                self.draft.f2 = Func::NoAction;
            }
            self.stack.push(Page::WiredSwitch2(k));
        }
    }

    fn p_wired_switch2(&mut self, ui: &mut egui::Ui, c: &mut PageCtx, free: bool, k: usize) {
        let pair = paired(self.draft.f1);
        let list = match pair {
            Some(p) => vec![(p, true)],
            None => switch_funcs(&avail(c.data)).into_iter().filter(|(f, _)| paired(*f).is_none()).collect(),
        };
        let mut mode = CfgMode::Zones;
        body(ui, "bws2", 80.0, |ui| {
            let night = matches!(self.draft.f1, Func::NightOn | Func::NightOff);
            widgets::section(ui, if night { tr("Funktion bei Deaktivierung", "Function on deactivation") } else { tr("Aktion, wenn der Schalter geöffnet wird", "Action when the switch is opened") });
            func_list(ui, &mut self.draft.f2, &list, true);
            if pair.is_some() {
                widgets::info(ui, tr("Diese Aktion gehört zur Aktion beim Schließen und wird automatisch gewählt.", "This action belongs to the action on closing and is chosen automatically."));
            }
            Self::sub_pickers(ui, c.data, self.draft.f2, &mut self.draft.scene2, &mut self.draft.level2, "ws2");
            mode = Self::zone_part(ui, c, &mut self.draft, true, tr("Dieser Schalter steuert", "This switch controls"));
        });
        let rec = self.record(c, mode, true);
        if widgets::done_button(ui, tr("Fertig", "Done"), free && rec.is_some()) {
            if let Some(pb) = rec {
                let mut d = c.data.clone();
                d.set_wired_pb(k, pb);
                let n = self.keep(|p| *p == Page::WiredList);
                self.start(c, "btn:save", Flow::Upload(vec![Block::Wired]), d, After::Pop(n));
            }
        }
    }

    // ---- Bluetooth buttons

    fn p_ble_list(&mut self, ui: &mut egui::Ui, c: &mut PageCtx, free: bool) {
        if !c.data.bit(UC_FUNC1, F1_BLE_PB) {
            body(ui, "bbleempty", 80.0, |ui| {
                widgets::card(ui, |ui| {
                    ui.label(RichText::new(tr("Kabellose Taster verwenden", "Use wireless buttons")).size(19.0).strong());
                    ui.add_space(4.0);
                    ui.label(RichText::new(tr("Mit batterielosen Bluetooth-Tastern steuerst du das Licht ohne Leitung zum Melder. Tippe auf „Start“, damit der Melder Bluetooth-Taster annimmt.", "With batteryless Bluetooth buttons you control the light without a wire to the detector. Tap “Start” so the detector accepts Bluetooth buttons.")).size(16.0));
                });
            });
            if widgets::done_button(ui, tr("Start", "Start"), free) {
                let mut d = c.data.clone();
                d.set_bit(UC_FUNC1, F1_BLE_PB, true);
                self.start(c, "btn:ble-on", Flow::Upload(vec![Block::UserConfig]), d, After::Activated);
            }
            return;
        }
        let kind = c.model.kind;
        let bc = broadcast(c);
        let mut open = None;
        let any = c.data.ble_count() > 0;
        body(ui, "bblelist", 140.0, |ui| {
            let mut n = 0;
            for dev in 0..4 {
                let mac = c.data.ble_mac(dev);
                if mac == [0, 0, 0] {
                    continue;
                }
                n += 1;
                widgets::section(ui, &trf!("Bluetooth-Taster {n}", "Bluetooth button {n}"));
                widgets::info(ui, &trf!("Adresse …{}", "Address …{}", mac_text(mac)));
                ui.add_space(4.0);
                for input in 0..4 {
                    let pb = c.data.ble_pb(dev, input);
                    if pb == Pb::default() {
                        continue;
                    }
                    let sub = if kind == Kind::Master230 { v230_ble_summary(pb) } else if kind == Kind::DaliStandard { format!("{} · {}", func_short(decode(pb.f1, pb.p1), 0, 0), tr("Alle Zonen", "All zones")) } else { pb_summary(pb, bc) };
                    let hl = self.highlighted(&mac, Some(input as u8), c.now);
                    if list_row(ui, &trf!("Bluetooth-Eingang {}", "Bluetooth input {}", input + 1), &sub, hl) {
                        open = Some((dev, input, mac, pb));
                    }
                }
            }
            if n == 0 {
                widgets::card(ui, |ui| {
                    ui.label(RichText::new(tr("Noch keine Bluetooth-Taster eingerichtet.", "No Bluetooth buttons set up yet.")).size(17.0));
                    widgets::info(ui, tr("Tippe auf „Taster hinzufügen“ und drücke dann den Taster.", "Tap “Add button” and then press the button."));
                });
            }
        });
        if let Some((dev, input, mac, pb)) = open {
            self.draft = Draft::from_pb(pb);
            self.stack.push(Page::BleFunc { dev, input, mac, new: false });
        }
        ui.vertical_centered(|ui| {
            if any && grey(ui, tr("Taster identifizieren", "Identify button"), free) {
                self.learn(c, false, true);
            }
        });
        ui.add_space(8.0);
        if widgets::done_button(ui, tr("Taster hinzufügen", "Add button"), free) {
            self.stack.push(Page::BleAdd);
            self.learn(c, false, false);
        }
    }

    fn p_add(&mut self, ui: &mut egui::Ui, c: &mut PageCtx, free: bool, dali: bool) {
        let waiting = self.pending.as_ref().is_some_and(|p| matches!(p.1, After::Learned { identify: false, .. }));
        body(ui, "badd", 80.0, |ui| {
            widgets::card(ui, |ui| {
                if waiting {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new(tr("Drücke jetzt den Taster…", "Press the button now…")).size(20.0).strong());
                    });
                    ui.add_space(4.0);
                    widgets::info(ui, &trf!("Der Melder wartet bis zu {LEARN_SECS} Sekunden auf einen Tastendruck.", "The detector waits up to {LEARN_SECS} seconds for a button press."));
                } else {
                    ui.label(RichText::new(tr("Bereit zum Einlernen", "Ready to learn")).size(19.0).strong());
                    widgets::info(ui, tr("Tippe auf „Start“ und drücke dann kurz die gewünschte Taste.", "Tap “Start” and then briefly press the desired key."));
                }
                ui.add_space(4.0);
                widgets::info(ui, if dali { tr("Der Taster muss am DALI-Bus angeschlossen und gefunden worden sein.", "The button must be connected to the DALI bus and have been found.") } else { tr("Halte den Taster in die Nähe des Melders.", "Hold the button close to the detector.") });
            });
        });
        if widgets::done_button(ui, tr("Start", "Start"), free) {
            self.learn(c, dali, false);
        }
    }

    fn p_ble_func(&mut self, ui: &mut egui::Ui, c: &mut PageCtx, free: bool, dev: usize, input: usize, mac: [u8; 3], new: bool) {
        let kind = c.model.kind;
        let bc = broadcast(c);
        let list = match kind {
            Kind::Master230 => v230_ble_funcs(),
            Kind::DaliStandard => p47_ble_funcs(),
            _ => ble_funcs(&avail(c.data), bc),
        };
        if !list.iter().any(|(f, en)| *f == self.draft.f1 && *en) {
            self.draft.f1 = list.iter().find(|(f, en)| *en && (*f == Func::OnOffDim || *f == Func::OnOff)).map(|x| x.0).unwrap_or(list[0].0);
        }
        self.draft.switch = false;
        let two = ch2_lighting(c);
        let mut mode = CfgMode::Zones;
        body(ui, "bblefunc", 140.0, |ui| {
            widgets::info(ui, &trf!("Taster …{}", "Button …{}", mac_text(mac)));
            widgets::section(ui, tr("Funktion", "Function"));
            func_list(ui, &mut self.draft.f1, &list, false);
            match kind {
                Kind::Master230 => {
                    widgets::section(ui, tr("Dieser Eingang steuert", "This input controls"));
                    let mut ch1 = self.draft.cfg & PB_ZONE1 != 0;
                    if widgets::check_row(ui, &mut ch1, tr("Kanal 1", "Channel 1"), true) {
                        self.draft.cfg ^= PB_ZONE1;
                    }
                    if two {
                        let mut ch2 = self.draft.cfg & PB_ZONE2 != 0;
                        if widgets::check_row(ui, &mut ch2, tr("Kanal 2", "Channel 2"), true) {
                            self.draft.cfg ^= PB_ZONE2;
                        }
                    }
                }
                Kind::DaliStandard => {
                    widgets::section(ui, tr("Dieser Eingang steuert", "This input controls"));
                    fixed_row(ui, tr("Alle Zonen", "All zones"));
                    mode = CfgMode::Fixed(14);
                }
                _ => {
                    if bc {
                        widgets::info(ui, tr("Die Funktionen sind ausgegraut, weil sie im Broadcast-Modus nicht geändert werden können.", "The functions are greyed out because they cannot be changed in broadcast mode."));
                    }
                    Self::sub_pickers(ui, c.data, self.draft.f1, &mut self.draft.scene1, &mut self.draft.level1, "ble");
                    Self::func_info(ui);
                    mode = Self::zone_part(ui, c, &mut self.draft, true, tr("Dieser Eingang steuert", "This input controls"));
                }
            }
        });
        let rec = if kind == Kind::Master230 {
            let mut d = self.draft;
            d.cfg &= if two { PB_ZONE1 | PB_ZONE2 } else { PB_ZONE1 };
            let pb = build_record(&d, CfgMode::Zones);
            (pb.cfg != 0).then_some(pb)
        } else {
            self.record(c, mode, true)
        };
        ui.vertical_centered(|ui| {
            if !new && grey(ui, tr("Eingang entfernen", "Remove input"), free) {
                self.popup = Some(Popup::RemoveBle { dev, input });
            }
        });
        ui.add_space(8.0);
        if widgets::done_button(ui, tr("Fertig", "Done"), free && rec.is_some()) {
            if let Some(pb) = rec {
                let mut d = c.data.clone();
                d.set_ble_pb(dev, mac, input, pb);
                let n = self.keep(|p| *p == Page::BleList);
                self.start(c, "btn:save", Flow::Upload(vec![Block::Ble]), d, After::Pop(n));
            }
        }
    }

    // ---- DALI-2 push buttons

    fn p_dali2_list(&mut self, ui: &mut egui::Ui, c: &mut PageCtx, free: bool) {
        let modules: Vec<usize> = (0..4).filter(|&m| c.data.dali_pb_sa(m) != 255).collect();
        if modules.is_empty() && !self.dali2_started {
            body(ui, "bd2empty", 80.0, |ui| {
                widgets::card(ui, |ui| {
                    ui.label(RichText::new(tr("DALI-2 Taster einrichten", "Set up DALI-2 push buttons")).size(19.0).strong());
                    ui.add_space(4.0);
                    ui.label(RichText::new(tr("Taster-Module am DALI-Bus können Zonen, Lichtszenen und Tunable White steuern. Tippe auf „Start“; falls noch keine Eingabegeräte bekannt sind, sucht der Melder danach.", "Push-button modules on the DALI bus can control zones, light scenes and Tunable White. Tap “Start”; if no input devices are known yet, the detector searches for them.")).size(16.0));
                });
            });
            if widgets::done_button(ui, tr("Start", "Start"), free) {
                if c.data.count_103.0 > 0 || c.data.inputs.iter().any(|(_, t)| is_pb_input(t)) {
                    self.dali2_started = true;
                } else {
                    let d = c.data.clone();
                    self.start(c, "btn:scan", Flow::Commission { search: 3 }, d, After::Scan);
                }
            }
            return;
        }
        let bc = broadcast(c);
        let mut open = None;
        body(ui, "bd2list", 140.0, |ui| {
            for (n, &m) in modules.iter().enumerate() {
                let sa = c.data.dali_pb_sa(m);
                widgets::section(ui, &trf!("DALI-2 Taster-Modul {}", "DALI-2 push-button module {}", n + 1));
                widgets::info(ui, &trf!("Adresse A{sa}", "Address A{sa}"));
                ui.add_space(4.0);
                for k in 0..4 {
                    let (pb, inst) = c.data.dali_pb(m, k);
                    if inst == 255 {
                        continue;
                    }
                    let hl = self.highlighted(&[sa], Some(inst), c.now);
                    if list_row(ui, &trf!("Eingabe {}", "Input {}", inst + 1), &pb_summary(pb, bc), hl) {
                        open = Some((m, k, sa, inst, pb));
                    }
                }
            }
            if modules.is_empty() {
                widgets::card(ui, |ui| {
                    ui.label(RichText::new(tr("Noch keine DALI-2-Eingänge eingerichtet.", "No DALI-2 inputs set up yet.")).size(17.0));
                    widgets::info(ui, tr("Tippe auf „Taster hinzufügen“ und drücke dann eine Taste am DALI-2-Taster.", "Tap “Add button” and then press a key on the DALI-2 push button."));
                });
            }
            let pbs = c.data.inputs.iter().filter(|(_, t)| is_pb_input(t)).count();
            widgets::info(ui, &trf!("Am Bus gefunden: {} Eingabegeräte, davon {pbs} mit Tastereingängen.", "Found on the bus: {} input devices, {pbs} of them with push-button inputs.", c.data.count_103.0.max(c.data.inputs.len() as u8)));
        });
        if let Some((dev, k, sa, instance, pb)) = open {
            self.draft = Draft::from_pb(pb);
            self.stack.push(Page::Dali2Func { dev, k, sa, instance, new: false });
        }
        ui.horizontal(|ui| {
            let w = ui.available_width();
            ui.add_space(((w - 2.0 * 180.0 - 12.0) / 2.0).max(0.0));
            if grey(ui, tr("Nach Tastern suchen", "Search for buttons"), free) {
                self.popup = Some(Popup::AskScan);
            }
            ui.add_space(4.0);
            if grey(ui, tr("Taster identifizieren", "Identify button"), free && !modules.is_empty()) {
                self.learn(c, true, true);
            }
        });
        ui.add_space(8.0);
        if widgets::done_button(ui, tr("Taster hinzufügen", "Add button"), free) {
            if dali2_inputs(c.data) >= 16 {
                self.popup = Some(Popup::Info(tr("Kein freier Platz", "No free slot").into(), tr("Der Melder unterstützt nur 4 DALI-2-Taster mit höchstens 4 Eingängen pro Gerät.", "The detector supports only 4 DALI-2 push buttons with up to 4 inputs per device.").into()));
            } else {
                self.stack.push(Page::Dali2Add);
                self.learn(c, true, false);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn p_dali2_func(&mut self, ui: &mut egui::Ui, c: &mut PageCtx, free: bool, dev: usize, k: usize, sa: u8, instance: u8, new: bool) {
        let list = push_button_funcs(&avail(c.data));
        if !list.iter().any(|(f, en)| *f == self.draft.f1 && *en) {
            self.draft.f1 = Func::OnOffDim;
        }
        self.draft.switch = false;
        let mut mode = CfgMode::Zones;
        body(ui, "bd2func", 140.0, |ui| {
            widgets::section(ui, tr("Funktion", "Function"));
            func_list(ui, &mut self.draft.f1, &list, false);
            Self::sub_pickers(ui, c.data, self.draft.f1, &mut self.draft.scene1, &mut self.draft.level1, "d2");
            Self::func_info(ui);
            mode = Self::zone_part(ui, c, &mut self.draft, true, tr("Dieser DALI-2-Eingang steuert", "This DALI-2 input controls"));
        });
        let rec = self.record(c, mode, true);
        ui.vertical_centered(|ui| {
            if !new && grey(ui, tr("Eingang entfernen", "Remove input"), free) {
                self.popup = Some(Popup::RemoveDali { dev, k, sa });
            }
        });
        ui.add_space(8.0);
        if widgets::done_button(ui, tr("Fertig", "Done"), free && rec.is_some()) {
            if let Some(pb) = rec {
                let mut d = c.data.clone();
                d.set_dali_pb(dev, sa, k, pb, instance);
                let n = self.keep(|p| *p == Page::Dali2List);
                self.start(c, "btn:save", Flow::Upload(vec![Block::DaliPb]), d, After::Pop(n));
            }
        }
    }

    // ---- DALI-2 rotaries

    fn p_rotary_list(&mut self, ui: &mut egui::Ui, c: &mut PageCtx, free: bool) {
        let bc = broadcast(c);
        let assigned: Vec<(usize, u8, u8)> = (0..4).filter(|&i| c.data.rotaries[i].0 != 255).map(|i| (i, c.data.rotaries[i].0, c.data.rotaries[i].1)).collect();
        let free_ones: Vec<u8> = c.data.inputs.iter().filter(|(sa, t)| is_rotary_input(t) && !assigned.iter().any(|a| a.1 == *sa)).map(|(sa, _)| *sa).collect();
        let mut open = None;
        body(ui, "brotlist", 140.0, |ui| {
            if !assigned.is_empty() {
                widgets::section(ui, tr("Zugewiesen", "Assigned"));
            }
            for &(idx, sa, cfg) in &assigned {
                let zones = if bc { tr("Alle Leuchten (Broadcast)", "All luminaires (broadcast)").to_string() } else { zones_text(cfg) };
                if list_row(ui, &trf!("Drehregler {} (A{sa})", "Rotary {} (A{sa})", idx + 1), &zones, self.highlighted(&[sa], None, c.now)) {
                    open = Some((idx, sa, cfg, false));
                }
            }
            if !free_ones.is_empty() {
                widgets::section(ui, tr("Gefunden, nicht zugewiesen", "Found, not assigned"));
            }
            for &sa in &free_ones {
                if list_row(ui, &trf!("Drehregler A{sa}", "Rotary A{sa}"), tr("Tippe, um ihn zuzuweisen", "Tap to assign it"), self.highlighted(&[sa], None, c.now)) {
                    open = Some((usize::MAX, sa, 0, true));
                }
            }
            if assigned.is_empty() && free_ones.is_empty() {
                widgets::card(ui, |ui| {
                    ui.label(RichText::new(tr("Keine Drehregler gefunden.", "No rotaries found.")).size(17.0));
                    widgets::info(ui, tr("Schließe den DALI-2-Drehregler an den Bus an und tippe auf „Nach Drehreglern suchen“.", "Connect the DALI-2 rotary to the bus and tap “Search for rotaries”."));
                });
            }
            widgets::info(ui, &trf!("{} von 4 Drehreglern zugewiesen.", "{} of 4 rotaries assigned.", assigned.len()));
        });
        if let Some((idx, sa, cfg, new)) = open {
            if new {
                match (0..4).find(|&i| c.data.rotaries[i].0 == 255) {
                    None => self.popup = Some(Popup::Info(tr("Maximale Anzahl erreicht", "Maximum reached").into(), tr("Die maximale Anzahl an Drehreglern beträgt 4.", "The maximum number of rotaries is 4.").into())),
                    Some(i) => {
                        let z = zone_bits(c.data);
                        self.draft = Draft { cfg: if bc { 0 } else if z == 0 { PB_ALL_ZONES } else { z }, ..Draft::default() };
                        self.stack.push(Page::RotaryFunc { idx: i, sa, new: true });
                    }
                }
            } else {
                self.draft = Draft { cfg, ..Draft::default() };
                self.stack.push(Page::RotaryFunc { idx, sa, new: false });
            }
        }
        ui.vertical_centered(|ui| {
            if !assigned.is_empty() && grey(ui, tr("Drehregler identifizieren", "Identify rotary"), free) {
                self.learn(c, true, true);
            }
        });
        ui.add_space(8.0);
        if widgets::done_button(ui, tr("Nach Drehreglern suchen", "Search for rotaries"), free) {
            let d = c.data.clone();
            self.start(c, "btn:scan", Flow::Commission { search: 4 }, d, After::RotaryScan);
        }
    }

    fn p_rotary_func(&mut self, ui: &mut egui::Ui, c: &mut PageCtx, free: bool, idx: usize, sa: u8, new: bool) {
        let bc = broadcast(c);
        body(ui, "brotfunc", 140.0, |ui| {
            widgets::card(ui, |ui| {
                ui.label(RichText::new(tr("Bedienung", "Operation")).size(18.0).strong());
                for (a, b) in [
                    (tr("Drücken", "Press"), tr("EIN/AUS", "ON/OFF")),
                    (tr("Drehen", "Turn"), tr("Dimmen hoch/runter", "Dim up/down")),
                    (tr("1 s drücken", "Press 1 s"), tr("Modus wärmer/kühler", "Mode warmer/cooler")),
                    (tr("12 s drücken", "Press 12 s"), tr("Zurück zur Standard-Tageslichtsteuerung", "Back to standard daylight control")),
                ] {
                    ui.horizontal(|ui| {
                        ui.add_sized([150.0, 22.0], egui::Label::new(RichText::new(a).size(16.0).color(MUTED())));
                        ui.label(RichText::new(b).size(16.0));
                    });
                }
            });
            widgets::section(ui, tr("Diese Taste steuert", "This key controls"));
            if bc {
                fixed_row(ui, tr("Alle Leuchten (Broadcast)", "All luminaires (broadcast)"));
            } else {
                let all = zone_bits(c.data);
                let mut on = all != 0 && self.draft.cfg & all == all;
                if widgets::check_row(ui, &mut on, tr("Alle Zonen", "All zones"), all != 0) {
                    self.draft.cfg = if on { self.draft.cfg | all } else { self.draft.cfg & !all };
                }
                zone_checks(ui, &mut self.draft.cfg, c.data, false, false);
            }
        });
        let cfg = if bc { 0 } else { self.draft.cfg & offered_bits(c.data, false) };
        ui.vertical_centered(|ui| {
            if !new && grey(ui, tr("Zuweisung aufheben", "Remove assignment"), free) {
                self.popup = Some(Popup::RemoveRotary { idx, sa, cfg: c.data.rotaries[idx.min(3)].1 });
            }
        });
        ui.add_space(8.0);
        if widgets::done_button(ui, tr("Fertig", "Done"), free && (bc || cfg != 0)) {
            let d = c.data.clone();
            let n = self.keep(|p| *p == Page::RotaryList);
            self.start(c, "btn:rotary", Flow::Rotary { idx: idx as u8, sa, cfg }, d, After::Pop(n));
        }
    }

    // ---- popups

    fn popup_ui(&mut self, ui: &mut egui::Ui, c: &mut PageCtx, free: bool) {
        let Some(p) = self.popup.clone() else { return };
        let (t, text, primary): (String, String, Option<&str>) = match &p {
            Popup::Info(t, m) => (t.clone(), m.clone(), None),
            Popup::RemoveBle { .. } => (tr("Eingang entfernen", "Remove input").into(), tr("Möchtest du diesen Bluetooth-Eingang entfernen?", "Do you want to remove this Bluetooth input?").into(), Some(tr("Entfernen", "Remove"))),
            Popup::RemoveDali { .. } => (tr("Eingang entfernen", "Remove input").into(), tr("Möchtest du diesen DALI-2-Eingang entfernen?", "Do you want to remove this DALI-2 input?").into(), Some(tr("Entfernen", "Remove"))),
            Popup::RemoveRotary { .. } => (tr("Zuweisung aufheben", "Remove assignment").into(), tr("Möchtest du die Zuweisung dieses Drehreglers aufheben?", "Do you want to remove the assignment of this rotary?").into(), Some(tr("Aufheben", "Remove"))),
            Popup::AskScan => (tr("Neuen DALI-2-Taster hinzugefügt?", "Added a new DALI-2 push button?").into(), tr("Hast du einen neuen DALI-2-Taster an den Bus angeschlossen? Dann sucht der Melder jetzt nach neuen Eingabegeräten. Das dauert etwas.", "Did you connect a new DALI-2 push button to the bus? The detector will now search for new input devices. This takes a moment.").into(), Some(tr("Suchen", "Search"))),
            Popup::NoneFound { again } => (
                tr("Keine DALI-2 Taster gefunden", "No DALI-2 push buttons found").into(),
                if *again {
                    tr("Es wurden wieder keine Taster gefunden. Prüfe die Verdrahtung. Du kannst auch alle DALI-2-Eingänge im Melder löschen und neu suchen – dabei gehen deren Einstellungen verloren.", "No buttons were found again. Check the wiring. You can also delete all DALI-2 inputs in the detector and search again – their settings will be lost.").into()
                } else {
                    tr("Prüfe, ob der Taster richtig am DALI-Bus angeschlossen ist, und suche erneut.", "Check that the button is correctly connected to the DALI bus, then search again.").into()
                },
                Some(tr("Erneut suchen", "Search again")),
            ),
        };
        let mut choice: Option<u8> = None;
        let resp = egui::Modal::new(egui::Id::new("btn_popup")).frame(card_frame()).show(ui.ctx(), |ui| {
            ui.set_width(460.0);
            ui.label(title(t.as_str(), 22.0));
            ui.add_space(6.0);
            ui.label(RichText::new(text.as_str()).size(16.0));
            ui.add_space(14.0);
            ui.horizontal(|ui| match primary {
                None => {
                    if ui.add(pill("OK")).clicked() {
                        choice = Some(0);
                    }
                }
                Some(label) => {
                    if grey(ui, tr("Abbrechen", "Cancel"), true) {
                        choice = Some(0);
                    }
                    if matches!(p, Popup::NoneFound { again: true }) && grey(ui, tr("Alles löschen", "Delete all"), free) {
                        choice = Some(2);
                    }
                    if ui.add_enabled(free, pill(label)).clicked() {
                        choice = Some(1);
                    }
                }
            });
        });
        if choice.is_none() && resp.should_close() {
            choice = Some(0);
        }
        let Some(ch) = choice else { return };
        self.popup = None;
        if ch == 0 {
            return;
        }
        let mut d = c.data.clone();
        match p {
            Popup::Info(..) => {}
            Popup::RemoveBle { dev, input } => {
                d.clear_ble_pb(dev, input);
                let n = self.keep(|p| *p == Page::BleList);
                self.start(c, "btn:save", Flow::Upload(vec![Block::Ble]), d, After::Pop(n));
            }
            Popup::RemoveDali { dev, k, sa } => {
                d.set_dali_pb(dev, sa, k, Pb::default(), 255);
                if (0..4).all(|x| d.dali_pb(dev, x).1 == 255) {
                    d.remove_dali_pb(dev);
                }
                let n = self.keep(|p| *p == Page::Dali2List);
                self.start(c, "btn:save", Flow::Upload(vec![Block::DaliPb]), d, After::Pop(n));
            }
            Popup::RemoveRotary { idx, cfg, .. } => {
                let n = self.keep(|p| *p == Page::RotaryList);
                self.start(c, "btn:rotary", Flow::Rotary { idx: idx as u8, sa: 255, cfg }, d, After::Pop(n));
            }
            Popup::AskScan => self.start(c, "btn:scan", Flow::Commission { search: 4 }, d, After::Scan),
            Popup::NoneFound { .. } => {
                let flow = if ch == 2 { Flow::ResetDaliInputs } else { Flow::Commission { search: 3 } };
                self.start(c, "btn:scan", flow, d, After::Scan);
            }
        }
    }

    /// Put a page on the stack with its starting values.
    fn enter(&mut self, page: Page, c: &PageCtx) {
        match page {
            Page::Wired230(i) => {
                self.rec = c.data.wired_pb(i);
                if self.rec.f1 != FN_ONLY_ON && self.rec.f1 != FN_ON_OFF {
                    self.rec.f1 = FN_ON_OFF;
                }
            }
            Page::StdT1 => {
                self.rec = c.data.wired_pb(0);
                if self.rec.f1 != FN_ONLY_ON && self.rec.f1 != FN_ON_OFF {
                    self.rec.f1 = FN_ON_OFF;
                }
            }
            Page::Timing => self.hold = c.data.u16(UC_T_LP),
            _ => {}
        }
        self.stack.push(page);
    }
}

impl Pages for ButtonPages {
    fn cards(&self, tab: Tab, c: &PageCtx) -> Vec<Card> {
        if tab != Tab::Buttons {
            return Vec::new();
        }
        let d = c.data;
        let card = |icon: Icon, t: &str, lines: Vec<String>, key: &str| Card { icon, title: t.to_string(), lines, key: key.to_string() };
        let ble_line = || {
            if !d.bit(UC_FUNC1, F1_BLE_PB) {
                tr("Nicht eingeschaltet", "Not switched on").to_string()
            } else {
                match d.ble_count() {
                    0 => tr("Keine Taster", "No buttons").to_string(),
                    n => trf!("{n} Taster", "{n} buttons"),
                }
            }
        };
        let timing = || card(Icon::Clock, tr("Tastverzögerung", "Press delay"), vec![hold_text(d.u16(UC_T_LP))], "btn:timing");
        let mut v = Vec::new();
        match c.model.kind {
            Kind::Master230 => {
                let two = ch2_lighting(c);
                let t1 = d.wired_pb(0);
                let b1 = if t1.f1 == FN_ONLY_ON { tr("Nur EIN schalten", "Switch ON only") } else { tr("EIN/AUS schalten", "Switch ON/OFF") };
                v.push(card(Icon::Button, tr("Taster T1", "Push button T1"), vec![format!("{b1} · {}", if two { channels_text(t1.cfg | PB_ZONE1) } else { tr("Kanal 1", "Channel 1").into() })], "btn:t1"));
                if two {
                    let t2 = d.wired_pb(1);
                    let b2 = if t2.f1 == FN_ONLY_ON { tr("Nur EIN schalten", "Switch ON only") } else { tr("EIN/AUS schalten", "Switch ON/OFF") };
                    v.push(card(Icon::Button, tr("Taster T2", "Push button T2"), vec![format!("{b2} · {}", tr("Kanal 2", "Channel 2"))], "btn:t2"));
                }
                if ble_shown(c) {
                    v.push(card(Icon::Link, tr("Bluetooth-Taster", "Bluetooth buttons"), vec![ble_line()], "btn:ble"));
                }
            }
            Kind::DaliStandard => {
                let t1 = d.wired_pb(0);
                let b1 = if t1.f1 == FN_ONLY_ON { tr("Nur EIN + Dimmen", "ON only + dim") } else { tr("EIN/AUS + Dimmen", "ON/OFF + dim") };
                v.push(card(Icon::Button, tr("Taster T1", "Push button T1"), vec![format!("{b1} · {}", tr("Alle Zonen", "All zones"))], "btn:t1"));
                if ble_shown(c) {
                    v.push(card(Icon::Link, tr("Bluetooth-Taster", "Bluetooth buttons"), vec![ble_line()], "btn:ble"));
                }
                v.push(timing());
            }
            Kind::DaliComfort => {
                let bc = broadcast(c);
                let mut lines: Vec<String> = (0..4).filter(|&k| d.wired_pb(k).f1 != FN_NONE || d.wired_pb(k).cfg & PB_SWITCH != 0).map(|k| format!("T{}: {}", k + 1, pb_summary(d.wired_pb(k), bc))).collect();
                if lines.is_empty() {
                    lines.push(tr("Keine Eingänge belegt", "No inputs assigned").into());
                }
                v.push(card(Icon::Button, tr("230V Tastereingänge", "230V button inputs"), lines, "btn:wired"));
                v.push(card(Icon::Link, tr("Bluetooth-Eingänge", "Bluetooth inputs"), vec![ble_line()], "btn:ble"));
                let mods = (0..4).filter(|&m| d.dali_pb_sa(m) != 255).count();
                let line = if mods == 0 { tr("Keine Taster", "No buttons").to_string() } else { trf!("{mods} Taster · {} Eingänge", "{mods} buttons · {} inputs", dali2_inputs(d)) };
                v.push(card(Icon::Button, tr("DALI-2 Taster", "DALI-2 push buttons"), vec![line], "btn:dali2"));
                if d.fw_at_least(234) {
                    v.push(card(Icon::Sliders, tr("DALI-2-Drehregler", "DALI-2 rotaries"), vec![trf!("{} Drehregler", "{} rotaries", rotary_count(d))], "btn:rotary"));
                }
                v.push(timing());
            }
            _ => {}
        }
        v
    }

    fn open(&mut self, key: &str, c: &mut PageCtx) {
        let kind = c.model.kind;
        let page = match (key, kind) {
            ("btn:t1", Kind::Master230) => Page::Wired230(0),
            ("btn:t2", Kind::Master230) => Page::Wired230(1),
            ("btn:t1", Kind::DaliStandard) => Page::StdT1,
            ("btn:timing", Kind::DaliStandard | Kind::DaliComfort) => Page::Timing,
            ("btn:wired", Kind::DaliComfort) => Page::WiredList,
            ("btn:ble", Kind::Master230 | Kind::DaliStandard | Kind::DaliComfort) => Page::BleList,
            ("btn:dali2", Kind::DaliComfort) => Page::Dali2List,
            ("btn:rotary", Kind::DaliComfort) => Page::RotaryList,
            _ => return,
        };
        self.reset();
        self.enter(page, c);
    }

    fn is_open(&self) -> bool {
        !self.stack.is_empty()
    }

    fn ui(&mut self, ui: &mut egui::Ui, c: &mut PageCtx) {
        self.poll(c);
        let Some(page) = self.stack.last().copied() else { return };
        let (t, intro) = self.heading(page, c);
        match widgets::page_header(ui, &c.model.list_label(), &t, &intro) {
            HeaderAction::Back => {
                self.stack.pop();
                self.popup = None;
                return;
            }
            HeaderAction::Close => {
                self.stack.clear();
                self.popup = None;
                *c.close = true;
                return;
            }
            HeaderAction::None => {}
        }
        widgets::toast(ui, c.toast);
        widgets::busy_bar(ui, c.busy);
        let free = !c.is_busy() && self.pending.is_none();
        if let Some((_, _, until)) = &self.highlight {
            if c.now < *until {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
            }
        }
        match page {
            Page::Wired230(i) => self.p_wired230(ui, c, free, i),
            Page::StdT1 => self.p_std_t1(ui, c, free),
            Page::Timing => self.p_timing(ui, c, free),
            Page::WiredList => self.p_wired_list(ui, c),
            Page::WiredBehaviour(k) => self.p_wired_behaviour(ui, c, k),
            Page::WiredPush(k) => self.p_wired_push(ui, c, free, k),
            Page::WiredSwitch1(k) => self.p_wired_switch1(ui, c, k),
            Page::WiredSwitch2(k) => self.p_wired_switch2(ui, c, free, k),
            Page::BleList => self.p_ble_list(ui, c, free),
            Page::BleAdd => self.p_add(ui, c, free, false),
            Page::BleFunc { dev, input, mac, new } => self.p_ble_func(ui, c, free, dev, input, mac, new),
            Page::Dali2List => self.p_dali2_list(ui, c, free),
            Page::Dali2Add => self.p_add(ui, c, free, true),
            Page::Dali2Func { dev, k, sa, instance, new } => self.p_dali2_func(ui, c, free, dev, k, sa, instance, new),
            Page::RotaryList => self.p_rotary_list(ui, c, free),
            Page::RotaryFunc { idx, sa, new } => self.p_rotary_func(ui, c, free, idx, sa, new),
        }
        self.popup_ui(ui, c, free);
    }

    fn reset(&mut self) {
        *self = ButtonPages::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Func; 20] = [
        Func::NoAction,
        Func::OnDim,
        Func::OnOffDim,
        Func::OnlyOff,
        Func::Warmer,
        Func::Cooler,
        Func::WarmerCooler,
        Func::TwPreset(1),
        Func::TwPreset(2),
        Func::TwPreset(3),
        Func::TwPreset(4),
        Func::Scene,
        Func::Daylight,
        Func::NightOn,
        Func::NightOff,
        Func::DoorOpen,
        Func::DoorClosed,
        Func::Level,
        Func::OnlyOn,
        Func::OnOff,
    ];

    #[test]
    fn mapping_table() {
        assert_eq!(encode(Func::NoAction, 0, 0), (0, 0));
        assert_eq!(encode(Func::OnDim, 0, 0).0, 1);
        assert_eq!(encode(Func::OnOffDim, 0, 0).0, 2);
        assert_eq!(encode(Func::OnlyOff, 0, 0), (3, 255));
        assert_eq!(encode(Func::Warmer, 0, 0).0, 6);
        assert_eq!(encode(Func::Cooler, 0, 0).0, 7);
        assert_eq!(encode(Func::WarmerCooler, 0, 0).0, 5);
        assert_eq!(encode(Func::TwPreset(1), 0, 0).0, 11);
        assert_eq!(encode(Func::TwPreset(4), 0, 0).0, 14);
        assert_eq!(encode(Func::Scene, 6, 0), (8, 6));
        assert_eq!(encode(Func::Daylight, 0, 0).0, 19);
        assert_eq!(encode(Func::NightOn, 0, 0).0, 24);
        assert_eq!(encode(Func::NightOff, 0, 0).0, 25);
        assert_eq!(encode(Func::DoorOpen, 0, 0).0, 9);
        assert_eq!(encode(Func::DoorClosed, 0, 0).0, 10);
        assert_eq!(encode(Func::Level, 0, 70), (27, 70));
        assert_eq!(encode(Func::OnlyOn, 0, 0), (1, 255));
        assert_eq!(encode(Func::OnOff, 0, 0).0, 2);
    }

    #[test]
    fn round_trip() {
        for f in ALL {
            let (b, p) = encode(f, 3, 40);
            let back = decode(b, p);
            // the 230 V on/off reads back as the shared on/off value
            let want = if f == Func::OnOff { Func::OnOffDim } else { f };
            assert_eq!(back, want, "{f:?}");
        }
        assert_eq!(decode(1, 255), Func::OnlyOn);
        assert_eq!(decode(1, 0), Func::OnDim);
        assert_eq!(decode(4, 0), Func::OnOffDim);
        assert_eq!(decode(200, 0), Func::OnOffDim);
    }

    #[test]
    fn records() {
        let mut d = Draft { f1: Func::Scene, scene1: 2, cfg: PB_ZONE1, ..Draft::default() };
        assert_eq!(build_record(&d, CfgMode::Zones), Pb { cfg: PB_ALL_ZONES, f1: 8, f2: 0, p1: 2, p2: 0 });
        d.f1 = Func::OnOffDim;
        assert_eq!(build_record(&d, CfgMode::Zones).cfg, PB_ZONE1);
        assert_eq!(build_record(&d, CfgMode::Broadcast).cfg, 30);
        assert_eq!(build_record(&d, CfgMode::Fixed(14)).cfg, 14);
        d.f1 = Func::Daylight;
        assert_eq!(build_record(&d, CfgMode::Zones).cfg, PB_ZONE1 | PB_MUZ);
        assert_eq!(build_record(&d, CfgMode::Broadcast).cfg, 30);
        let s = Draft { switch: true, f1: Func::NightOn, f2: Func::NightOff, cfg: PB_ZONE2, ..Draft::default() };
        let pb = build_record(&s, CfgMode::Zones);
        assert_eq!(pb, Pb { cfg: PB_SWITCH | PB_ALL_ZONES, f1: 24, f2: 25, p1: 0, p2: 0 });
        assert_eq!(Draft::from_pb(pb).f2, Func::NightOff);
        assert!(Draft::from_pb(pb).switch);
        let lvl = Draft { f1: Func::Level, level1: 60, ..Draft::default() };
        let pb = build_record(&lvl, CfgMode::Zones);
        assert_eq!((pb.f1, pb.p1), (27, 60));
        assert_eq!(Draft::from_pb(pb).level1, 60);
    }

    #[test]
    fn lists() {
        let a = Avail { tw: true, scenes: false, warm_cool: true, llm: false, presets: [true, false, false, false] };
        let l = push_button_funcs(&a);
        assert!(l.contains(&(Func::Scene, false)));
        assert!(l.contains(&(Func::WarmerCooler, true)));
        assert!(l.contains(&(Func::TwPreset(2), false)));
        let llm = Avail { llm: true, ..a };
        assert!(!push_button_funcs(&llm).iter().any(|x| x.0 == Func::Scene || x.0 == Func::Daylight));
        assert_eq!(switch_funcs(&llm).len(), 4);
        assert_eq!(switch_funcs(&a).len(), 10);
        let b = ble_funcs(&a, true);
        assert!(b.iter().all(|(f, en)| *en == (*f == Func::OnOffDim)));
        assert_eq!(paired(Func::DoorOpen), Some(Func::DoorClosed));
        assert_eq!(zones_text(PB_ZONE1 | PB_ZONE3), "Zone 1, Zone 3");
        assert_eq!(zones_text(30 | PB_MUZ), "Alle Zonen, Multizone");
        assert_eq!(p47_ble_funcs().len(), 4);
        assert_eq!(v230_ble_funcs()[0].0, Func::OnOff);
    }
}
