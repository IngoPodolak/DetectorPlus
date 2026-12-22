// Screens of one Universal RC detector: Bedienung, Schnellkonfiguration /
// Installation, Konfiguration and the tool pages (Status, Lux-Messung,
// Lux auf Arbeitsfläche, Light tuning, Zonen, EnOcean, Technologie, Modus).
// The panel only produces actions; IrTool sends them through the adapter.

use crate::graphics::{self, Icon};
use crate::protocol::Step;
use crate::theme::*;
use crate::urc::*;
use crate::widgets::{self, card, combo, info, section};
use eframe::egui::{self, RichText, Sense, Stroke, vec2};
use std::collections::HashMap;

pub enum Act {
    Send(String, Vec<Step>),
    Ambient(bool),
    ReadCal,
    WriteCal(u16),
    Import(u8, serde_json::Value),
}

pub struct Env {
    pub connected: bool,
    pub queued: usize,
    pub ambient: Option<u16>,
    pub cal: Option<u16>,
    pub now: f64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Control,
    Install,
    Config,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sub {
    Status,
    LuxMeasure,
    LuxAtDesk,
    Daylight,
    Zones(bool),
    EnOcean,
    Tech,
    Modes,
}

enum Hold {
    Press,
    Tick,
    Release(bool),
}

pub struct UrcPanel {
    pub ty: u8,
    caps: Caps,
    pub tab: Tab,
    sub: Option<Sub>,
    std: StdSettings,
    dali: DaliSettings,
    zone: u8,
    scenes: bool,
    situation: Option<Situation>,
    lamp: Option<Lamp>,
    status_idx: usize,
    daylight_zone: u8,
    named: Vec<serde_json::Value>,
    cfg_name: String,
    load_idx: usize,
    holds: HashMap<String, (f64, f64, bool)>,
    multizone: bool,
    enocean_until: Option<f64>,
    cal_pct: i32,
    cal_loaded: bool,
    persist: bool,
    pub acts: Vec<Act>,
    msg: Option<(String, bool)>,
    /// zone wizard: 0 prepare, 1 addressing (only when assigning anew),
    /// 2 assign / step through, 3 taken over. The detector never answers
    /// (infrared is one-way), so the app cannot know how many luminaires
    /// there are or when the last one was reached.
    wiz_step: u8,
    /// own count of the luminaire that is lit now (1 = first)
    wiz_lamp: u32,
    /// what each luminaire got ("Zone 1", "HLK", "unverändert" …), own notes only
    wiz_log: Vec<String>,
    /// time of the last assignment, for the short confirmation flash
    wiz_flash: f64,
}

fn pref_file(ty: u8) -> std::path::PathBuf {
    store_dir().join(format!("produkt_{ty}.json"))
}
fn named_file() -> std::path::PathBuf {
    store_dir().join("konfigurationen.json")
}

impl UrcPanel {
    pub fn new(ty: u8, persist: bool) -> Self {
        let caps = caps(ty);
        let std = StdSettings::defaults(&caps);
        let mut p = UrcPanel {
            ty,
            caps,
            tab: Tab::Control,
            sub: None,
            std,
            dali: DaliSettings::default(),
            zone: 0,
            scenes: false,
            situation: None,
            lamp: None,
            status_idx: 0,
            daylight_zone: 1,
            named: Vec::new(),
            cfg_name: String::new(),
            load_idx: 0,
            holds: HashMap::new(),
            multizone: false,
            enocean_until: None,
            cal_pct: 0,
            cal_loaded: false,
            persist,
            acts: Vec::new(),
            msg: None,
            wiz_step: 0,
            wiz_lamp: 0,
            wiz_log: Vec::new(),
            wiz_flash: -10.0,
        };
        if persist {
            if let Some(v) = std::fs::read_to_string(pref_file(ty)).ok().and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok()) {
                p.apply_json(&v);
            }
            p.named = std::fs::read_to_string(named_file()).ok().and_then(|s| serde_json::from_str::<Vec<serde_json::Value>>(&s).ok()).unwrap_or_default();
        }
        p
    }

    fn is_dali_cfg(&self) -> bool {
        self.caps.family.servodan()
    }

    pub fn to_json(&self, name: &str) -> serde_json::Value {
        if self.is_dali_cfg() { dali_to_json(self.ty, name, &self.dali) } else { std_to_json(self.ty, name, &self.std) }
    }

    pub fn apply_json(&mut self, v: &serde_json::Value) {
        if self.is_dali_cfg() {
            self.dali = dali_from_json(v);
        } else {
            self.std = std_from_json(v, &self.caps);
        }
    }

    fn save_pref(&self) {
        if !self.persist {
            return;
        }
        let _ = std::fs::create_dir_all(store_dir());
        let _ = std::fs::write(pref_file(self.ty), self.to_json("Aktuell").to_string());
    }

    fn save_named(&self) {
        if !self.persist {
            return;
        }
        let _ = std::fs::create_dir_all(store_dir());
        let _ = std::fs::write(named_file(), serde_json::Value::Array(self.named.clone()).to_string());
    }

    /// Adds an imported/saved configuration with a unique name.
    pub fn add_named(&mut self, mut v: serde_json::Value) -> String {
        let names: Vec<String> = self.named.iter().filter_map(|n| n["Name"].as_str().map(String::from)).collect();
        let name = unique_name(&names, v["Name"].as_str().unwrap_or("Konfiguration"));
        v["Name"] = serde_json::Value::String(name.clone());
        self.named.push(v);
        self.save_named();
        name
    }

    fn my_named(&self) -> Vec<(usize, String)> {
        self.named.iter().enumerate().filter(|(_, v)| v["ProductType"].as_u64() == Some(self.ty as u64)).map(|(i, v)| (i, v["Name"].as_str().unwrap_or("?").to_string())).collect()
    }

    /// Start option for pictures: the zone wizard at step `step` with a few
    /// luminaires already assigned.
    pub fn demo_wizard(&mut self, step: u8) {
        self.wiz_step = step;
        let change = matches!(self.sub, Some(Sub::Zones(true)));
        let log: &[&str] = match (step, change) {
            (1, _) => &[],
            (_, true) => &["unverändert", "unverändert", "Zone 2"],
            _ => &["Zone 1", "Zone 1", "Zone 2", "Zone 2", "Zone 3"],
        };
        self.wiz_log = log.iter().map(|s| s.to_string()).collect();
        self.wiz_lamp = self.wiz_log.len() as u32 + 1;
    }

    pub fn open(&mut self, tab: Tab, sub: Option<Sub>) {
        self.tab = tab;
        self.set_sub(sub);
    }

    /// One step back inside the detector; false when on the main tabs.
    pub fn back(&mut self) -> bool {
        if self.scenes {
            self.scenes = false;
            return true;
        }
        if self.sub.is_some() {
            self.set_sub(None);
            return true;
        }
        self.save_pref();
        false
    }

    pub fn leave(&mut self) {
        self.set_sub(None);
        self.save_pref();
    }

    fn send(&mut self, label: impl Into<String>, steps: Vec<Step>) {
        if !steps.is_empty() {
            self.acts.push(Act::Send(label.into(), steps));
        }
    }

    fn cmd(&mut self, c: Cmd, zone: u8) {
        let label = if zone > 0 { format!("{} (Zone {zone})", c.label()) } else { c.label() };
        self.send(label, command_steps(self.ty, c, zone));
    }

    fn cmds(&mut self, label: &str, list: &[(Cmd, u8)]) {
        self.send(label, commands_steps(self.ty, list));
    }

    fn set_sub(&mut self, new: Option<Sub>) {
        if self.sub == new {
            return;
        }
        match self.sub {
            Some(Sub::LuxMeasure) | Some(Sub::LuxAtDesk) | Some(Sub::Daylight) => self.acts.push(Act::Ambient(false)),
            Some(Sub::EnOcean) => {
                self.enocean_until = None;
                self.cmd(Cmd::Lock, 0);
            }
            // leaving the zone wizard while the detector is still assigning:
            // end the assignment so the detector leaves that mode
            Some(Sub::Zones(_)) if matches!(self.wiz_step, 1 | 2) => {
                self.cmd(Cmd::AssignZonesFinish, 0);
                self.msg = Some(("Zonenzuordnung beendet.".into(), true));
            }
            _ => {}
        }
        if matches!(new, Some(Sub::Zones(_))) {
            // the wizard starts with the preparation; "Start" begins the assignment
            self.wiz_step = 0;
            self.wiz_lamp = 0;
            self.wiz_log.clear();
        }
        match new {
            Some(Sub::LuxMeasure) => {
                self.cal_loaded = false;
                self.acts.push(Act::ReadCal);
                self.acts.push(Act::Ambient(true));
            }
            Some(Sub::LuxAtDesk) | Some(Sub::Daylight) => self.acts.push(Act::Ambient(true)),
            Some(Sub::EnOcean) => self.cmd(Cmd::Lock, 0),
            Some(Sub::Status) => self.status_idx = 0,
            _ => {}
        }
        self.sub = new;
    }

    // ───────────────────────── widgets ─────────────────────────

    fn tile_w(ui: &egui::Ui) -> f32 {
        let w = ui.available_width();
        if compact(ui) { ((w - ui.spacing().item_spacing.x) / 2.0 - 1.0).max(110.0) } else { 210.0_f32.min(w) }
    }

    fn tile(ui: &mut egui::Ui, label: &str, enabled: bool) -> bool {
        let w = Self::tile_w(ui);
        ui.add_enabled(enabled, egui::Button::new(RichText::new(label).size(16.5)).fill(CARD()).stroke(Stroke::new(1.0_f32, LINE())).corner_radius(12.0).min_size(vec2(w, 56.0))).clicked()
    }

    fn hold(&mut self, ui: &mut egui::Ui, key: &str, label: &str, now: f64) -> Option<Hold> {
        let w = Self::tile_w(ui);
        let resp = ui.add(egui::Button::new(RichText::new(label).size(16.5)).fill(CARD()).stroke(Stroke::new(1.0_f32, LINE())).corner_radius(12.0).min_size(vec2(w, 56.0)).sense(Sense::click_and_drag()));
        let down = resp.is_pointer_button_down_on();
        let r = match (down, self.holds.get_mut(key)) {
            (true, None) => {
                self.holds.insert(key.to_string(), (now, now, false));
                Some(Hold::Press)
            }
            (true, Some(h)) => {
                if now - h.1 >= HOLD_REPEAT_MS as f64 / 1000.0 {
                    h.1 = now;
                    h.2 = true;
                    Some(Hold::Tick)
                } else {
                    None
                }
            }
            (false, Some(_)) => self.holds.remove(key).map(|h| Hold::Release(h.2)),
            _ => None,
        };
        if down {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        }
        resp.on_hover_text("Tippen oder gedrückt halten");
        r
    }

    fn live_lux(env: &Env) -> (String, bool) {
        match env.ambient {
            Some(v) => (format!("{v} lx"), true),
            None if !env.connected => (format!("{} lx", (380.0 + 40.0 * (env.now / 3.0).sin()) as i32), false),
            None => ("–".into(), true),
        }
    }

    fn lux_header(ui: &mut egui::Ui, env: &Env) {
        let (v, real) = Self::live_lux(env);
        card(ui, |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
                graphics::line_icon(ui.painter(), r.center(), Icon::Sun, AMBER_TEXT());
                ui.vertical(|ui| {
                    ui.label(RichText::new("Beleuchtungsstärke").color(MUTED()));
                    ui.label(title(v, 30.0));
                    if !real {
                        ui.label(RichText::new("Demo-Wert – kein Adapter verbunden").small().color(MUTED()));
                    }
                });
            });
        });
    }

    // ───────────────────────── main ─────────────────────────

    pub fn ui(&mut self, ui: &mut egui::Ui, env: &Env) {
        let p = product(self.ty);
        let phone = compact(ui);
        if let Some(sub) = self.sub {
            ui.horizontal(|ui| {
                let (r, resp) = ui.allocate_exact_size(vec2(36.0, 40.0), Sense::click());
                graphics::chevron(ui.painter(), r.center(), if resp.hovered() { MUTED() } else { TEXT() }, true);
                if resp.on_hover_text("Zurück").clicked() {
                    self.set_sub(None);
                }
                ui.label(RichText::new(format!("{} · {}", p.name, p.art)).color(widgets::LIGHT_GREY()));
            });
            if let Some(s) = self.sub {
                let _ = sub;
                self.sub_ui(ui, s, env);
            }
            return;
        }
        // header
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(if phone { 44.0 } else { 64.0 }, if phone { 44.0 } else { 64.0 }), Sense::hover());
            let col = egui::Color32::from_rgb((p.color >> 16) as u8, (p.color >> 8) as u8, p.color as u8);
            ui.painter().circle_filled(r.center(), r.width() / 2.0, col.gamma_multiply(0.15));
            graphics::detector_icon(ui.painter(), r.center(), r.width() * 0.32, col, true);
            ui.vertical(|ui| {
                ui.label(title(p.name, title_size(ui, 26.0)));
                ui.label(RichText::new(format!("Art.-Nr. {} · {} · {}", p.art, p.group.label(), self.caps.proto.name())).color(MUTED()));
            });
        });
        ui.add_space(8.0);
        // tabs
        let install_label = if self.caps.family == Family::Standard { "Schnellkonfiguration" } else { "Installation" };
        ui.horizontal_wrapped(|ui| {
            for (t, l) in [(Tab::Control, "Bedienung"), (Tab::Install, install_label), (Tab::Config, "Konfiguration")] {
                let on = self.tab == t;
                let b = egui::Button::new(RichText::new(l).size(if phone { 15.0 } else { 17.0 }).color(if on { ON_AMBER } else { TEXT() })).fill(if on { AMBER } else { CARD_HI() }).corner_radius(20.0).min_size(vec2(if phone { 0.0 } else { 150.0 }, 38.0));
                if ui.add(b).clicked() && !on {
                    self.save_pref();
                    self.tab = t;
                }
            }
        });
        ui.add_space(8.0);
        widgets::toast(ui, &self.msg);
        match self.tab {
            Tab::Control => self.control_ui(ui, env),
            Tab::Install => self.install_ui(ui, env),
            Tab::Config => self.config_ui(ui, env),
        }
    }

    // ───────────────────────── Bedienung ─────────────────────────

    fn control_ui(&mut self, ui: &mut egui::Ui, env: &Env) {
        let f = self.caps.family;
        if !f.is_dali() {
            card(ui, |ui| {
                ui.label(RichText::new("Richte den Adapter auf den Melder und tippe auf einen Befehl.").color(MUTED()));
                ui.add_space(6.0);
                let list = [Cmd::Auto, Cmd::On, Cmd::Off, Cmd::Test, Cmd::VacationalMode, Cmd::TestOn, Cmd::TestOff, Cmd::PushShort, Cmd::PushLong, Cmd::LightOnOffCh1, Cmd::LightOnOffCh2, Cmd::IndicationOnOff];
                let mut pick = None;
                ui.horizontal_wrapped(|ui| {
                    for c in list {
                        if self.caps.has(c) && Self::tile(ui, &c.label(), true) {
                            pick = Some(c);
                        }
                    }
                });
                if let Some(c) = pick {
                    self.cmd(c, 0);
                }
            });
            info(ui, "„6 h ein/aus“ übersteuert den Melder für 6 Stunden, „Automatik“ kehrt zum normalen Betrieb zurück.");
            return;
        }
        if f == Family::DaliBroadcast {
            card(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for c in [Cmd::LightOnOffAll, Cmd::Test, Cmd::ModeAuto, Cmd::ModeSemiAuto] {
                        if Self::tile(ui, &c.label(), true) {
                            self.cmd(c, 0);
                        }
                    }
                    for (k, c) in [("bdm", Cmd::DimMinusAll), ("bdp", Cmd::DimPlusAll)] {
                        self.dim_button(ui, k, c, 0, env.now, env.queued);
                    }
                });
            });
            return;
        }
        // DALI zones pager
        let zones = if f == Family::DaliComfort { 4 } else { 3 };
        ui.horizontal_wrapped(|ui| {
            for z in 0..=zones {
                let on = self.zone == z;
                let l = if z == 0 { "Alle Zonen".to_string() } else { format!("Zone {z}") };
                if ui.add(egui::Button::new(RichText::new(l).color(if on { ON_AMBER } else { TEXT() })).fill(if on { AMBER } else { CARD() }).stroke(Stroke::new(1.0_f32, if on { AMBER } else { LINE() })).corner_radius(18.0).min_size(vec2(0.0, 34.0))).clicked() {
                    self.zone = z;
                    self.scenes = false;
                }
            }
        });
        ui.add_space(6.0);
        let z = self.zone;
        card(ui, |ui| {
            ui.label(RichText::new(if z == 0 { "Alle Zonen".to_string() } else { format!("Zone {z}") }).size(19.0).family(bold()));
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if z == 0 {
                    self.dim_button(ui, "dm0", Cmd::DimMinusAll, 0, env.now, env.queued);
                    self.dim_button(ui, "dp0", Cmd::DimPlusAll, 0, env.now, env.queued);
                    if self.caps.has(Cmd::RecallScene(1)) && Self::tile(ui, "Szenen", true) {
                        self.scenes = !self.scenes;
                    }
                    for c in [Cmd::LightOnOffAll, Cmd::Test, Cmd::TestExchange, Cmd::Auto] {
                        if self.caps.has(c) && Self::tile(ui, &c.label(), true) {
                            self.cmd(c, 0);
                        }
                    }
                } else {
                    self.dim_button(ui, &format!("dm{z}"), Cmd::DimMinus, z, env.now, env.queued);
                    self.dim_button(ui, &format!("dp{z}"), Cmd::DimPlus, z, env.now, env.queued);
                    if Self::tile(ui, "Ein/Aus", true) {
                        self.cmd(Cmd::LightOnOff, z);
                    }
                }
            });
        });
        if self.scenes && z == 0 {
            card(ui, |ui| {
                ui.label(RichText::new("Szenen – abrufen oder speichern").size(19.0).family(bold()));
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    for n in 1..=4 {
                        if Self::tile(ui, &format!("Szene {n}"), true) {
                            self.cmd(Cmd::RecallScene(n), 0);
                        }
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    for n in 1..=4 {
                        if Self::tile(ui, &format!("Speichern {n}"), true) {
                            self.cmd(Cmd::SaveScene(n), 0);
                        }
                    }
                });
                info(ui, "Stelle die Leuchten wie gewünscht ein und speichere sie dann als Szene.");
            });
        }
        info(ui, "Dimmen: tippen für einen Schritt, gedrückt halten dimmt jede Sekunde weiter.");
    }

    fn dim_button(&mut self, ui: &mut egui::Ui, key: &str, c: Cmd, zone: u8, now: f64, queued: usize) {
        match self.hold(ui, key, &c.label(), now) {
            Some(Hold::Tick) if queued == 0 => self.cmd(c, zone),
            Some(Hold::Release(false)) => self.cmd(c, zone),
            _ => {}
        }
    }

    // ───────────────────────── Schnellkonfiguration / Installation ─────────────────────────

    fn install_ui(&mut self, ui: &mut egui::Ui, env: &Env) {
        match self.caps.family {
            Family::Standard => {
                section(ui, "Situation");
                let mut sit = self.situation;
                let opts: Vec<(Option<Situation>, String)> = Situation::ALL.iter().map(|s| (Some(*s), s.label().to_string())).collect();
                widgets::option_list(ui, &mut sit, &opts);
                self.situation = sit;
                section(ui, "Leuchtmittel");
                let mut lamp = self.lamp;
                let opts: Vec<(Option<Lamp>, String)> = Lamp::ALL.iter().map(|s| (Some(*s), s.label().to_string())).collect();
                widgets::option_list(ui, &mut lamp, &opts);
                self.lamp = lamp;
                if let (Some(s), Some(l)) = (self.situation, self.lamp) {
                    let mut preview = self.std.clone();
                    apply_preset(self.ty, &mut preview, s, l);
                    card(ui, |ui| {
                        ui.label(RichText::new("Wird eingestellt").strong());
                        let mut t = vec![format!("Nachlaufzeit {}", preview.time1.label())];
                        if let Some(lx) = preview.lux1 {
                            t.push(format!("Luxwert {}", lx.label()));
                        }
                        if let (Some(se), false) = (preview.sens, self.caps.sens.is_empty()) {
                            t.push(format!("Empfindlichkeit {}", se.label()));
                        }
                        if self.caps.has(Cmd::TechNext) {
                            if let Some(te) = preview.tech {
                                t.push(format!("Technologie {}", te.title()));
                            }
                        }
                        if let Some(m) = preview.mode.filter(|_| self.caps.has(Cmd::ModeAuto) || self.caps.has(Cmd::ModeCorridor)) {
                            t.push(format!("Modus {}", m.label()));
                        }
                        ui.label(RichText::new(t.join(" · ")).color(MUTED()));
                    });
                }
                let ready = self.situation.is_some() && self.lamp.is_some();
                if widgets::done_button(ui, "Senden", ready) {
                    if let (Some(s), Some(l)) = (self.situation, self.lamp) {
                        apply_preset(self.ty, &mut self.std, s, l);
                        self.save_pref();
                        let st = self.std.clone();
                        self.send("Schnellkonfiguration", std_config_steps(self.ty, &st));
                    }
                }
                ui.add_space(8.0);
                if widgets::nav_card(ui, Icon::Sun, "Lux-Messung", &["Umgebungslicht mit dem Adapter messen und Lichtsensor kalibrieren".into()]) {
                    self.set_sub(Some(Sub::LuxMeasure));
                }
            }
            Family::DaliBroadcast => {
                card(ui, |ui| {
                    ui.label(RichText::new("Luxwert direkt am Melder anpassen").size(19.0).family(bold()));
                    info(ui, "Gedrückt halten: Melder wird entsperrt und der Luxwert verändert; beim Loslassen wird er gespeichert und gesperrt.");
                    ui.horizontal_wrapped(|ui| self.broadcast_lux(ui, env.now));
                });
                if widgets::nav_card(ui, Icon::Sun, "Lux-Messung", &["Umgebungslicht mit dem Adapter messen".into()]) {
                    self.set_sub(Some(Sub::LuxMeasure));
                }
            }
            Family::DaliBasic | Family::DaliComfort => {
                let comfort = self.caps.family == Family::DaliComfort;
                let items: Vec<(Icon, &str, String, Sub)> = vec![
                    (Icon::Info, "Status prüfen", "Der Melder zeigt den gewählten Zustand mit seiner LED an".into(), Sub::Status),
                    (Icon::Scenes, "Zonen erstellen", "Assistent: Schritt für Schritt jede Leuchte einer Zone zuordnen".into(), Sub::Zones(false)),
                    (Icon::Sliders, "Zonen ändern", "Assistent: bestehende Zuordnung Leuchte für Leuchte ändern".into(), Sub::Zones(true)),
                    (Icon::Link, "EnOcean anlernen", "Funktaster einer Zone zuordnen".into(), Sub::EnOcean),
                    (Icon::Sun, "Lux-Messung", "Umgebungslicht mit dem Adapter messen".into(), Sub::LuxMeasure),
                ];
                for (ic, t, l, s) in items {
                    if widgets::nav_card(ui, ic, t, &[l]) {
                        self.set_sub(Some(s));
                    }
                    ui.add_space(6.0);
                }
                card(ui, |ui| {
                    ui.label(RichText::new("Weitere Befehle").size(19.0).family(bold()));
                    ui.horizontal_wrapped(|ui| {
                        for c in [Cmd::BurnInOn, Cmd::BurnInOff] {
                            if Self::tile(ui, &c.label(), true) {
                                self.cmd(c, 0);
                            }
                        }
                        if comfort && Self::tile(ui, "Lux kalibrieren", true) {
                            self.cmd(Cmd::CalibrateLux, 0);
                        }
                        if ui.add(egui::Button::new(RichText::new("Werkseinstellungen").size(16.5).color(CORAL)).fill(CARD()).stroke(Stroke::new(1.0_f32, LINE())).corner_radius(12.0).min_size(vec2(Self::tile_w(ui), 56.0))).clicked() {
                            self.cmd(Cmd::FactoryReset, 0);
                        }
                    });
                    info(ui, "Einbrennen: neue Leuchtstofflampen laufen 100 Stunden ungedimmt.");
                });
            }
            Family::Duo => {
                if widgets::nav_card(ui, Icon::Info, "Status prüfen", &["Luxwert und Nachlaufzeit pro Kanal per LED anzeigen".into()]) {
                    self.set_sub(Some(Sub::Status));
                }
                ui.add_space(6.0);
                card(ui, |ui| {
                    ui.label(RichText::new("Befehle").size(19.0).family(bold()));
                    ui.horizontal_wrapped(|ui| {
                        for c in [Cmd::PushLong, Cmd::IndicationOnOff] {
                            if Self::tile(ui, &c.label(), true) {
                                self.cmd(c, 0);
                            }
                        }
                        if ui.add(egui::Button::new(RichText::new("Werkseinstellungen").size(16.5).color(CORAL)).fill(CARD()).stroke(Stroke::new(1.0_f32, LINE())).corner_radius(12.0).min_size(vec2(Self::tile_w(ui), 56.0))).clicked() {
                            self.cmd(Cmd::FactoryReset, 0);
                        }
                    });
                });
                if widgets::nav_card(ui, Icon::Sun, "Lux-Messung", &["Umgebungslicht mit dem Adapter messen".into()]) {
                    self.set_sub(Some(Sub::LuxMeasure));
                }
            }
        }
    }

    fn broadcast_lux(&mut self, ui: &mut egui::Ui, now: f64) {
        for (k, c, l) in [("blm", Cmd::DimMinusAll, "Lux −"), ("blp", Cmd::DimPlusAll, "Lux +")] {
            match self.hold(ui, k, l, now) {
                Some(Hold::Press) => self.cmds(l, &[(Cmd::Unlock, 0), (c, 0)]),
                Some(Hold::Release(_)) => {
                    let mut s = command_steps(self.ty, c, 0);
                    s.extend(crate::urc::command_steps(self.ty, Cmd::Lock, 0));
                    self.send(format!("{l} speichern"), s);
                }
                _ => {}
            }
        }
    }

    // ───────────────────────── Konfiguration ─────────────────────────

    fn config_ui(&mut self, ui: &mut egui::Ui, env: &Env) {
        match self.caps.family {
            Family::DaliBasic | Family::DaliComfort => self.dali_config(ui),
            _ => self.std_config(ui, env),
        }
        ui.add_space(8.0);
        if widgets::done_button(ui, "Senden", true) {
            self.save_pref();
            let steps = if self.is_dali_cfg() { dali_config_steps(self.ty, &self.dali) } else { std_config_steps(self.ty, &self.std) };
            self.send("Konfiguration senden", steps);
        }
        ui.add_space(8.0);
        self.files_card(ui);
    }

    fn std_config(&mut self, ui: &mut egui::Ui, env: &Env) {
        let c = &self.caps;
        let ty = self.ty;
        let st = &mut self.std;
        let mut open = None;
        card(ui, |ui| {
            ui.label(RichText::new("Melder").size(19.0).family(bold()));
            if !c.sens.is_empty() {
                let mut s = st.sens.unwrap_or(Sens::Max);
                combo(ui, ("u_sens", ty), "Empfindlichkeit", &mut s, &c.sens, |x| x.label());
                st.sens = Some(s);
            }
            for ch in 1..=c.channels {
                let sfx = if c.channels > 1 { format!(" Kanal {ch}") } else { String::new() };
                if !c.lux.is_empty() {
                    let cur = if ch == 1 { &mut st.lux1 } else { &mut st.lux2 };
                    let mut l = cur.unwrap_or(*c.lux.last().unwrap_or(&Lux::Lx(2000)));
                    combo(ui, ("u_lux", ty, ch), &format!("Luxwert{sfx}"), &mut l, &c.lux, |x| x.label());
                    *cur = Some(l);
                }
                if ch == 1 {
                    combo(ui, ("u_time", ty, ch), &format!("Nachlaufzeit{sfx}"), &mut st.time1, &c.time, |x| x.label());
                } else {
                    let mut t = st.time2.unwrap_or(Time::Min(2));
                    combo(ui, ("u_time", ty, ch), &format!("Nachlaufzeit{sfx}"), &mut t, &c.time, |x| x.label());
                    st.time2 = Some(t);
                }
            }
            if !c.standby.is_empty() {
                let mut t = st.standby.unwrap_or(pick(&c.standby, &[Time::Off, Time::Min(5)]));
                combo(ui, ("u_sb", ty), "Standby", &mut t, &c.standby, |x| x.label());
                st.standby = Some(t);
            }
            let modes: Vec<Option<Mode>> = [(Cmd::ModeAuto, Mode::Auto), (Cmd::ModeSemiAuto, Mode::SemiAuto), (Cmd::ModeCorridor, Mode::Corridor)].iter().filter(|(k, _)| c.has(*k)).map(|(_, m)| Some(*m)).collect();
            if !modes.is_empty() {
                let mut opts = vec![None];
                opts.extend(modes);
                combo(ui, ("u_mode", ty), "Modus", &mut st.mode, &opts, |m| m.map(|m| m.label().to_string()).unwrap_or("Nicht ändern".into()));
            }
            let onoff = |v: Option<bool>| match v {
                None => "Nicht ändern".to_string(),
                Some(true) => "Ein".into(),
                Some(false) => "Aus".into(),
            };
            let tri = [None, Some(true), Some(false)];
            if c.has(Cmd::PetOn) {
                combo(ui, ("u_pet", ty), "Kleintier-Unterdrückung", &mut st.pet, &tri, onoff);
            }
            if c.has(Cmd::IndicationOn) {
                combo(ui, ("u_led", ty), "Erkennungs-LED", &mut st.led, &tri, onoff);
            }
        });
        if c.has(Cmd::TechNext) {
            let t = st.tech.unwrap_or(Tech::Pir);
            if widgets::nav_card(ui, Icon::Radar, "Technologie", &[t.title().to_string(), t.text().to_string()]) {
                open = Some(Sub::Tech);
            }
            ui.add_space(6.0);
        }
        if c.has(Cmd::ModeCorridor) {
            let m = st.mode.map(|m| m.label()).unwrap_or("Nicht ändern");
            if widgets::nav_card(ui, Icon::Walk, "Modus", &[m.to_string()]) {
                open = Some(Sub::Modes);
            }
            ui.add_space(6.0);
        }
        if c.family == Family::Standard {
            card(ui, |ui| {
                ui.label(RichText::new("Weitere Einstellungen").size(19.0).family(bold()));
                combo(ui, ("u_eco", ty), "Eco-Einstellung", &mut st.eco, &[None, Some(true), Some(false)], |v| match v {
                    None => "Nicht ändern".to_string(),
                    Some(true) => "Aktivieren".into(),
                    Some(false) => "Deaktivieren".into(),
                });
                combo(ui, ("u_ext", ty), "Externe Taster", &mut st.ext_on_only, &[None, Some(true), Some(false)], |v| match v {
                    None => "Nicht ändern".to_string(),
                    Some(true) => "Nur ein".into(),
                    Some(false) => "Ein/Aus".into(),
                });
                info(ui, "Diese beiden Werte werden nur in der Konfiguration gespeichert.");
            });
        }
        if c.family == Family::DaliBroadcast {
            card(ui, |ui| {
                ui.label(RichText::new("Luxwert am Melder anpassen").size(19.0).family(bold()));
                ui.horizontal_wrapped(|ui| self.broadcast_lux(ui, env.now));
            });
        }
        if let Some(s) = open {
            self.set_sub(Some(s));
        }
    }

    fn dali_config(&mut self, ui: &mut egui::Ui) {
        let comfort = self.caps.family == Family::DaliComfort;
        let ty = self.ty;
        let c = &self.caps;
        let d = &mut self.dali;
        let mut open = None;
        card(ui, |ui| {
            ui.label(RichText::new("Generell").size(19.0).family(bold()));
            if comfort {
                combo(ui, ("d_fn", ty), "Funktion", &mut d.function, &[Mode::Room, Mode::Corridor], |m| if m == Mode::Room { "Raum".into() } else { "Korridor-Steuerung".into() });
                combo(ui, ("d_rel", ty), "Relais", &mut d.relay, &[Relay::Light, Relay::Hvac, Relay::CutOff], |r| r.label().into());
                combo(ui, ("d_st", ty), "Erfassung", &mut d.sectors, &[false, true], |s| if s { "Sektoren".into() } else { "Einfach".into() });
            }
            if comfort && d.sectors {
                for (i, n) in ["Sektor A", "Sektor B", "Sektor C"].iter().enumerate() {
                    combo(ui, ("d_s", ty, i), n, &mut d.sens[i + 1], &c.sens, |x| x.label());
                }
            } else {
                combo(ui, ("d_s", ty, 9), "Empfindlichkeit", &mut d.sens[0], &c.sens, |x| x.label());
            }
        });
        card(ui, |ui| {
            ui.label(RichText::new("Tageslichtgruppe").size(19.0).family(bold()));
            if comfort {
                combo(ui, ("d_dlc", ty), "Tageslichtregelung", &mut d.dlc_active, &[true, false], |b| if b { "aktiv".into() } else { "inaktiv".into() });
                combo(ui, ("d_z3", ty), "DLC-Zonen", &mut d.zones3, &[false, true], |b| if b { "1 + 2 + 3".into() } else { "1 + 2".into() });
            }
            combo(ui, ("d_gm", ty), "Modus", &mut d.group_semi, &[false, true], |b| if b { "Semi-Auto".into() } else { "Auto".into() });
            combo(ui, ("d_min", ty), "Min. Beleuchtung", &mut d.min_illum, &[true, false], |b| if b { "Ein".into() } else { "Aus".into() });
            combo(ui, ("d_lux", ty), "Luxwert", &mut d.lux, &c.lux, |x| x.label());
            combo(ui, ("d_luxm", ty), "Luxwert max.", &mut d.lux_max, &c.lux, |x| x.label());
        });
        if comfort {
            card(ui, |ui| {
                ui.label(RichText::new("Sekundäre Zonen").size(19.0).family(bold()));
                combo(ui, ("d_zs3", ty), "Zone 3", &mut d.zone3_semi, &[false, true], |b| if b { "Semi-Auto".into() } else { "Auto".into() });
                combo(ui, ("d_zs4", ty), "Zone 4", &mut d.zone4_semi, &[false, true], |b| if b { "Semi-Auto".into() } else { "Auto".into() });
            });
        }
        card(ui, |ui| {
            ui.label(RichText::new("Timer").size(19.0).family(bold()));
            combo(ui, ("d_tl", ty), "Licht", &mut d.light, &c.time, |x| x.label());
            if comfort {
                combo(ui, ("d_th", ty), "HLK", &mut d.hvac, &c.time, |x| x.label());
                combo(ui, ("d_tc", ty), "Cut-Off", &mut d.cutoff, &c.time, |x| x.label());
            }
            combo(ui, ("d_ts", ty), "Standby", &mut d.standby, &c.standby, |x| x.label());
            if comfort {
                ui.add_space(6.0);
                widgets::check_row(ui, &mut d.r11, "R11-Funktionen aktivieren", true);
                info(ui, "Nur für Melder ab Version R11: Standby- und Nachtpegel sowie Tageslichtregelung werden zusätzlich gesendet.");
                if d.r11 {
                    for (l, v) in [("Standby %", &mut d.standby_pct), ("Nacht anwesend %", &mut d.night_presence), ("Nacht abwesend %", &mut d.night_absence)] {
                        ui.horizontal(|ui| {
                            widgets::form_label(ui, l);
                            ui.add(egui::Slider::new(v, 0..=100).step_by(5.0).suffix(" %"));
                        });
                    }
                    widgets::check_row(ui, &mut d.night_absence_standby_timer, "Standby-Timer in der Nacht abwesend", true);
                }
            }
        });
        let lz = d.lux_zone;
        if widgets::nav_card(ui, Icon::Sun, "Lux auf Arbeitsfläche", &[if lz.iter().all(|v| *v == 0) { "Noch keine Messwerte".to_string() } else { lz.iter().enumerate().map(|(i, v)| format!("Zone {}: {v} lx", i + 1)).collect::<Vec<_>>().join(" · ") }]) {
            open = Some(Sub::LuxAtDesk);
        }
        ui.add_space(6.0);
        if widgets::nav_card(ui, Icon::Curve, "Light tuning", &["Standby-Pegel und Feineinstellung der Beleuchtung pro Zone".into()]) {
            open = Some(Sub::Daylight);
        }
        if let Some(s) = open {
            self.set_sub(Some(s));
        }
    }

    fn files_card(&mut self, ui: &mut egui::Ui) {
        let mine = self.my_named();
        let mut load: Option<usize> = None;
        let mut save = false;
        let mut export = false;
        let mut import = false;
        card(ui, |ui| {
            ui.label(RichText::new("Konfigurationen").size(19.0).family(bold()));
            ui.horizontal_wrapped(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.cfg_name).hint_text("Name").desired_width(if compact(ui) { 160.0 } else { 240.0 }));
                if ui.add_enabled(!self.cfg_name.trim().is_empty(), egui::Button::new("Speichern")).clicked() {
                    save = true;
                }
            });
            ui.horizontal_wrapped(|ui| {
                let mut opts: Vec<usize> = vec![usize::MAX];
                opts.extend(mine.iter().map(|(i, _)| *i));
                if !opts.contains(&self.load_idx) {
                    self.load_idx = usize::MAX;
                }
                let names = mine.clone();
                let fmt = move |i: usize| if i == usize::MAX { "Standard".to_string() } else { names.iter().find(|(k, _)| *k == i).map(|(_, n)| n.clone()).unwrap_or_default() };
                egui::ComboBox::from_id_salt(("u_load", self.ty)).width(if compact(ui) { 160.0 } else { 240.0 }).selected_text(fmt(self.load_idx)).show_ui(ui, |ui| {
                    for o in &opts {
                        ui.selectable_value(&mut self.load_idx, *o, fmt(*o));
                    }
                });
                if ui.button("Laden").clicked() {
                    load = Some(self.load_idx);
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button("Als Datei exportieren (.brg)").clicked() {
                    export = true;
                }
                if ui.button("Datei importieren").clicked() {
                    import = true;
                }
            });
            info(ui, "Eine exportierte Datei kann auf einem anderen Gerät importiert und an denselben Melder-Typ gesendet werden.");
        });
        if save {
            let name = self.cfg_name.trim().to_string();
            let v = self.to_json(&name);
            let n = self.add_named(v);
            self.msg = Some((format!("Gespeichert als „{n}“."), true));
        }
        if let Some(i) = load {
            if i == usize::MAX {
                self.std = StdSettings::defaults(&self.caps);
                self.dali = DaliSettings::default();
                self.msg = Some(("Standard-Einstellungen geladen.".into(), true));
            } else if let Some(v) = self.named.get(i).cloned() {
                self.apply_json(&v);
                self.msg = Some((format!("„{}“ geladen.", v["Name"].as_str().unwrap_or("")), true));
            }
        }
        if export {
            let name = if self.cfg_name.trim().is_empty() { "Konfiguration".to_string() } else { self.cfg_name.trim().to_string() };
            let v = self.to_json(&name);
            if let Some(path) = crate::files::save("profile.brg", "Melder-Konfiguration", &["brg"]) {
                match std::fs::write(&path, serde_json::to_string_pretty(&v).unwrap_or_default()) {
                    Ok(()) => self.msg = Some((format!("Exportiert: {}", path.display()), true)),
                    Err(e) => self.msg = Some((format!("Export fehlgeschlagen: {e}"), false)),
                }
            }
        }
        if import {
            if let Some(path) = crate::files::pick(None, "Melder-Konfiguration", &["brg", "json"]) {
                match std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok()) {
                    Some(v) if v["ProductType"].as_u64().is_some_and(|t| PRODUCTS.iter().any(|p| p.ty as u64 == t)) => {
                        let t = v["ProductType"].as_u64().unwrap_or(0) as u8;
                        if t == self.ty {
                            self.apply_json(&v);
                            let n = self.add_named(v);
                            self.msg = Some((format!("{}: {n}", product(t).name), true));
                        } else {
                            self.acts.push(Act::Import(t, v));
                        }
                    }
                    _ => self.msg = Some(("Die Datei ist keine gültige Melder-Konfiguration.".into(), false)),
                }
            }
        }
    }

    pub fn set_msg(&mut self, m: String) {
        self.msg = Some((m, true));
    }

    // ───────────────────────── tool pages ─────────────────────────

    fn sub_ui(&mut self, ui: &mut egui::Ui, s: Sub, env: &Env) {
        let t = match s {
            Sub::Status => "Status prüfen",
            Sub::LuxMeasure => "Lux-Messung",
            Sub::LuxAtDesk => "Lux auf Arbeitsfläche",
            Sub::Daylight => "Light tuning",
            Sub::Zones(false) => "Zonen erstellen",
            Sub::Zones(true) => "Zonen ändern",
            Sub::EnOcean => "EnOcean anlernen",
            Sub::Tech => "Technologie",
            Sub::Modes => "Modus",
        };
        ui.label(title(t, title_size(ui, 28.0)));
        ui.add_space(8.0);
        match s {
            Sub::Status => self.status_ui(ui),
            Sub::LuxMeasure => self.lux_measure_ui(ui, env),
            Sub::LuxAtDesk => self.lux_desk_ui(ui, env),
            Sub::Daylight => self.daylight_ui(ui, env),
            Sub::Zones(change) => self.zones_ui(ui, change, env),
            Sub::EnOcean => self.enocean_ui(ui, env),
            Sub::Tech => self.tech_ui(ui),
            Sub::Modes => self.modes_ui(ui),
        }
    }

    fn status_ui(&mut self, ui: &mut egui::Ui) {
        info(ui, "Status auswählen und Senden drücken. Der Melder gibt den Zustand mit Blinken der LED aus.");
        ui.add_space(6.0);
        let entries = status_entries(self.caps.family);
        if entries.is_empty() {
            return;
        }
        self.status_idx = self.status_idx.min(entries.len() - 1);
        let opts: Vec<usize> = (0..entries.len()).collect();
        let labels: Vec<String> = entries.iter().map(|e| e.label.to_string()).collect();
        combo(ui, ("u_status", self.ty), "Auswahl", &mut self.status_idx, &opts, |i| labels[i].clone());
        let e = &entries[self.status_idx];
        card(ui, |ui| {
            ui.label(RichText::new("Antwort").size(19.0).family(bold()));
            ui.label(RichText::new(e.legend).size(16.0));
        });
        let (c, z, l) = (e.cmd, e.zone, e.label);
        if widgets::done_button(ui, "Senden", true) {
            self.send(format!("Status: {l}"), command_steps(self.ty, c, z));
        }
    }

    fn lux_measure_ui(&mut self, ui: &mut egui::Ui, env: &Env) {
        Self::lux_header(ui, env);
        if !self.cal_loaded {
            if let Some(raw) = env.cal {
                self.cal_pct = cal_from_raw(raw);
                self.cal_loaded = true;
            }
        }
        card(ui, |ui| {
            ui.label(RichText::new("Kalibration Lichtsensor des Adapters").size(19.0).family(bold()));
            info(ui, "Weicht der Messwert von einem Referenz-Luxmeter ab, kann er hier um bis zu ±30 % korrigiert werden.");
            ui.horizontal(|ui| {
                widgets::form_label(ui, "Korrektur");
                let r = ui.add(egui::Slider::new(&mut self.cal_pct, -30..=30).suffix(" %"));
                if r.drag_stopped() || (r.changed() && !r.dragged()) {
                    self.acts.push(Act::WriteCal(cal_to_raw(self.cal_pct)));
                }
            });
            if !env.connected {
                ui.label(RichText::new("Ohne Adapter wird die Korrektur nicht gespeichert.").small().color(MUTED()));
            }
        });
    }

    fn lux_desk_ui(&mut self, ui: &mut egui::Ui, env: &Env) {
        Self::lux_header(ui, env);
        info(ui, "Die Lichtregelung wird anhand der Messwerte auf den Arbeitsflächen eingestellt. Lege den Adapter auf die Arbeitsfläche und tippe auf die Zone, oder gib den Wert ein.");
        ui.add_space(6.0);
        let live: u16 = Self::live_lux(env).0.trim_end_matches(" lx").parse().unwrap_or(0);
        card(ui, |ui| {
            for i in 0..3 {
                ui.horizontal(|ui| {
                    let w = if compact(ui) { 170.0 } else { 260.0 };
                    if ui.add(egui::Button::new(RichText::new(format!("Arbeitsfläche Zone {}", i + 1)).size(16.0)).fill(CARD_HI()).corner_radius(12.0).min_size(vec2(w, 44.0))).on_hover_text("Aktuellen Messwert übernehmen").clicked() {
                        self.dali.lux_zone[i] = live;
                    }
                    ui.add(egui::DragValue::new(&mut self.dali.lux_zone[i]).range(0..=65535).suffix(" lx"));
                });
                ui.add_space(4.0);
            }
            if ui.button("Zurücksetzen").clicked() {
                self.dali.lux_zone = [0; 3];
            }
        });
        let any = self.dali.lux_zone.iter().any(|v| *v > 0);
        if widgets::done_button(ui, "Senden", any) {
            self.save_pref();
            self.send("Lux auf Arbeitsfläche", lux_at_desk_steps(self.dali.lux_zone));
        }
    }

    fn daylight_ui(&mut self, ui: &mut egui::Ui, env: &Env) {
        let comfort = self.caps.family == Family::DaliComfort;
        Self::lux_header(ui, env);
        card(ui, |ui| {
            ui.label(RichText::new("Standby-Pegel").size(19.0).family(bold()));
            ui.label("1. Entsperren (grüne LED leuchtet, Programmiermodus)");
            ui.label("2. Standby-Pegel mit + / − einstellen");
            ui.label("3. Sperren (grüne LED aus, Betriebsmodus)");
            if comfort {
                info(ui, "Im Korridor-Betrieb wird mit „Nachtpegel“ der Pegel für die Nacht gespeichert.");
            }
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if comfort && Self::tile(ui, "Kalibration", true) {
                    self.cmd(Cmd::CalibrateLux, 0);
                }
                if Self::tile(ui, "Entsperren", true) {
                    self.cmd(Cmd::StandbyStart, 0);
                }
                if Self::tile(ui, "Sperren", true) {
                    self.cmd(Cmd::StandbyStop, 0);
                }
                if comfort && Self::tile(ui, "Nachtpegel", true) {
                    self.cmd(Cmd::NightLevel, 0);
                }
                for (k, l, tap, hold) in [("sbm", "Standby −", Cmd::StandbyMinus, Cmd::StandbyMinusHold), ("sbp", "Standby +", Cmd::StandbyPlus, Cmd::StandbyPlusHold)] {
                    match self.hold(ui, k, l, env.now) {
                        Some(Hold::Tick) if env.queued == 0 => self.cmd(hold, 0),
                        Some(Hold::Release(false)) => self.cmd(tap, 0),
                        _ => {}
                    }
                }
            });
        });
        let zones = if self.dali.zones3 { 3 } else { 2 };
        self.daylight_zone = self.daylight_zone.clamp(1, zones);
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for z in 1..=zones {
                    if ui.selectable_label(self.daylight_zone == z, format!("Zone {z}")).clicked() {
                        self.daylight_zone = z;
                    }
                }
            });
            let z = self.daylight_zone;
            ui.label(RichText::new(format!("Feineinstellung Beleuchtung Zone {z}")).size(19.0).family(bold()));
            ui.horizontal_wrapped(|ui| {
                for (k, l, tap, hold, rel) in [("lm", "Lux −", Cmd::LuxMinus, Cmd::LuxMinusHold, Cmd::LuxMinusReleased), ("lp", "Lux +", Cmd::LuxPlus, Cmd::LuxPlusHold, Cmd::LuxPlusReleased)] {
                    match self.hold(ui, &format!("{k}{z}"), l, env.now) {
                        Some(Hold::Tick) if env.queued == 0 => self.cmd(hold, z),
                        Some(Hold::Release(true)) => self.cmd(rel, z),
                        Some(Hold::Release(false)) => self.cmds(l, &[(tap, z), (rel, z)]),
                        _ => {}
                    }
                }
            });
        });
    }

    /// Zone wizard. Infrared only goes one way: the detector never says how
    /// many luminaires there are or when the last one was reached. So the
    /// wizard just lets you go on luminaire after luminaire until you tap
    /// "Fertig". Only "Start" puts the detector into the assignment mode.
    fn zones_ui(&mut self, ui: &mut egui::Ui, change: bool, env: &Env) {
        // assigning anew: prepare → addresses → assign → taken over;
        // changing: prepare → step through → taken over (no new addresses)
        let (names, cur): (&[&str], u8) = if change {
            (&["Vorbereiten", "Durchgehen", "Übernommen"], match self.wiz_step {
                0 => 0,
                1 | 2 => 1,
                _ => 3,
            })
        } else {
            (&["Vorbereiten", "Adressieren", "Zuordnen", "Übernommen"], if self.wiz_step >= 3 { 4 } else { self.wiz_step })
        };
        Self::wizard_bar(ui, names, cur, env.now);
        ui.add_space(10.0);
        match self.wiz_step {
            0 => self.wiz_prepare(ui, change, env),
            1 => self.wiz_addressing(ui, env),
            2 => self.wiz_assign(ui, change, env),
            _ => self.wiz_done(ui, change, env),
        }
    }

    /// The steps as circles on a line: done = amber with a tick,
    /// current = amber ring that breathes, coming = grey.
    fn wizard_bar(ui: &mut egui::Ui, names: &[&str], cur: u8, now: f64) {
        let n = names.len();
        let w = ui.available_width().min(560.0);
        let (r, _) = ui.allocate_exact_size(vec2(w, 58.0), Sense::hover());
        let p = ui.painter();
        // inset so the labels under the outer circles stay inside
        let inset = if n > 3 { 42.0 } else { 46.0 };
        let font = if w / n as f32 > 105.0 { 14.0 } else { 12.5 };
        let last = (n - 1) as f32;
        let xs: Vec<f32> = (0..n).map(|i| r.left() + inset + (w - 2.0 * inset) * i as f32 / last).collect();
        let y = r.top() + 16.0;
        // line, the done part filled smoothly
        let fill = ui.ctx().animate_value_with_time(egui::Id::new("wiz_bar_fill"), (cur as f32).min(last), 0.35);
        p.line_segment([egui::pos2(xs[0], y), egui::pos2(xs[n - 1], y)], Stroke::new(3.0_f32, LINE()));
        p.line_segment([egui::pos2(xs[0], y), egui::pos2(xs[0] + (xs[n - 1] - xs[0]) * fill / last, y)], Stroke::new(3.0_f32, AMBER));
        for (i, x) in xs.iter().enumerate() {
            let c = egui::pos2(*x, y);
            let i = i as u8;
            if i < cur {
                p.circle_filled(c, 13.0, AMBER);
                p.line(vec![c + vec2(-5.0, 0.0), c + vec2(-1.5, 4.0), c + vec2(5.5, -4.0)], Stroke::new(2.2_f32, ON_AMBER));
            } else if i == cur {
                let breathe = ((now * 2.4).sin() as f32 * 0.5 + 0.5) * 4.0;
                p.circle_filled(c, 13.0 + breathe, AMBER.gamma_multiply(0.25));
                p.circle_filled(c, 13.0, AMBER);
                p.text(c, egui::Align2::CENTER_CENTER, (i + 1).to_string(), egui::FontId::new(14.0, bold()), ON_AMBER);
            } else {
                p.circle_filled(c, 13.0, CARD());
                p.circle_stroke(c, 13.0, Stroke::new(1.5_f32, LINE()));
                p.text(c, egui::Align2::CENTER_CENTER, (i + 1).to_string(), egui::FontId::proportional(14.0), MUTED());
            }
            let col = if i <= cur { TEXT() } else { MUTED() };
            p.text(egui::pos2(*x, y + 26.0), egui::Align2::CENTER_CENTER, names[i as usize], egui::FontId::proportional(font), col);
        }
    }

    fn wiz_prepare(&mut self, ui: &mut egui::Ui, change: bool, env: &Env) {
        card(ui, |ui| {
            ui.label(RichText::new("Bevor du startest").size(19.0).family(bold()));
            ui.add_space(4.0);
            let tick = |ui: &mut egui::Ui, ok: bool, text: &str| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(24.0, 22.0), Sense::hover());
                    let c = r.center();
                    if ok {
                        ui.painter().circle_filled(c, 9.0, GREEN);
                        ui.painter().line(vec![c + vec2(-4.0, 0.0), c + vec2(-1.0, 3.0), c + vec2(4.0, -3.0)], Stroke::new(1.8_f32, egui::Color32::WHITE));
                    } else {
                        ui.painter().circle_stroke(c, 9.0, Stroke::new(1.5_f32, AMBER_TEXT()));
                        ui.painter().text(c, egui::Align2::CENTER_CENTER, "!", egui::FontId::new(12.0, bold()), AMBER_TEXT());
                    }
                    ui.add(egui::Label::new(RichText::new(text).size(16.0)).wrap());
                });
            };
            tick(ui, env.connected, if env.connected { "BLE-IR-Adapter ist verbunden." } else { "Kein Adapter verbunden – die Befehle werden nur angezeigt." });
            tick(ui, true, "Alle Leuchten sind montiert, am DALI-Bus angeschlossen und mit Strom versorgt.");
            tick(ui, true, "Du stehst im Raum, richtest den Adapter auf den Melder und siehst alle Leuchten.");
            if change {
                tick(ui, true, "Die bisherige Zuordnung bleibt erhalten. Du gehst die Leuchten nacheinander durch und änderst nur die, die du möchtest.");
            } else {
                tick(ui, true, "Plane die Zonen vorher, z. B. Zone 1 = Fensterseite, Zone 2 = Raummitte, Zone 3 = Flurseite.");
            }
            tick(ui, false, "Der Melder gibt keine Rückmeldung (Infrarot geht nur in eine Richtung). Wie viele Leuchten es sind und wann alle durch sind, siehst nur du im Raum.");
        });
        card(ui, |ui| {
            ui.label(RichText::new("Optionen").size(19.0).family(bold()));
            widgets::check_row(ui, &mut self.multizone, "Tageslichtzonen zusätzlich als Multizone verwenden", true);
        });
        ui.add_space(4.0);
        info(ui, if change {
            "Mit „Start“ leuchtet die erste Leuchte. Mit „Nächste Leuchte“ gehst du weiter, ohne etwas zu ändern. Bei der richtigen wählst du die neue Zone und tippst auf „Fertig“."
        } else {
            "Mit „Start“ bekommen die Leuchten zuerst eine Adresse – dabei gehen sie nacheinander aus. Danach leuchtet eine Leuchte, du wählst ihre Zone, dann leuchtet die nächste."
        });
        if widgets::done_button(ui, "Start", true) {
            self.cmd(if change { Cmd::ChangeZonesStart } else { Cmd::AssignZonesStart }, 0);
            self.wiz_step = if change { 2 } else { 1 };
            self.wiz_lamp = 1;
            self.wiz_log.clear();
            self.wiz_flash = env.now;
        }
    }

    /// The detector gives every luminaire an address; they go off one after
    /// another. When one lights up again, the assignment can begin.
    fn wiz_addressing(&mut self, ui: &mut egui::Ui, env: &Env) {
        card(ui, |ui| {
            ui.label(RichText::new("Leuchten bekommen eine Adresse").size(19.0).family(bold()));
            ui.add(egui::Label::new(RichText::new("Die Leuchten gehen jetzt nacheinander aus. Warte, bis alle aus sind und eine Leuchte wieder leuchtet.").size(15.5)).wrap());
            ui.add_space(6.0);
            // a row of bulbs going off one after another, then one lights up
            let count = 6usize;
            let w = ui.available_width().min(420.0);
            let (r, _) = ui.allocate_exact_size(vec2(w, 54.0), Sense::hover());
            let cycle = count as f64 + 3.0;
            let t = ((env.now - self.wiz_flash) * 1.6).rem_euclid(cycle);
            let gap = w / count as f32;
            for i in 0..count {
                let c = egui::pos2(r.left() + gap * (i as f32 + 0.5), r.center().y);
                let on = if t < count as f64 + 1.0 { (i as f64) >= t - 1.0 } else { i == 0 };
                if on {
                    ui.painter().circle_filled(c, 19.0, AMBER.gamma_multiply(0.22));
                }
                graphics::bulb(ui.painter(), c, 12.0, on);
            }
            ui.ctx().request_repaint();
        });
        info(ui, "Der Melder meldet nicht, wann er fertig ist – du erkennst es daran, dass eine einzelne Leuchte aufleuchtet.");
        if widgets::done_button(ui, "Eine Leuchte leuchtet – weiter", true) {
            self.wiz_step = 2;
            self.wiz_flash = -10.0;
        }
    }

    fn wiz_assign(&mut self, ui: &mut egui::Ui, change: bool, env: &Env) {
        let comfort = self.caps.family == Family::DaliComfort;
        let n = self.wiz_lamp;
        // the lit luminaire, glowing softly
        card(ui, |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
                let glow = (env.now * 2.0).sin() as f32 * 0.5 + 0.5;
                ui.painter().circle_filled(r.center(), 24.0 + 6.0 * glow, AMBER.gamma_multiply(0.15 + 0.15 * glow));
                graphics::bulb(ui.painter(), r.center(), 16.0, true);
                ui.vertical(|ui| {
                    ui.label(RichText::new(format!("{n}. Leuchte leuchtet")).size(21.0).family(bold()));
                    let text = if change {
                        "Ist das die Leuchte, die du ändern willst? Dann wähle unten ihre neue Zone. Sonst tippe auf „Nächste Leuchte“."
                    } else {
                        "Schau, welche Leuchte leuchtet, und tippe unten auf ihre Zone. Danach leuchtet die nächste."
                    };
                    ui.add(egui::Label::new(RichText::new(text).size(15.5)).wrap());
                });
            });
            // short confirmation after each tap
            let since = env.now - self.wiz_flash;
            if since < 1.6 {
                if let Some(last) = self.wiz_log.last() {
                    let a = (1.0 - since / 1.6).clamp(0.0, 1.0) as f32;
                    ui.label(RichText::new(format!("✔ Leuchte {} → {last}", self.wiz_log.len())).size(15.0).color(GREEN.gamma_multiply(a)));
                }
            }
        });
        let mut pick: Option<(Cmd, u8, String)> = None;
        if change {
            // stepping through without changing is the main action here
            card(ui, |ui| {
                ui.label(RichText::new("Nicht die richtige Leuchte?").size(17.0).strong());
                if Self::tile(ui, "Nächste Leuchte  ›", true) {
                    self.cmd(Cmd::AssignNext, 0);
                    self.wiz_log.push("unverändert".into());
                    self.wiz_lamp += 1;
                    self.wiz_flash = env.now;
                }
            });
        }
        card(ui, |ui| {
            let head = match (change, self.multizone) {
                (true, true) => "Neue Tageslichtzone (Multizone)",
                (true, false) => "Neue Tageslichtzone",
                (false, true) => "Tageslichtzone (Multizone)",
                (false, false) => "Tageslichtzone",
            };
            ui.label(RichText::new(head).size(19.0).family(bold()));
            ui.horizontal_wrapped(|ui| {
                for z in 1..=3u8 {
                    if Self::tile(ui, &format!("Zone {z}"), true) {
                        pick = Some((if self.multizone { Cmd::AssignZoneMulti } else { Cmd::AssignZone }, z, format!("Zone {z}")));
                    }
                }
            });
            if comfort {
                ui.add_space(4.0);
                ui.label(RichText::new("Sekundäre Zone (ein/aus)").size(17.0).strong());
                ui.horizontal_wrapped(|ui| {
                    for z in [3u8, 4] {
                        if Self::tile(ui, &format!("Sek. Zone {z}"), true) {
                            pick = Some((Cmd::AssignZone, z, format!("Sekundäre Zone {z}")));
                        }
                    }
                });
                ui.label(RichText::new("DALI-Relaismodul").size(17.0).strong());
                ui.horizontal_wrapped(|ui| {
                    if Self::tile(ui, "HLK", true) {
                        pick = Some((Cmd::AssignHlk, 0, "HLK".into()));
                    }
                    if Self::tile(ui, "Cut-Off", true) {
                        pick = Some((Cmd::AssignCutOff, 0, "Cut-Off".into()));
                    }
                });
            }
        });
        if let Some((c, z, label)) = pick {
            self.cmd(c, z);
            self.wiz_log.push(label);
            self.wiz_lamp += 1;
            self.wiz_flash = env.now;
        }
        if !self.wiz_log.is_empty() {
            card(ui, |ui| {
                ui.label(RichText::new(if change { "Bisher durchgegangen" } else { "Bisher zugeordnet" }).size(17.0).strong());
                ui.label(RichText::new("Deine eigene Notiz – der Melder meldet nichts zurück.").size(13.5).color(MUTED()));
                ui.horizontal_wrapped(|ui| {
                    for (k, z) in self.wiz_log.iter().enumerate() {
                        egui::Frame::new().fill(CARD_HI()).corner_radius(10.0).inner_margin(egui::Margin::symmetric(8, 3)).show(ui, |ui| {
                            ui.label(RichText::new(format!("L{} → {z}", k + 1)).size(13.5));
                        });
                    }
                });
            });
        }
        info(ui, if change {
            "Das geht immer weiter von Leuchte zu Leuchte. Hast du die gewünschten Leuchten geändert, tippe auf „Fertig“ – damit wird es übernommen."
        } else {
            "Das geht immer weiter von Leuchte zu Leuchte – der Melder sagt nicht, wann alle durch sind. Hast du alle Leuchten zugeordnet, tippe auf „Fertig“ – damit wird es übernommen."
        });
        if widgets::done_button(ui, "Fertig", true) {
            self.cmd(Cmd::AssignZonesFinish, 0);
            self.wiz_step = 3;
            self.wiz_flash = env.now;
            self.save_pref();
        }
    }

    fn wiz_done(&mut self, ui: &mut egui::Ui, change: bool, env: &Env) {
        card(ui, |ui| {
            ui.vertical_centered(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(72.0, 72.0), Sense::hover());
                // the tick draws itself once
                let t = ((env.now - self.wiz_flash) / 0.5).clamp(0.0, 1.0) as f32;
                let c = r.center();
                ui.painter().circle_filled(c, 30.0, GREEN.gamma_multiply(0.15 + 0.85 * t));
                let pts = [c + vec2(-13.0, 0.0), c + vec2(-4.0, 9.0), c + vec2(14.0, -9.0)];
                let first = (t * 2.0).min(1.0);
                ui.painter().line_segment([pts[0], pts[0] + (pts[1] - pts[0]) * first], Stroke::new(4.0_f32, egui::Color32::WHITE));
                if t > 0.5 {
                    let second = (t - 0.5) * 2.0;
                    ui.painter().line_segment([pts[1], pts[1] + (pts[2] - pts[1]) * second], Stroke::new(4.0_f32, egui::Color32::WHITE));
                }
                ui.label(RichText::new("Übernommen").size(21.0).family(bold()));
                let text = if change {
                    "Der Befehl „Fertig“ wurde gesendet: Der Melder übernimmt die neuen Zonen und verlässt den Änderungsmodus."
                } else {
                    "Der Befehl „Fertig“ wurde gesendet: Der Melder übernimmt die Zonen und verlässt den Zuordnungsmodus."
                };
                ui.add(egui::Label::new(RichText::new(text).size(15.5).color(MUTED())).wrap());
            });
        });
        if widgets::done_button(ui, "Zurück zur Übersicht", true) {
            self.wiz_step = 0;
            self.set_sub(None);
        }
    }

    fn enocean_ui(&mut self, ui: &mut egui::Ui, env: &Env) {
        info(ui, "Zone wählen, dann innerhalb von 10 Sekunden den EnOcean-Taster drücken. 1× grüne LED = Taster angelernt · 1× rote LED = Taster gelöscht.");
        ui.add_space(6.0);
        let waiting = self.enocean_until.map(|u| u - env.now);
        if let Some(left) = waiting {
            if left <= 0.0 {
                self.set_sub(None);
                return;
            }
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new(format!("Jetzt den Taster drücken … noch {} s", left.ceil() as i32)).size(18.0));
                });
            });
        }
        let comfort = self.caps.family == Family::DaliComfort;
        let free = waiting.is_none();
        let mut pick: Option<(Cmd, &str)> = None;
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if Self::tile(ui, "Tageslichtzonen 1 2 (3)", free) {
                    pick = Some((Cmd::DayLightZone, "Tageslichtzonen"));
                }
                if comfort {
                    if Self::tile(ui, "Zone 3", free) {
                        pick = Some((Cmd::SecZone3, "Zone 3"));
                    }
                    if Self::tile(ui, "Zone 4", free) {
                        pick = Some((Cmd::SecZone4, "Zone 4"));
                    }
                }
            });
        });
        if let Some((c, l)) = pick {
            self.cmds(&format!("EnOcean anlernen: {l}"), &[(Cmd::RfLearn, 0), (c, 0)]);
            self.enocean_until = Some(env.now + ENOCEAN_WINDOW_S as f64);
        }
        if widgets::done_button(ui, "Beenden", true) {
            self.set_sub(None);
        }
    }

    fn tech_ui(&mut self, ui: &mut egui::Ui) {
        info(ui, "Wähle, mit welcher Sensortechnik der Melder schaltet. Gesendet wird mit „Senden“ in der Konfiguration.");
        ui.add_space(6.0);
        let cur = self.std.tech.unwrap_or(Tech::Pir);
        for t in Tech::ALL {
            let w = ui.available_width();
            let (r, resp) = ui.allocate_exact_size(vec2(w, 64.0), Sense::click());
            let p = ui.painter();
            let on = cur == t;
            p.rect_filled(r, 12.0, if resp.hovered() { CARD_HOVER() } else { CARD() });
            p.rect_stroke(r, 12.0, Stroke::new(if on { 2.0_f32 } else { 1.0 }, if on { AMBER } else { LINE() }), egui::StrokeKind::Inside);
            let c = r.left_center() + vec2(30.0, 0.0);
            p.circle_filled(c, 13.0, t.color());
            p.circle_stroke(c, 13.0, Stroke::new(1.0_f32, LINE()));
            p.text(r.left_top() + vec2(58.0, 12.0), egui::Align2::LEFT_TOP, t.title(), egui::FontId::proportional(17.0), TEXT());
            p.text(r.left_top() + vec2(58.0, 36.0), egui::Align2::LEFT_TOP, t.text(), egui::FontId::proportional(14.0), MUTED());
            if resp.clicked() {
                self.std.tech = Some(t);
            }
            ui.add_space(4.0);
        }
        if widgets::done_button(ui, "Fertig", true) {
            self.save_pref();
            self.set_sub(None);
        }
    }

    fn modes_ui(&mut self, ui: &mut egui::Ui) {
        let modes: Vec<Mode> = [(Cmd::ModeAuto, Mode::Auto), (Cmd::ModeSemiAuto, Mode::SemiAuto), (Cmd::ModeCorridor, Mode::Corridor)].iter().filter(|(k, _)| self.caps.has(*k)).map(|(_, m)| *m).collect();
        let opts: Vec<(Option<Mode>, String)> = modes.iter().map(|m| (Some(*m), format!("{} – {}", m.label(), m.text()))).collect();
        let mut v = self.std.mode;
        widgets::option_list(ui, &mut v, &opts);
        self.std.mode = v;
        if widgets::done_button(ui, "Fertig", true) {
            self.save_pref();
            self.set_sub(None);
        }
    }
}
