// Functions tab: DALI Comfort (adjacent areas, folding doors, tunable white /
// HCL, night mode, light scenes) and the 230 V master's master-secondary
// communication. Rules: settings spec Part C section 5, 1.5-1.8, A5.4.

use crate::detector::{Kind, LIGHT_LEVELS, Tab};
use crate::flows::{Block, Flow};
use crate::graphics::{self, Icon};
use crate::pages::{Card, PageCtx, Pages};
use crate::sensor::*;
use crate::theme::*;
use crate::widgets::{self, HeaderAction};
use eframe::egui::{self, Align2, FontId, RichText, Sense, Stroke, pos2, vec2};

/// Switch-off delays of the night mode (s); 65535 = infinite / never.
const NIGHT_DELAYS: [u16; 19] = [15, 30, 120, 300, 600, 900, 1200, 1500, 1800, 2100, 2400, 2700, 3000, 3300, 3600, 4500, 5400, 7200, 65535];
/// Fixed lux values of a tunable white preset.
const FIXED_LUX: [u16; 12] = [20, 50, 100, 150, 200, 300, 400, 500, 750, 1000, 1500, 2000];
const K_MAX: u16 = 6500;
const LUX_MAX: u16 = 2000;
const EMPTY: u16 = 65535;

// ------------------------------------------------------------ pure helpers ----

/// Scene slider percent -> DALI level. The original maps the slider through a
/// level table that was not available; round(% x 2.54) is an estimate.
pub fn pct_to_level(p: u8) -> u8 {
    ((p.min(100) as f32) * 2.54).round().min(254.0) as u8
}

pub fn level_to_pct(l: u8) -> u8 {
    ((l.min(254) as f32) / 2.54).round() as u8
}

/// Slots 0..15 that some device uses (level != 255).
pub fn scenes_in_use(devs: &[BusDevice]) -> Vec<usize> {
    (0..16).filter(|&s| devs.iter().any(|d| d.scenes[s] != 255)).collect()
}

pub fn first_free_scene(devs: &[BusDevice]) -> Option<u8> {
    (0..16u8).find(|&s| devs.iter().all(|d| d.scenes[s as usize] == 255))
}

/// Groups of a scene: distinct levels (highest first) with their devices.
pub fn scene_groups(devs: &[BusDevice], scene: usize) -> Vec<(u8, Vec<u8>)> {
    let mut g: Vec<(u8, Vec<u8>)> = Vec::new();
    for d in devs {
        let l = d.scenes.get(scene).copied().unwrap_or(255);
        if l == 255 {
            continue;
        }
        match g.iter_mut().find(|x| x.0 == l) {
            Some(x) => x.1.push(d.sa),
            None => g.push((l, vec![d.sa])),
        }
    }
    g.sort_by(|a, b| b.0.cmp(&a.0));
    g
}

/// Kelvin -/+ of the curve editor: 100 K steps within min..6500.
pub fn kelvin_step(k: u16, up: bool, min: u16) -> u16 {
    let k = k.clamp(min, K_MAX);
    if up { (k / 100 * 100 + 100).min(K_MAX) } else { k.div_ceil(100).saturating_sub(1).saturating_mul(100).max(min) }
}

/// Lux -/+ of the curve editor: 20 <-> 50 <-> 100, then 100 per step up to 2000.
pub fn lux_step(l: u16, up: bool) -> u16 {
    let l = l.min(LUX_MAX);
    if up {
        match l {
            0..=19 => 20,
            20..=49 => 50,
            50..=99 => 100,
            _ => (l / 100 * 100 + 100).min(LUX_MAX),
        }
    } else {
        match l {
            0..=50 => 20,
            51..=100 => 50,
            _ => (if l % 100 == 0 { l - 100 } else { l / 100 * 100 }).max(100),
        }
    }
}

/// Folding doors read back from the network ID list (GetFoldingDoorsCount).
pub fn folding_doors_count(ids: &[u8; 16]) -> usize {
    let first: Vec<u8> = ids[..8].iter().take_while(|&&x| x != 254).copied().collect();
    let second: Vec<u8> = ids[8..].iter().take_while(|&&x| x != 254).copied().collect();
    if first.iter().chain(second.iter()).any(|&x| x == 0) || first.len() != second.len() + 1 {
        return 0;
    }
    second.len()
}

/// A network ID 1..253 that is not in `used`.
pub fn random_free_id(used: &[u8], seed: u64) -> u8 {
    let free: Vec<u8> = (1..254u8).filter(|i| !used.contains(i)).collect();
    if free.is_empty() { 1 } else { free[(seed % free.len() as u64) as usize] }
}

pub fn preset_empty(k: u16) -> bool {
    k == 0 || k == EMPTY
}

pub fn night_assigned(d: &SensorData) -> bool {
    (0..4).any(|i| {
        let pb = d.wired_pb(i);
        [pb.f1, pb.f2].iter().any(|&f| f == FN_NIGHT_ON || f == FN_NIGHT_OFF)
    })
}

pub fn tw_preset_assigned(d: &SensorData) -> bool {
    (0..4).any(|i| {
        let pb = d.wired_pb(i);
        [pb.f1, pb.f2].iter().any(|&f| (FN_TW1..FN_TW1 + 4).contains(&f))
    })
}

fn is_door_fn(f: u8) -> bool {
    f == FN_FDOOR_OPEN || f == FN_FDOOR_CLOSED
}

/// Wired input that holds the folding-door functions.
pub fn door_input(d: &SensorData) -> Option<usize> {
    (0..4).find(|&i| {
        let pb = d.wired_pb(i);
        is_door_fn(pb.f1) || is_door_fn(pb.f2)
    })
}

/// Assign the 230 V input: CFG 31, open / closed, other 9/10 inputs cleared.
pub fn door_assign(d: &mut SensorData, input: usize) {
    for i in 0..4 {
        let pb = d.wired_pb(i);
        if i == input {
            d.set_wired_pb(i, Pb { cfg: 31, f1: FN_FDOOR_OPEN, f2: FN_FDOOR_CLOSED, p1: 0, p2: 0 });
        } else if is_door_fn(pb.f1) || is_door_fn(pb.f2) {
            d.set_wired_pb(i, Pb::default());
        }
    }
}

/// Remove this detector's folding-door configuration.
pub fn door_remove(d: &mut SensorData) {
    d.wl_function = 0;
    d.set_bit(UC_FUNC1, F1_WIRELESS_LINK, false);
    d.set_u8(UC_NETWORK_ID, 0);
    for i in 0..4 {
        let pb = d.wired_pb(i);
        if is_door_fn(pb.f1) || is_door_fn(pb.f2) {
            d.set_wired_pb(i, Pb::default());
        }
    }
}

/// Adjacent areas on the active master: members, light level, link bit and
/// an own network ID.
pub fn adjacent_apply(d: &mut SensorData, ids: &[u8], level: u8, seed: u64) {
    let mut list = [254u8; 16];
    for (k, id) in ids.iter().take(16).enumerate() {
        list[k] = *id;
    }
    let any = !ids.is_empty();
    d.wl_ids = list;
    d.wl_function = if any { 2 } else { 0 };
    d.wl_param = level.min(100);
    d.set_bit(UC_FUNC1, F1_WIRELESS_LINK, any);
    let own = d.u8(UC_NETWORK_ID);
    if any && (own == 0 || own >= 254 || ids.contains(&own)) {
        d.set_u8(UC_NETWORK_ID, random_free_id(ids, seed));
    }
}

/// Members of an adjacent-areas configuration.
fn adjacent_members(d: &SensorData) -> Vec<u8> {
    if d.wl_function != 2 {
        return Vec::new();
    }
    d.wl_ids.iter().copied().filter(|&x| x != 254 && x != 0).collect()
}

/// SendButtonConfig 554: button T1, short press, AUTO on all zones (back to
/// daylight control after a scene).
fn auto_payload(d: &SensorData) -> Vec<u8> {
    let pb = d.wired_pb(0);
    vec![0, 0, 0, 1, pb.cfg | 2 | 4 | 8 | 16 | 32, FN_AUTO, 0, 0, 0]
}

fn seed() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7)
}

fn kelvin_min(d: &SensorData) -> u16 {
    if d.fw_at_least(218) { 1800 } else { 2700 }
}

fn fmt_preset_lux(l: u16) -> String {
    if l == EMPTY { "Zoneneinstellungen beachten".into() } else { format!("{l} lx") }
}

// ------------------------------------------------------------------- state ----

#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Hidden,
    Night,
    Scenes,
    SceneEdit,
    SceneGroup(usize),
    Tw,
    Preset,
    HclView(u8),
    HclEdit,
    Adjacent,
    Doors,
    Comm,
    CommId,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Ask {
    CreateScene,
    DelScene(u8),
    DelPreset(usize),
    ApplyCurve(u8),
    SendCurve,
    DoorsRemove,
    CommOff,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Group {
    pct: u8,
    /// (percent shown, level read) of an existing group: unchanged groups keep their exact level.
    orig: Option<(u8, u8)>,
    devs: Vec<u8>,
}

impl Group {
    fn level(&self) -> u8 {
        match self.orig {
            Some((p, l)) if p == self.pct => l,
            _ => pct_to_level(self.pct),
        }
    }
}

#[derive(Clone, Debug, Default)]
struct SceneDraft {
    scene: u8,
    groups: Vec<Group>,
    /// Devices in the scene as stored on the bus.
    before: Vec<u8>,
    dirty: bool,
}

/// (short address, level) to store: group members, removed devices get 255.
fn scene_levels(groups: &[Group], before: &[u8]) -> Vec<(u8, u8)> {
    let mut v: Vec<(u8, u8)> = Vec::new();
    for g in groups {
        for sa in &g.devs {
            if !v.iter().any(|x| x.0 == *sa) {
                v.push((*sa, g.level()));
            }
        }
    }
    for sa in before {
        if !v.iter().any(|x| x.0 == *sa) {
            v.push((*sa, 255));
        }
    }
    v.sort_by_key(|x| x.0);
    v
}

#[derive(Default)]
pub struct FunctionPages {
    stack: Vec<Page>,
    ask: Option<Ask>,
    /// Job started by this module and not yet reported: (op, start time).
    wait: Option<(String, f64)>,
    night_lvl: [u8; 2],
    night_delay: [u16; 2],
    scene: SceneDraft,
    preview_after: bool,
    scan_tried: bool,
    flash_pending: Option<u8>,
    flash: Option<(u8, f64)>,
    /// Preset slot, Kelvin, lux.
    preset: (usize, u16, u16),
    curve: [(u16, u16); 24],
    curve_was_empty: bool,
    hour: usize,
    adj_ids: Vec<u8>,
    adj_level: u8,
    adj_add: u8,
    door_pick: usize,
    comm_id: u8,
}

impl FunctionPages {
    fn can_start(&self, c: &PageCtx) -> bool {
        c.busy.is_none() && self.wait.is_none()
    }

    fn start(&mut self, c: &mut PageCtx, op: &str, flow: Flow, data: SensorData) {
        c.job(op, flow, data);
        self.wait = Some((op.to_string(), c.now));
    }

    fn top(&self) -> Option<Page> {
        self.stack.last().copied()
    }

    fn push(&mut self, p: Page, c: &mut PageCtx) {
        self.ask = None;
        self.stack.push(p);
        self.init_page(p, c);
    }

    fn pop(&mut self) {
        self.ask = None;
        self.stack.pop();
    }

    fn pop_to(&mut self, p: Page) {
        self.ask = None;
        while self.stack.len() > 1 && self.top() != Some(p) {
            self.stack.pop();
        }
    }

    fn init_page(&mut self, p: Page, c: &mut PageCtx) {
        let d = c.data;
        match p {
            Page::Night => {
                self.night_lvl = [d.z8(1, Z_PRESENCE_LVL), d.z8(1, Z_NON_PRESENCE_LVL)];
                self.night_delay = [d.z16(1, Z_T_PRESENCE), d.z16(1, Z_T_NON_PRESENCE)];
            }
            Page::Scenes => {
                if d.devices.is_empty() && !self.scan_tried && self.can_start(c) {
                    self.scan_tried = true;
                    let data = c.data.clone();
                    self.start(c, "fn-scan", Flow::BusScan, data);
                }
            }
            Page::HclEdit => {
                self.curve_was_empty = d.hcl[0].0 == EMPTY;
                self.curve = if self.curve_was_empty { hcl_curve(1) } else { d.hcl };
                self.hour = self.hour.min(23);
            }
            Page::Adjacent => {
                self.adj_ids = adjacent_members(d);
                self.adj_level = if d.wl_function == 2 { d.wl_param.min(100) } else { 50 };
                self.adj_add = (1..254u8).find(|i| !self.adj_ids.contains(i) && *i != d.u8(UC_NETWORK_ID)).unwrap_or(1);
            }
            Page::Doors => {
                self.door_pick = door_input(d).unwrap_or(0);
            }
            Page::CommId => {
                let id = d.u8(UC_NETWORK_ID);
                self.comm_id = if (1..=99).contains(&id) { id } else { 1 };
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------ jobs ----

    fn handle_done(&mut self, c: &mut PageCtx) {
        if let Some((_, t)) = &self.wait {
            if c.busy.is_none() && c.now - *t > 10.0 {
                self.wait = None;
            }
        }
        let done: Vec<(String, Result<(), String>)> = c.done.iter().filter(|(o, _)| o.starts_with("fn-")).cloned().collect();
        for (op, r) in done {
            if self.wait.as_ref().map(|w| w.0 == op).unwrap_or(false) {
                self.wait = None;
            }
            if let Err(e) = r {
                *c.toast = Some((e, false));
                if op == "fn-flash-on" {
                    self.flash_pending = None;
                }
                self.preview_after = false;
                continue;
            }
            let n = self.scene.scene + 1;
            match op.as_str() {
                "fn-night" => {
                    *c.toast = Some(("Nachtmodus gespeichert.".into(), true));
                    if self.top() == Some(Page::Night) {
                        self.pop();
                    }
                }
                "fn-scene-off" => self.push(Page::SceneEdit, c),
                "fn-scene-save" => {
                    self.scene.dirty = false;
                    self.scene.before = self.scene.groups.iter().flat_map(|g| g.devs.iter().copied()).collect();
                    if self.preview_after {
                        self.preview_after = false;
                        self.preview(c, self.scene.scene, true);
                    } else {
                        self.auto(c, "fn-scene-auto", true);
                    }
                }
                "fn-scene-preview" => *c.toast = Some((format!("Vorschau: Lichtszene {n} wird aufgerufen."), true)),
                "fn-scene-auto" => {
                    *c.toast = Some((format!("Lichtszene {n} gespeichert."), true));
                    self.pop_to(Page::Scenes);
                }
                "fn-scene-del" => *c.toast = Some(("Lichtszene entfernt.".into(), true)),
                "fn-flash-on" => {
                    if let Some(sa) = self.flash_pending.take() {
                        self.flash = Some((sa, c.now + 1.0));
                    }
                }
                "fn-hcl-time" => {
                    let mut d = c.data.clone();
                    d.hcl_on = true;
                    if d.hcl[0].0 == EMPTY {
                        d.hcl = hcl_curve(1);
                    }
                    self.start(c, "fn-hcl-on", Flow::Upload(vec![Block::TwList]), d);
                }
                "fn-hcl-on" => *c.toast = Some(("HCL eingeschaltet.".into(), true)),
                "fn-hcl-off" => *c.toast = Some(("HCL ausgeschaltet.".into(), true)),
                "fn-hcl-curve" => {
                    *c.toast = Some(("Aktive Kurve gespeichert.".into(), true));
                    if matches!(self.top(), Some(Page::HclEdit) | Some(Page::HclView(_))) {
                        self.pop();
                    }
                }
                "fn-preset" | "fn-preset-del" => {
                    *c.toast = Some((if op == "fn-preset" { "Voreinstellung gespeichert." } else { "Voreinstellung entfernt." }.into(), true));
                    if self.top() == Some(Page::Preset) {
                        self.pop();
                    }
                }
                "fn-adj" => {
                    let msg = if c.data.wl_function == 2 {
                        "Angrenzende Bereiche gespeichert.".to_string()
                    } else {
                        "Da alle Melder entfernt wurden, ist die Konfiguration der angrenzenden Bereiche entfernt.".to_string()
                    };
                    *c.toast = Some((msg, true));
                    if self.top() == Some(Page::Adjacent) {
                        self.init_page(Page::Adjacent, c);
                    }
                }
                "fn-door-input" => *c.toast = Some(("230V-Eingang für die Falttür zugeordnet.".into(), true)),
                "fn-door-del" => *c.toast = Some(("Falttürkonfiguration entfernt.".into(), true)),
                "fn-comm" => {
                    *c.toast = Some(("Kommunikation gespeichert.".into(), true));
                    if self.top() == Some(Page::CommId) {
                        self.pop();
                    }
                }
                _ => {}
            }
        }
    }

    fn auto(&mut self, c: &mut PageCtx, op: &str, force: bool) {
        if !force && !self.can_start(c) {
            return;
        }
        let d = c.data.clone();
        self.start(c, op, Flow::Send { ty: 554, payload: auto_payload(&d), reply: Some(555) }, d);
    }

    fn preview(&mut self, c: &mut PageCtx, scene: u8, force: bool) {
        if !force && !self.can_start(c) {
            return;
        }
        let d = c.data.clone();
        let flow = Flow::SendAll(vec![(1030, vec![10, 0, 0], Some(1064)), (1082, vec![scene], Some(1083))]);
        self.start(c, "fn-scene-preview", flow, d);
    }

    fn tick_flash(&mut self, ui: &egui::Ui, c: &mut PageCtx) {
        if let Some((sa, t)) = self.flash {
            if c.now >= t {
                if self.can_start(c) {
                    self.flash = None;
                    let d = c.data.clone();
                    self.start(c, "fn-flash-off", Flow::Send { ty: 1029, payload: vec![sa, 0, 0], reply: Some(1063) }, d);
                } else {
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
                }
            } else {
                ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64((t - c.now).max(0.05)));
            }
        }
    }

    fn save_scene(&mut self, c: &mut PageCtx, preview: bool) {
        if self.scene.dirty {
            let levels = scene_levels(&self.scene.groups, &self.scene.before);
            self.preview_after = preview;
            let d = c.data.clone();
            self.start(c, "fn-scene-save", Flow::SetScene { scene: self.scene.scene, levels }, d);
        } else if preview {
            self.preview(c, self.scene.scene, false);
        } else {
            self.auto(c, "fn-scene-auto", false);
        }
    }

    fn leave_group(&mut self) {
        self.scene.groups.retain(|g| !g.devs.is_empty());
        self.scene.groups.sort_by(|a, b| b.pct.cmp(&a.pct));
        self.pop();
    }

    fn back(&mut self, c: &mut PageCtx) {
        match self.top() {
            Some(Page::SceneGroup(_)) => self.leave_group(),
            Some(Page::SceneEdit) => {
                self.pop();
                // lights back to daylight control after create / preview
                self.auto(c, "fn-auto", false);
            }
            _ => self.pop(),
        }
    }

    fn run_ask(&mut self, a: Ask, c: &mut PageCtx) {
        self.ask = None;
        let mut d = c.data.clone();
        match a {
            Ask::CreateScene => {
                let Some(s) = first_free_scene(&d.devices) else { return };
                self.scene = SceneDraft { scene: s, ..Default::default() };
                self.start(c, "fn-scene-off", Flow::Send { ty: 1030, payload: vec![10, 0, 0], reply: Some(1064) }, d);
            }
            Ask::DelScene(s) => {
                let levels: Vec<(u8, u8)> = d.devices.iter().filter(|x| x.scenes[s as usize] != 255).map(|x| (x.sa, 255)).collect();
                self.scene.scene = s;
                self.start(c, "fn-scene-del", Flow::SetScene { scene: s, levels }, d);
            }
            Ask::DelPreset(i) => {
                d.tw_presets[i] = (EMPTY, EMPTY);
                self.start(c, "fn-preset-del", Flow::Upload(vec![Block::TwPreset]), d);
            }
            Ask::ApplyCurve(n) => {
                d.hcl = hcl_curve(n);
                self.start(c, "fn-hcl-curve", Flow::Upload(vec![Block::TwList]), d);
            }
            Ask::SendCurve => {
                d.hcl = self.curve;
                self.start(c, "fn-hcl-curve", Flow::Upload(vec![Block::TwList]), d);
            }
            Ask::DoorsRemove => {
                door_remove(&mut d);
                self.start(c, "fn-door-del", Flow::Upload(vec![Block::Wired, Block::UserConfig, Block::WirelessLink]), d);
            }
            Ask::CommOff => {
                d.set_u8(UC_NETWORK_ID, 0);
                d.set_bit(UC_FUNC1, F1_WIRELESS_SLAVE, false);
                self.start(c, "fn-comm", Flow::Upload(vec![Block::UserConfig]), d);
            }
        }
    }

    // ------------------------------------------------------------- pages ----

    fn title(&self, p: Page) -> (String, &'static str) {
        match p {
            Page::Hidden => ("Funktionen".into(), ""),
            Page::Night => ("Nachtmodus".into(), "Lege fest, wie sich das Licht im Nachtmodus verhält."),
            Page::Scenes => ("Lichtszenen".into(), "Lege bis zu 16 Lichtszenen mit festen Lichtstärken an."),
            Page::SceneEdit => (format!("Lichtszene {}", self.scene.scene + 1), "Fasse Leuchten mit gleicher Lichtstärke zu Gruppen zusammen."),
            Page::SceneGroup(k) => (format!("Gruppe {}", k + 1), "Wähle die Leuchten dieser Gruppe und ihre Lichtstärke."),
            Page::Tw => ("Tunable White / HCL".into(), "Farbtemperatur-Voreinstellungen und Tagesverlauf (HCL)."),
            Page::Preset => (format!("Tunable White (TBW) Voreinstellung {}", self.preset.0 + 1), "Wähle Farbtemperatur und Luxwert."),
            Page::HclView(n) => (format!("Vordefinierte Kurve {n}"), "Farbtemperatur und Luxwert über 24 Stunden."),
            Page::HclEdit => ("Aktive Kurve".into(), "Wähle eine Stunde und passe Farbtemperatur und Luxwert an."),
            Page::Adjacent => ("Angrenzende Bereiche".into(), "Dieser Melder schaltet auch ein, wenn benachbarte Melder Bewegung erkennen."),
            Page::Doors => ("Falttüren".into(), "Bei offener Falttür arbeiten die Melder beider Räume wie ein Raum."),
            Page::Comm => ("Master - Sekundär-Melder".into(), "Drahtlose Kommunikation mit Sekundär-Meldern."),
            Page::CommId => ("Kommunikations-ID einstellen".into(), "Master und Sekundär-Melder mit derselben ID arbeiten zusammen."),
        }
    }

    fn body(&mut self, ui: &mut egui::Ui, c: &mut PageCtx, p: Page) {
        match p {
            Page::Hidden => self.hidden_ui(ui, c),
            Page::Night => self.night_ui(ui, c),
            Page::Scenes => self.scenes_ui(ui, c),
            Page::SceneEdit => self.scene_edit_ui(ui, c),
            Page::SceneGroup(k) => self.scene_group_ui(ui, c, k),
            Page::Tw => self.tw_ui(ui, c),
            Page::Preset => self.preset_ui(ui, c),
            Page::HclView(n) => self.hcl_view_ui(ui, c, n),
            Page::HclEdit => self.hcl_edit_ui(ui, c),
            Page::Adjacent => self.adjacent_ui(ui, c),
            Page::Doors => self.doors_ui(ui, c),
            Page::Comm => self.comm_ui(ui, c),
            Page::CommId => self.comm_id_ui(ui, c),
        }
    }

    fn footer(&mut self, ui: &mut egui::Ui, c: &mut PageCtx, p: Page) {
        if let Some(a) = self.ask {
            let text = match a {
                Ask::CreateScene => "Wenn du eine Lichtszene erstellst, werden alle Leuchten ausgeschaltet. Fortfahren?".to_string(),
                Ask::DelScene(s) => format!("Lichtszene {} entfernen?", s + 1),
                Ask::DelPreset(i) => format!("Tunable White (TBW) Voreinstellung {} entfernen?", i + 1),
                Ask::ApplyCurve(_) | Ask::SendCurve => "Willst du die aktive Kurve wirklich mit dieser überschreiben?".to_string(),
                Ask::DoorsRemove => "Falttürkonfiguration dieses Melders entfernen?".to_string(),
                Ask::CommOff => "Drahtlose Kommunikation AUSSCHALTEN?".to_string(),
            };
            let can = self.can_start(c);
            let mut yes = false;
            let mut no = false;
            widgets::card(ui, |ui| {
                ui.label(RichText::new(text).size(17.0).strong());
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if widgets::grey_button(ui, "Abbrechen") {
                        no = true;
                    }
                    if ui.add_enabled(can, pill("Ja")).clicked() {
                        yes = true;
                    }
                });
            });
            if no {
                self.ask = None;
            } else if yes {
                self.run_ask(a, c);
            }
            return;
        }
        let can = self.can_start(c);
        match p {
            Page::Night => {
                if widgets::done_button(ui, "Fertig", can) {
                    let mut d = c.data.clone();
                    for z in 1..=4 {
                        d.set_z8(z, Z_PRESENCE_LVL, self.night_lvl[0]);
                        d.set_z8(z, Z_NON_PRESENCE_LVL, self.night_lvl[1]);
                        d.set_z16(z, Z_T_PRESENCE, self.night_delay[0]);
                        d.set_z16(z, Z_T_NON_PRESENCE, self.night_delay[1]);
                    }
                    if d == *c.data {
                        self.pop();
                    } else {
                        self.start(c, "fn-night", Flow::Upload(vec![Block::UserConfig]), d);
                    }
                }
            }
            Page::SceneEdit => {
                let any = self.scene.groups.iter().any(|g| !g.devs.is_empty()) || !self.scene.before.is_empty();
                if widgets::done_button(ui, "Speichern", can && any) {
                    self.save_scene(c, false);
                }
            }
            Page::SceneGroup(_) => {
                if widgets::done_button(ui, "Fertig", true) {
                    self.leave_group();
                }
            }
            Page::Preset => {
                if widgets::done_button(ui, "Fertig", can) {
                    let mut d = c.data.clone();
                    let (i, k, l) = self.preset;
                    d.tw_presets[i] = (k, l);
                    self.start(c, "fn-preset", Flow::Upload(vec![Block::TwPreset]), d);
                }
            }
            Page::HclEdit => {
                if widgets::done_button(ui, "Senden", can) {
                    self.ask = Some(Ask::SendCurve);
                }
            }
            Page::Adjacent => {
                if widgets::done_button(ui, "Speichern", can && c.data.wl_function != 1) {
                    let mut d = c.data.clone();
                    adjacent_apply(&mut d, &self.adj_ids, self.adj_level, seed());
                    self.start(c, "fn-adj", Flow::Upload(vec![Block::UserConfig, Block::WirelessLink]), d);
                }
            }
            Page::CommId => {
                if widgets::done_button(ui, "Fertig", can) {
                    if self.comm_id == 0 {
                        if c.data.bit(UC_FUNC1, F1_WIRELESS_SLAVE) || c.data.u8(UC_NETWORK_ID) != 0 {
                            self.ask = Some(Ask::CommOff);
                        } else {
                            self.pop();
                        }
                    } else {
                        let mut d = c.data.clone();
                        d.set_u8(UC_NETWORK_ID, self.comm_id);
                        d.set_bit(UC_FUNC1, F1_WIRELESS_SLAVE, true);
                        self.start(c, "fn-comm", Flow::Upload(vec![Block::UserConfig]), d);
                    }
                }
            }
            _ => {
                if widgets::done_button(ui, "Fertig", true) {
                    self.pop();
                }
            }
        }
    }

    fn hidden_ui(&mut self, ui: &mut egui::Ui, c: &mut PageCtx) {
        let d = c.data;
        widgets::card(ui, |ui| {
            ui.label(RichText::new("Keine Funktionen verfügbar").size(18.0).strong());
            ui.add_space(4.0);
            if !d.zones_mode() {
                widgets::info(ui, "Der Melder arbeitet im Broadcast-Modus. Die Zusatzfunktionen gibt es nur, wenn die Leuchten in Zonen aufgeteilt sind.");
            } else {
                widgets::info(ui, "Im LLM-Modus ohne Tunable White gibt es keine Zusatzfunktionen.");
            }
        });
    }

    fn night_ui(&mut self, ui: &mut egui::Ui, c: &mut PageCtx) {
        widgets::info(ui, "Der Nachtmodus wird nur über einen Schalter oder eine Zeitschaltuhr eingeschaltet: EIN = Nachtmodus, AUS = Tagesmodus. Die Werte gelten für alle Zonen.");
        ui.add_space(8.0);
        if !night_assigned(c.data) {
            widgets::card(ui, |ui| {
                ui.label(RichText::new("Kein verdrahtetes Eingabegerät mit Nachtmodusfunktion").size(17.0).strong().color(CORAL));
                widgets::info(ui, "Weise unter Taster > 230V-Eingänge einem verdrahteten Eingabegerät die Funktion Nachtmodus zu, sonst lässt sich der Nachtmodus nicht einschalten.");
            });
        }
        widgets::card(ui, |ui| {
            widgets::combo(ui, "fn-n-l0", "Lichtstärke bei Anwesenheit", &mut self.night_lvl[0], &LIGHT_LEVELS, |v| format!("{v} %"));
            widgets::combo(ui, "fn-n-d0", "Ausschaltverzögerung bei Anwesenheit", &mut self.night_delay[0], &NIGHT_DELAYS, |v| widgets::fmt_secs(v as u32));
            widgets::combo(ui, "fn-n-l1", "Lichtstärke bei Nichtanwesenheit", &mut self.night_lvl[1], &LIGHT_LEVELS, |v| format!("{v} %"));
            widgets::combo(ui, "fn-n-d1", "Abschaltverzögerung bei Nichtanwesenheit", &mut self.night_delay[1], &NIGHT_DELAYS, |v| if v == EMPTY { "Nie".into() } else { widgets::fmt_secs(v as u32) });
        });
    }

    fn scenes_ui(&mut self, ui: &mut egui::Ui, c: &mut PageCtx) {
        let can = self.can_start(c);
        let devs = c.data.devices.clone();
        if devs.is_empty() {
            widgets::card(ui, |ui| {
                ui.label(RichText::new("Keine Leuchten bekannt").size(17.0).strong());
                widgets::info(ui, "Frage den DALI-Bus ab, um die Leuchten und ihre Lichtszenen zu lesen.");
            });
        }
        let used = scenes_in_use(&devs);
        if used.is_empty() && !devs.is_empty() {
            widgets::info(ui, "Noch keine Lichtszene angelegt.");
            ui.add_space(6.0);
        }
        let mut act: Option<(u8, u8)> = None; // (0 edit / 1 preview / 2 remove, scene)
        for s in &used {
            let groups = scene_groups(&devs, *s);
            let n_dev: usize = groups.iter().map(|g| g.1.len()).sum();
            widgets::card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(format!("Lichtszene {}", s + 1)).size(19.0).strong());
                        ui.label(RichText::new(format!("{} Gruppen · {} Geräte", groups.len(), n_dev)).size(16.0).color(widgets::GREY_TEXT()));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add_enabled(can, egui::Button::new("Entfernen")).clicked() {
                            act = Some((2, *s as u8));
                        }
                        if ui.add_enabled(can, egui::Button::new("Vorschau")).clicked() {
                            act = Some((1, *s as u8));
                        }
                        if ui.add_enabled(can, egui::Button::new("Bearbeiten")).clicked() {
                            act = Some((0, *s as u8));
                        }
                    });
                });
            });
        }
        match act {
            Some((0, s)) => {
                let groups = scene_groups(&devs, s as usize);
                self.scene = SceneDraft {
                    scene: s,
                    before: groups.iter().flat_map(|g| g.1.iter().copied()).collect(),
                    groups: groups.into_iter().map(|(l, v)| Group { pct: level_to_pct(l), orig: Some((level_to_pct(l), l)), devs: v }).collect(),
                    dirty: false,
                };
                self.push(Page::SceneEdit, c);
                return;
            }
            Some((1, s)) => {
                self.scene.scene = s;
                self.preview(c, s, false);
            }
            Some((_, s)) => self.ask = Some(Ask::DelScene(s)),
            None => {}
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if used.len() < 16 && !devs.is_empty() {
                if ui.add_enabled(can, egui::Button::new(RichText::new("+ Neue Lichtszene").size(16.0)).fill(CARD_HI()).corner_radius(22.0).min_size(vec2(160.0, 40.0))).clicked() {
                    self.ask = Some(Ask::CreateScene);
                }
            }
            if ui.add_enabled(can, egui::Button::new(RichText::new("DALI-Bus abfragen").size(16.0)).fill(CARD_HI()).corner_radius(22.0).min_size(vec2(160.0, 40.0))).clicked() {
                let d = c.data.clone();
                self.start(c, "fn-scan", Flow::BusScan, d);
            }
        });
        if used.len() >= 16 {
            ui.add_space(6.0);
            widgets::info(ui, "Du kannst nur 16 Lichtszenen erstellen. Entferne eine, um eine neue anzulegen.");
        }
        ui.add_space(6.0);
        widgets::info(ui, "Taster, die eine entfernte Lichtszene aufrufen, passt du im Tab Taster an.");
    }

    fn scene_edit_ui(&mut self, ui: &mut egui::Ui, c: &mut PageCtx) {
        let can = self.can_start(c);
        let data = c.data;
        let devs = &data.devices;
        let label = |sa: u8| devs.iter().find(|d| d.sa == sa).map(|d| d.label()).unwrap_or(format!("A{sa}"));
        widgets::info(ui, "Die Gruppen sind nach Lichtstärke sortiert. Alle Leuchten einer Gruppe haben dieselbe Lichtstärke.");
        ui.add_space(8.0);
        if self.scene.groups.is_empty() {
            widgets::info(ui, "Noch keine Gruppe. Lege eine Gruppe an und wähle ihre Leuchten.");
            ui.add_space(6.0);
        }
        let mut open = None;
        let mut remove = None;
        for (k, g) in self.scene.groups.iter().enumerate() {
            widgets::card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(format!("Gruppe {}", k + 1)).size(18.0).strong());
                        ui.label(RichText::new(format!("Helligkeitsniveau {} %", g.pct)).size(16.0).color(widgets::GREY_TEXT()));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Entfernen").clicked() {
                            remove = Some(k);
                        }
                        if ui.button("Bearbeiten").clicked() {
                            open = Some(k);
                        }
                    });
                });
                let names: Vec<String> = g.devs.iter().map(|sa| label(*sa)).collect();
                widgets::info(ui, &names.join(", "));
            });
        }
        let mut pcts: Vec<u8> = self.scene.groups.iter().map(|g| g.pct).collect();
        pcts.sort();
        if pcts.windows(2).any(|w| w[0] == w[1]) {
            widgets::card(ui, |ui| {
                ui.label(RichText::new("Zwei Gruppen mit der gleichen Lichtstärke erkannt").size(17.0).strong().color(CORAL));
                widgets::info(ui, "Wähle für eine der Gruppen eine andere Lichtstärke, sonst werden sie beim Speichern zu einer Gruppe.");
            });
        }
        let assigned: usize = self.scene.groups.iter().map(|g| g.devs.len()).sum();
        let total = devs.len();
        ui.horizontal(|ui| {
            if widgets::grey_button(ui, "+ Gruppe hinzufügen") && assigned < total {
                self.scene.groups.push(Group { pct: 100, orig: None, devs: Vec::new() });
                open = Some(self.scene.groups.len() - 1);
            }
            if ui.add_enabled(can && assigned > 0, egui::Button::new(RichText::new("Vorschau").size(16.0)).fill(CARD_HI()).corner_radius(22.0).min_size(vec2(160.0, 40.0))).clicked() {
                self.save_scene(c, true);
            }
        });
        if assigned >= total {
            widgets::info(ui, "Alle Leuchten sind einer Gruppe zugewiesen.");
        }
        if self.scene.dirty {
            widgets::info(ui, "Nicht gespeicherte Änderungen. Die Vorschau speichert die Szene zuerst.");
        }
        if let Some(k) = remove {
            self.scene.groups.remove(k);
            self.scene.dirty = true;
        } else if let Some(k) = open {
            self.push(Page::SceneGroup(k), c);
        }
    }

    fn scene_group_ui(&mut self, ui: &mut egui::Ui, c: &mut PageCtx, k: usize) {
        if k >= self.scene.groups.len() {
            self.pop();
            return;
        }
        let can = self.can_start(c);
        widgets::card(ui, |ui| {
            ui.label(RichText::new("Lichtstärke für diese Gruppe einstellen").size(17.0).strong());
            let g = &mut self.scene.groups[k];
            if widgets::pct_slider(ui, "Lichtstärke", &mut g.pct, 0, 100) {
                self.scene.dirty = true;
            }
            let g = &self.scene.groups[k];
            widgets::info(ui, &format!("Helligkeitsniveau {} % (DALI-Wert {})", g.pct, g.level()));
        });
        widgets::info(ui, "Tippe eine Leuchte an, um sie in die Gruppe aufzunehmen. Sie blinkt dabei kurz auf.");
        ui.add_space(6.0);
        let devs = c.data.devices.clone();
        let mut flash = None;
        for z in [Some(1u8), Some(2), Some(3), Some(4), None] {
            let list: Vec<&BusDevice> = devs.iter().filter(|d| d.zone == z).collect();
            if list.is_empty() {
                continue;
            }
            ui.horizontal(|ui| {
                widgets::zone_dot(ui, z);
                ui.label(RichText::new(match z {
                    Some(n) => format!("Zone {n}"),
                    None => "Ohne Zone".into(),
                }).size(18.0).strong());
            });
            ui.add_space(4.0);
            for d in list {
                let mut on = self.scene.groups[k].devs.contains(&d.sa);
                let other = self.scene.groups.iter().enumerate().find(|(j, g)| *j != k && g.devs.contains(&d.sa)).map(|(j, _)| j);
                let text = match other {
                    Some(j) => format!("{}  ·  Bereits zugewiesen (Gruppe {})", d.label(), j + 1),
                    None => d.label(),
                };
                if widgets::check_row(ui, &mut on, &text, true) {
                    for g in self.scene.groups.iter_mut() {
                        g.devs.retain(|x| *x != d.sa);
                    }
                    if on {
                        self.scene.groups[k].devs.push(d.sa);
                        flash = Some(d.sa);
                    }
                    self.scene.dirty = true;
                }
            }
        }
        if let Some(sa) = flash {
            if can && self.flash.is_none() {
                self.flash_pending = Some(sa);
                let d = c.data.clone();
                self.start(c, "fn-flash-on", Flow::Send { ty: 1029, payload: vec![sa, 1, 0], reply: Some(1063) }, d);
            }
        }
    }

    fn tw_ui(&mut self, ui: &mut egui::Ui, c: &mut PageCtx) {
        let can = self.can_start(c);
        widgets::section(ui, "Human Centric Lighting (HCL)");
        let mut on = c.data.hcl_on;
        if widgets::toggle_row(ui, &mut on, "HCL", "Farbtemperatur und Luxwert folgen dem Tagesverlauf") && can {
            let d = c.data.clone();
            if on {
                // the detector needs the time first; an empty curve gets curve 1
                self.start(c, "fn-hcl-time", Flow::SetTime, d);
            } else {
                let mut d = d;
                d.hcl_on = false;
                self.start(c, "fn-hcl-off", Flow::Upload(vec![Block::TwList]), d);
            }
        }
        let empty = c.data.hcl[0].0 == EMPTY;
        let mut go = None;
        if widgets::nav_card(ui, Icon::Curve, "Aktive Kurve", &[if empty { "Keine Kurve gespeichert".into() } else { "Ansehen und bearbeiten".into() }]) {
            go = Some(Page::HclEdit);
        }
        ui.add_space(6.0);
        for n in 1..=2u8 {
            if widgets::nav_card(ui, Icon::Curve, &format!("Vordefinierte Kurve {n}"), &["Ansehen und übernehmen".into()]) {
                go = Some(Page::HclView(n));
            }
            ui.add_space(6.0);
        }
        widgets::section(ui, "Tunable White (TBW) Voreinstellungen");
        for (i, (k, l)) in c.data.tw_presets.iter().enumerate() {
            if preset_empty(*k) {
                continue;
            }
            if widgets::nav_card(ui, Icon::Palette, &format!("Tunable White (TBW) Voreinstellung {}", i + 1), &[format!("Farbtemperatur: {k} K"), fmt_preset_lux(*l)]) {
                self.preset = (i, *k, *l);
                go = Some(Page::Preset);
            }
            ui.add_space(6.0);
        }
        match c.data.tw_presets.iter().position(|p| preset_empty(p.0)) {
            Some(i) => {
                if widgets::grey_button(ui, "+ Neue Voreinstellung") {
                    self.preset = (i, 4000, EMPTY);
                    go = Some(Page::Preset);
                }
            }
            None => widgets::info(ui, "Du kannst höchstens 4 Voreinstellungen anlegen."),
        }
        if let Some(p) = go {
            self.push(p, c);
        }
    }

    fn preset_ui(&mut self, ui: &mut egui::Ui, c: &mut PageCtx) {
        let kmin = kelvin_min(c.data);
        let kelvins: Vec<u16> = (kmin..=K_MAX).step_by(100).collect();
        widgets::card(ui, |ui| {
            widgets::combo(ui, "fn-p-k", "Farbtemperatur", &mut self.preset.1, &kelvins, |k| format!("{k} K"));
        });
        widgets::section(ui, "Luxwert");
        let mut follow = self.preset.2 == EMPTY;
        if widgets::option_list(ui, &mut follow, &[(true, "Zoneneinstellungen für Luxwert beachten".to_string()), (false, "Fester Luxwert".to_string())]) {
            self.preset.2 = if follow { EMPTY } else { 500 };
        }
        if !follow {
            widgets::card(ui, |ui| {
                widgets::combo(ui, "fn-p-l", "Fester Luxwert", &mut self.preset.2, &FIXED_LUX, |l| format!("{l} lx"));
            });
        }
        if !tw_preset_assigned(c.data) {
            widgets::card(ui, |ui| {
                ui.label(RichText::new("Kein geeignetes verdrahtetes Eingabegerät gefunden").size(17.0).strong().color(CORAL));
                widgets::info(ui, "Tunable White lässt sich nur über verdrahtete Eingabegeräte aufrufen. Weise die Voreinstellung unter Taster einem 230V-Eingang zu.");
            });
        }
        let i = self.preset.0;
        if !preset_empty(c.data.tw_presets[i].0) && widgets::grey_button(ui, "Voreinstellung entfernen") {
            self.ask = Some(Ask::DelPreset(i));
        }
    }

    fn hcl_view_ui(&mut self, ui: &mut egui::Ui, c: &mut PageCtx, n: u8) {
        let curve = hcl_curve(n);
        widgets::card(ui, |ui| {
            curve_graph(ui, &curve, None);
            widgets::info(ui, "Linie: Farbtemperatur · Balken: Luxwert");
        });
        if c.data.hcl == curve {
            widgets::info(ui, "Diese Kurve ist die aktive Kurve.");
        } else if widgets::grey_button(ui, "Als aktive Kurve übernehmen") {
            self.ask = Some(Ask::ApplyCurve(n));
        }
    }

    fn hcl_edit_ui(&mut self, ui: &mut egui::Ui, c: &mut PageCtx) {
        let kmin = kelvin_min(c.data);
        if self.curve_was_empty {
            widgets::info(ui, "Auf dem Melder ist keine Kurve gespeichert; als Vorlage ist die vordefinierte Kurve 1 geladen.");
            ui.add_space(6.0);
        }
        widgets::card(ui, |ui| {
            if let Some(h) = curve_graph(ui, &self.curve, Some(self.hour)) {
                self.hour = h;
            }
            widgets::info(ui, "Linie: Farbtemperatur · Balken: Luxwert. Tippe eine Stunde an, um sie zu wählen.");
        });
        let h = self.hour.min(23);
        widgets::card(ui, |ui| {
            ui.horizontal(|ui| {
                widgets::form_label(ui, "Stunde");
                if ui.button(RichText::new("◀").size(16.0)).clicked() {
                    self.hour = (h + 23) % 24;
                }
                ui.label(RichText::new(format!("{h:02}:00 Uhr")).size(18.0).strong());
                if ui.button(RichText::new("▶").size(16.0)).clicked() {
                    self.hour = (h + 1) % 24;
                }
            });
            let (k, l) = &mut self.curve[h];
            ui.horizontal(|ui| {
                widgets::form_label(ui, "Farbtemperatur");
                if ui.button(RichText::new(" − ").size(16.0)).clicked() {
                    *k = kelvin_step(*k, false, kmin);
                }
                ui.label(RichText::new(if *k == EMPTY { "–".to_string() } else { format!("{k} K") }).size(18.0).strong());
                if ui.button(RichText::new(" + ").size(16.0)).clicked() {
                    *k = kelvin_step(*k, true, kmin);
                }
            });
            ui.horizontal(|ui| {
                widgets::form_label(ui, "Luxwert");
                if ui.button(RichText::new(" − ").size(16.0)).clicked() {
                    *l = lux_step(*l, false);
                }
                ui.label(RichText::new(if *l == EMPTY { "–".to_string() } else { format!("{l} lx") }).size(18.0).strong());
                if ui.button(RichText::new(" + ").size(16.0)).clicked() {
                    *l = lux_step(*l, true);
                }
            });
            widgets::info(ui, &format!("Farbtemperatur {kmin}–{K_MAX} K in Schritten von 100 K, Luxwert 20–{LUX_MAX} lx."));
        });
        if c.data.hcl != self.curve {
            widgets::info(ui, "Geänderte Kurve – mit „Senden“ wird sie zur aktiven Kurve.");
        }
    }

    fn adjacent_ui(&mut self, ui: &mut egui::Ui, c: &mut PageCtx) {
        let d = c.data;
        if d.wl_function == 1 {
            widgets::card(ui, |ui| {
                ui.label(RichText::new("Wird in der Falttürkonfiguration verwendet").size(17.0).strong().color(CORAL));
                widgets::info(ui, "Ein Melder kann nicht gleichzeitig zu einer Falttür und zu angrenzenden Bereichen gehören. Entferne zuerst die Falttürkonfiguration.");
            });
            return;
        }
        widgets::info(ui, "Trage die Netzwerk-IDs von bis zu 16 anderen Meldern ein. Erkennt einer davon Bewegung, schaltet dieser Melder mit der eingestellten Lichtstärke ein.");
        ui.add_space(4.0);
        widgets::info(ui, "Jeder eingetragene Melder muss dasselbe auf seiner Seite eingerichtet bekommen: verbinde dich mit ihm, vergib eine eigene Netzwerk-ID und schalte dort angrenzende Bereiche ein.");
        ui.add_space(8.0);
        let own = d.u8(UC_NETWORK_ID);
        widgets::card(ui, |ui| {
            ui.label(RichText::new("Dieser Melder").size(17.0).strong());
            widgets::info(ui, &if own == 0 || own >= 254 { "Noch keine Netzwerk-ID – beim Speichern wird eine freie ID vergeben.".to_string() } else { format!("Netzwerk-ID {own}") });
        });
        widgets::section(ui, &format!("Melder ({} von 16)", self.adj_ids.len()));
        let mut remove = None;
        for (k, id) in self.adj_ids.iter().enumerate() {
            widgets::card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("Melder mit Netzwerk-ID {id}")).size(17.0));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Entfernen").clicked() {
                            remove = Some(k);
                        }
                    });
                });
            });
        }
        if let Some(k) = remove {
            self.adj_ids.remove(k);
        }
        if self.adj_ids.len() < 16 {
            ui.horizontal(|ui| {
                widgets::form_label(ui, "Netzwerk-ID hinzufügen");
                ui.add(egui::DragValue::new(&mut self.adj_add).range(1..=253));
                let ok = !self.adj_ids.contains(&self.adj_add) && self.adj_add != own && (1..254).contains(&self.adj_add);
                if ui.add_enabled(ok, egui::Button::new("Hinzufügen")).clicked() {
                    self.adj_ids.push(self.adj_add);
                    self.adj_add = (1..254u8).find(|i| !self.adj_ids.contains(i) && *i != own).unwrap_or(1);
                }
            });
        } else {
            widgets::info(ui, "Es sind höchstens 16 Melder möglich.");
        }
        widgets::section(ui, "Lichtstärke");
        widgets::card(ui, |ui| {
            widgets::pct_slider(ui, "Lichtstärke", &mut self.adj_level, 0, 100);
            widgets::info(ui, "Die Lichtstärke ist ein Prozentsatz der Gesamtlichtleistung.");
        });
        if self.adj_ids.is_empty() && d.wl_function == 2 {
            widgets::info(ui, "Ohne Melder wird die Konfiguration der angrenzenden Bereiche beim Speichern entfernt.");
        }
    }

    fn doors_ui(&mut self, ui: &mut egui::Ui, c: &mut PageCtx) {
        let can = self.can_start(c);
        let d = c.data.clone();
        if d.wl_function == 2 {
            widgets::card(ui, |ui| {
                ui.label(RichText::new("Wird in angrenzenden Bereichen verwendet").size(17.0).strong().color(CORAL));
                widgets::info(ui, "Ein Melder kann nicht gleichzeitig zu angrenzenden Bereichen und zu einer Falttür gehören.");
            });
        }
        let count = if d.wl_function == 1 { folding_doors_count(&d.wl_ids) } else { 0 };
        widgets::card(ui, |ui| {
            ui.label(RichText::new("Stand dieses Melders").size(17.0).strong());
            if count > 0 {
                let rooms: Vec<String> = d.wl_ids[..8].iter().take_while(|&&x| x != 254).map(|x| x.to_string()).collect();
                widgets::info(ui, &format!("{count} {} · {} Räume", if count == 1 { "Falttür" } else { "Falttüren" }, rooms.len()));
                widgets::info(ui, &format!("Netzwerk-IDs der Räume: {}", rooms.join(", ")));
                widgets::info(ui, &format!("Eigene Netzwerk-ID: {} · Parameter {}", d.u8(UC_NETWORK_ID), d.wl_param));
            } else if d.wl_function == 1 {
                widgets::info(ui, "Falttürkonfiguration vorhanden, aber ungültig.");
            } else {
                widgets::info(ui, "Keine Falttürkonfiguration.");
            }
            match door_input(&d) {
                Some(i) => widgets::info(ui, &format!("230V-Eingang: Eingabegerät T{} (offen / geschlossen)", i + 1)),
                None => widgets::info(ui, "Kein 230V-Eingang zugeordnet."),
            }
        });
        if d.wl_function != 2 {
            widgets::section(ui, "230V-Eingang zuordnen");
            let n = (*d.profile.get(P_NUM_PB).unwrap_or(&4)).clamp(1, 4) as usize;
            let opts: Vec<(usize, String)> = (0..n).map(|i| (i, format!("Eingabegerät T{}", i + 1))).collect();
            widgets::option_list(ui, &mut self.door_pick, &opts);
            if ui.add_enabled(can, egui::Button::new(RichText::new("230V-Eingang zuordnen").size(16.0)).fill(CARD_HI()).corner_radius(22.0).min_size(vec2(160.0, 40.0))).clicked() {
                let mut nd = d.clone();
                door_assign(&mut nd, self.door_pick);
                self.start(c, "fn-door-input", Flow::Upload(vec![Block::Wired]), nd);
            }
            widgets::info(ui, "Der Eingang meldet „Falttür offen“ bzw. „Falttür geschlossen“ für alle Zonen; andere Eingänge mit dieser Funktion werden zurückgesetzt.");
        }
        let configured = d.wl_function == 1 || d.bit(UC_FUNC1, F1_WIRELESS_LINK) && d.wl_function != 2 || door_input(&d).is_some();
        if configured {
            ui.add_space(8.0);
            if ui.add_enabled(can, egui::Button::new(RichText::new("Konfiguration entfernen").size(16.0).color(CORAL)).fill(CARD_HI()).corner_radius(22.0).min_size(vec2(160.0, 40.0))).clicked() {
                self.ask = Some(Ask::DoorsRemove);
            }
        }
        ui.add_space(8.0);
        widgets::info(ui, "Das Einrichten mehrerer Melder für bis zu 3 Falttüren ist hier nicht enthalten. Du siehst den Stand dieses Melders, ordnest den 230V-Eingang zu oder entfernst die Konfiguration.");
    }

    fn comm_ui(&mut self, ui: &mut egui::Ui, c: &mut PageCtx) {
        let d = c.data;
        let id = d.u8(UC_NETWORK_ID);
        let mut on = d.bit(UC_FUNC1, F1_WIRELESS_SLAVE);
        let sub = if on && id > 0 { format!("Kommunikations-ID {id}") } else { "Aus".to_string() };
        let mut go = false;
        if widgets::toggle_row(ui, &mut on, "Drahtlose Kommunikation", &sub) {
            if on {
                go = true;
            } else {
                self.ask = Some(Ask::CommOff);
            }
        }
        ui.add_space(4.0);
        if widgets::nav_card(ui, Icon::Link, "Kommunikations-ID einstellen", &[if id == 0 { "Aus".into() } else { format!("ID {id}") }]) {
            go = true;
        }
        ui.add_space(8.0);
        widgets::info(ui, "Einen Sekundär-Melder verbindest du, indem du dich mit ihm verbindest und dort dieselbe Kommunikations-ID einstellst. Ein verbundener Sekundär-Melder leuchtet grün.");
        if go {
            self.push(Page::CommId, c);
        }
    }

    fn comm_id_ui(&mut self, ui: &mut egui::Ui, _c: &mut PageCtx) {
        let ids: Vec<u8> = (0..=99).collect();
        widgets::card(ui, |ui| {
            widgets::combo(ui, "fn-comm-id", "Kommunikations-ID", &mut self.comm_id, &ids, |v| if v == 0 { "Aus".into() } else { v.to_string() });
        });
        widgets::info(ui, "Wähle eine ID, die kein anderer Master in der Nähe verwendet. „Aus“ schaltet die drahtlose Kommunikation aus.");
    }
}

/// 24-hour graph: lux as bars (coloured by colour temperature), Kelvin as a
/// line. Returns the hour that was clicked.
fn curve_graph(ui: &mut egui::Ui, curve: &[(u16, u16); 24], sel: Option<usize>) -> Option<usize> {
    let w = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(vec2(w, 230.0), Sense::click());
    let p = ui.painter();
    let plot = egui::Rect::from_min_max(r.min + vec2(64.0, 14.0), r.max - vec2(64.0, 28.0));
    let (kmin, kmax) = (1800.0_f32, 6500.0_f32);
    let ky = |k: f32| plot.bottom() - ((k - kmin) / (kmax - kmin)).clamp(0.0, 1.0) * plot.height();
    let lmax = curve.iter().filter(|x| x.1 != EMPTY).map(|x| x.1).max().unwrap_or(0) as f32;
    let lux_top = ((lmax * 1.2 / 100.0).ceil() * 100.0).max(500.0);
    let bw = plot.width() / 24.0;
    let small = FontId::proportional(12.0);
    for kk in [2000u16, 3000, 4000, 5000, 6000] {
        let y = ky(kk as f32);
        p.line_segment([pos2(plot.left(), y), pos2(plot.right(), y)], Stroke::new(1.0_f32, LINE()));
        p.text(pos2(plot.left() - 8.0, y), Align2::RIGHT_CENTER, format!("{kk} K"), small.clone(), MUTED());
    }
    p.text(pos2(plot.right() + 8.0, plot.top()), Align2::LEFT_CENTER, format!("{} lx", lux_top as u32), small.clone(), MUTED());
    p.text(pos2(plot.right() + 8.0, plot.bottom()), Align2::LEFT_CENTER, "0 lx", small.clone(), MUTED());
    if let Some(s) = sel {
        let x0 = plot.left() + s as f32 * bw;
        p.rect_filled(egui::Rect::from_min_max(pos2(x0, plot.top()), pos2(x0 + bw, plot.bottom())), 4.0, CARD_HI());
    }
    if curve[0].0 == EMPTY {
        p.text(plot.center(), Align2::CENTER_CENTER, "Keine Kurve gespeichert", FontId::proportional(16.0), MUTED());
    } else {
        let mut pts = Vec::new();
        for (h, &(k, l)) in curve.iter().enumerate() {
            let x0 = plot.left() + h as f32 * bw;
            if l != EMPTY {
                let hgt = (l as f32 / lux_top).min(1.0) * plot.height();
                let br = egui::Rect::from_min_max(pos2(x0 + 3.0, plot.bottom() - hgt.max(2.0)), pos2(x0 + bw - 3.0, plot.bottom()));
                p.rect_filled(br, 3.0, graphics::kelvin_color(k as u32));
            }
            if k != EMPTY {
                pts.push(pos2(x0 + bw / 2.0, ky(k as f32)));
            }
        }
        p.add(egui::Shape::line(pts.clone(), Stroke::new(2.0_f32, TEXT())));
        for q in &pts {
            p.circle_filled(*q, 3.0, TEXT());
        }
    }
    p.line_segment([plot.left_bottom(), plot.right_bottom()], Stroke::new(1.0_f32, MUTED()));
    for h in (0..24).step_by(3) {
        p.text(pos2(plot.left() + h as f32 * bw + bw / 2.0, plot.bottom() + 6.0), Align2::CENTER_TOP, format!("{h}"), small.clone(), MUTED());
    }
    if sel.is_some() && resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            if pos.x >= plot.left() && pos.x <= plot.right() {
                return Some((((pos.x - plot.left()) / bw) as usize).min(23));
            }
        }
    }
    None
}

impl Pages for FunctionPages {
    fn cards(&self, tab: Tab, c: &PageCtx) -> Vec<Card> {
        if tab != Tab::Functions {
            return Vec::new();
        }
        let d = c.data;
        let card = |icon, title: &str, lines: Vec<String>, key: &str| Card { icon, title: title.to_string(), lines, key: key.to_string() };
        match c.model.kind {
            Kind::Master230 => {
                let id = d.u8(UC_NETWORK_ID);
                let on = d.bit(UC_FUNC1, F1_WIRELESS_SLAVE);
                vec![card(
                    Icon::Link,
                    "Master - Sekundär-Melder",
                    vec![format!("Drahtlose Kommunikation {}", if on { "EIN" } else { "AUS" }), format!("Kommunikations-ID: {}", if id == 0 { "Aus".to_string() } else { id.to_string() })],
                    "fn:comm",
                )]
            }
            Kind::DaliComfort => {
                let llm = d.llm();
                let tw = d.tw_available();
                if !d.zones_mode() || (llm && !tw) {
                    let why = if !d.zones_mode() { "Nur verfügbar, wenn Zonen eingerichtet sind" } else { "Im LLM-Modus nicht verfügbar" };
                    return vec![card(Icon::Info, "Keine Funktionen", vec![why.into()], "fn:none")];
                }
                let mut v = Vec::new();
                if !llm {
                    let lines = match d.wl_function {
                        1 => vec!["Wird in der Falttürkonfiguration verwendet".into()],
                        2 => vec![format!("{} Melder hinzugefügt", adjacent_members(d).len()), format!("Lichtstärke: {}%", d.wl_param)],
                        _ => vec!["Nicht eingerichtet".into()],
                    };
                    v.push(card(Icon::Radar, "Angrenzende Bereiche", lines, "fn:adjacent"));
                    let n = if d.wl_function == 1 { folding_doors_count(&d.wl_ids) } else { 0 };
                    let mut lines = vec![match (d.wl_function, n) {
                        (2, _) => "Wird in angrenzenden Bereichen verwendet".to_string(),
                        (_, 0) => "Nicht eingerichtet".to_string(),
                        (_, 1) => "1 Falttür".to_string(),
                        (_, n) => format!("{n} Falttüren"),
                    }];
                    if let Some(i) = door_input(d) {
                        lines.push(format!("230V-Eingang: T{}", i + 1));
                    }
                    v.push(card(Icon::Link, "Falttüren", lines, "fn:doors"));
                }
                if tw {
                    let used = d.tw_presets.iter().filter(|p| !preset_empty(p.0)).count();
                    v.push(card(Icon::Palette, "Tunable White / HCL", vec![format!("HCL: {}", if d.hcl_on { "EIN" } else { "AUS" }), format!("{used} von 4 Voreinstellungen")], "fn:tw"));
                }
                if !llm {
                    let mut lines = vec![format!(
                        "Anwesenheit {} % · {}",
                        d.z8(1, Z_PRESENCE_LVL),
                        widgets::fmt_secs(d.z16(1, Z_T_PRESENCE) as u32)
                    )];
                    if !night_assigned(d) {
                        lines.push("Kein Taster mit Nachtmodus".into());
                    }
                    v.push(card(Icon::Moon, "Nachtmodus", lines, "fn:night"));
                    let n = scenes_in_use(&d.devices).len();
                    let line = if d.devices.is_empty() {
                        "Leuchten noch nicht abgefragt".to_string()
                    } else if n == 0 {
                        "Keine Lichtszene".to_string()
                    } else {
                        format!("{n} von 16 Lichtszenen")
                    };
                    v.push(card(Icon::Scenes, "Lichtszenen", vec![line], "fn:scenes"));
                }
                v
            }
            _ => Vec::new(),
        }
    }

    fn open(&mut self, key: &str, c: &mut PageCtx) {
        let p = match key {
            "fn:none" => Page::Hidden,
            "fn:night" => Page::Night,
            "fn:scenes" => Page::Scenes,
            "fn:tw" => Page::Tw,
            "fn:adjacent" => Page::Adjacent,
            "fn:doors" => Page::Doors,
            "fn:comm" => Page::Comm,
            _ => return,
        };
        self.stack.clear();
        self.ask = None;
        self.scan_tried = false;
        self.push(p, c);
    }

    fn is_open(&self) -> bool {
        !self.stack.is_empty()
    }

    fn ui(&mut self, ui: &mut egui::Ui, c: &mut PageCtx) {
        self.handle_done(c);
        self.tick_flash(ui, c);
        let Some(page) = self.top() else { return };
        let (title, intro) = self.title(page);
        match widgets::page_header(ui, &c.model.list_label(), &title, intro) {
            HeaderAction::Back => {
                self.back(c);
                return;
            }
            HeaderAction::Close => {
                *c.close = true;
                self.stack.clear();
                self.ask = None;
                return;
            }
            HeaderAction::None => {}
        }
        widgets::toast(ui, c.toast);
        widgets::busy_bar(ui, c.busy);
        let reserve = if self.ask.is_some() { 150.0 } else { 80.0 };
        let h = (ui.available_height() - reserve).max(160.0);
        egui::ScrollArea::vertical().id_salt(("fn-scroll", format!("{page:?}"))).auto_shrink([false, false]).max_height(h).show(ui, |ui| {
            self.body(ui, c, page);
        });
        ui.add_space(10.0);
        // the body may have navigated away
        if self.top() == Some(page) {
            self.footer(ui, c, page);
        }
    }

    fn reset(&mut self) {
        *self = FunctionPages::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev(sa: u8, zone: u8, s0: u8, s1: u8) -> BusDevice {
        let mut scenes = [255u8; 16];
        scenes[0] = s0;
        scenes[1] = s1;
        BusDevice { sa, zone: Some(zone), muz: false, dtype: 6, dtype1: 255, scenes }
    }

    #[test]
    fn scene_grouping() {
        let devs = vec![dev(0, 1, 254, 255), dev(1, 1, 128, 255), dev(2, 2, 254, 10), dev(3, 2, 255, 255)];
        assert_eq!(scenes_in_use(&devs), vec![0, 1]);
        assert_eq!(first_free_scene(&devs), Some(2));
        let g = scene_groups(&devs, 0);
        assert_eq!(g, vec![(254, vec![0, 2]), (128, vec![1])]);
        assert_eq!(scene_groups(&devs, 1), vec![(10, vec![2])]);
        assert!(scene_groups(&devs, 5).is_empty());
        // unchanged group keeps its level, removed device gets 255
        let groups = vec![Group { pct: level_to_pct(128), orig: Some((level_to_pct(128), 128)), devs: vec![1] }, Group { pct: 100, orig: None, devs: vec![3] }];
        assert_eq!(scene_levels(&groups, &[0, 1, 2]), vec![(0, 255), (1, 128), (2, 255), (3, 254)]);
    }

    #[test]
    fn levels() {
        assert_eq!(pct_to_level(100), 254);
        assert_eq!(pct_to_level(50), 127);
        assert_eq!(pct_to_level(0), 0);
        assert_eq!(level_to_pct(254), 100);
        assert_eq!(level_to_pct(128), 50);
    }

    #[test]
    fn kelvin_and_lux_steps() {
        assert_eq!(kelvin_step(4000, true, 2700), 4100);
        assert_eq!(kelvin_step(6500, true, 2700), 6500);
        assert_eq!(kelvin_step(2700, false, 2700), 2700);
        assert_eq!(kelvin_step(2700, false, 1800), 2600);
        assert_eq!(kelvin_step(1800, false, 1800), 1800);
        assert_eq!(kelvin_step(65535, false, 1800), 6400);
        assert_eq!(kelvin_step(4050, false, 1800), 4000);
        assert_eq!(lux_step(20, true), 50);
        assert_eq!(lux_step(50, true), 100);
        assert_eq!(lux_step(100, true), 200);
        assert_eq!(lux_step(1900, true), 2000);
        assert_eq!(lux_step(2000, true), 2000);
        assert_eq!(lux_step(65535, true), 2000);
        assert_eq!(lux_step(200, false), 100);
        assert_eq!(lux_step(100, false), 50);
        assert_eq!(lux_step(50, false), 20);
        assert_eq!(lux_step(20, false), 20);
        assert_eq!(lux_step(150, false), 100);
    }

    #[test]
    fn folding_doors() {
        let mut ids = [254u8; 16];
        assert_eq!(folding_doors_count(&ids), 0);
        ids[0] = 5;
        ids[1] = 9;
        ids[8] = 0;
        assert_eq!(folding_doors_count(&ids), 0); // an entry 0
        ids[8] = 0x10;
        assert_eq!(folding_doors_count(&ids), 1);
        ids[2] = 11;
        assert_eq!(folding_doors_count(&ids), 0); // 3 rooms need 2 doors
        ids[9] = 0x21;
        assert_eq!(folding_doors_count(&ids), 2);
    }

    #[test]
    fn door_and_adjacent_writes() {
        let mut d = demo_data(Kind::DaliComfort, 1, 234, true);
        d.set_wired_pb(3, Pb { cfg: 2, f1: FN_FDOOR_OPEN, ..Default::default() });
        door_assign(&mut d, 1);
        assert_eq!(d.wired_pb(1), Pb { cfg: 31, f1: 9, f2: 10, p1: 0, p2: 0 });
        assert_eq!(d.wired_pb(3), Pb::default());
        assert_eq!(door_input(&d), Some(1));
        d.wl_function = 1;
        d.set_u8(UC_NETWORK_ID, 7);
        door_remove(&mut d);
        assert_eq!((d.wl_function, d.u8(UC_NETWORK_ID), door_input(&d)), (0, 0, None));

        adjacent_apply(&mut d, &[3, 4], 60, 12345);
        assert_eq!(d.wl_function, 2);
        assert_eq!(&d.wl_ids[..3], &[3, 4, 254]);
        assert_eq!(d.wl_param, 60);
        assert!(d.bit(UC_FUNC1, F1_WIRELESS_LINK));
        let own = d.u8(UC_NETWORK_ID);
        assert!((1..254).contains(&own) && own != 3 && own != 4);
        assert_eq!(adjacent_members(&d), vec![3, 4]);
        adjacent_apply(&mut d, &[], 60, 1);
        assert_eq!(d.wl_function, 0);
        assert!(!d.bit(UC_FUNC1, F1_WIRELESS_LINK));
        for s in 0..300 {
            let id = random_free_id(&[1, 2, 3], s);
            assert!((4..254).contains(&id));
        }
    }

    #[test]
    fn assignments() {
        let mut d = demo_data(Kind::DaliComfort, 1, 234, true);
        assert!(night_assigned(&d));
        assert!(!tw_preset_assigned(&d));
        d.set_wired_pb(2, Pb::default());
        assert!(!night_assigned(&d));
        d.set_wired_pb(2, Pb { cfg: 2, f1: FN_TW1 + 2, ..Default::default() });
        assert!(tw_preset_assigned(&d));
        assert_eq!(auto_payload(&d)[4], PB_ALL_ZONES | 2 | 4 | 8 | 16 | 32);
        assert_eq!(auto_payload(&d).len(), 9);
    }
}
