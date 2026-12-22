// Tools menu of a detector (ToolsViewModel): Test, Wartung, Mitteilungen,
// Melderhandbuch, Vorlagen, DALI-Eingänge zurücksetzen, Reset in
// Werkseinstellungen. Rules and telegrams: MECHANICS.md "Werkzeuge".
// Templates and the event log are kept on this computer (the original
// keeps them in its cloud account; here they work offline).

use crate::detector::{Kind, Tab};
use crate::flows::{Block, Flow};
use crate::graphics::Icon;
use crate::pages::{AppRequest, Card, PageCtx, Pages};
use crate::sensor::*;
use crate::theme::*;
use crate::widgets::{self, HeaderAction};
use eframe::egui::{self, RichText, vec2};

/// Valid PIN range (HOME_PIN_PROTECTED: four digits, 1000..9999).
pub const PIN_MIN: u16 = 1000;
pub const PIN_MAX: u16 = 9999;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Test,
    Maintenance,
    LightReplacement,
    Calibration,
    EventLog,
    Pin,
    MasterSecondary,
    Notifications,
    SaveTemplate,
    ApplyTemplate,
    ResetDali,
    Factory,
}

#[derive(Clone)]
pub struct Template {
    pub name: String,
    pub sensor_type: u8,
    pub article: String,
    pub uc: Vec<u8>,
}

#[derive(Default)]
pub struct ToolPages {
    page: Option<Page>,
    /// Pages opened from inside another page return there.
    back: Vec<Page>,
    pin: String,
    tpl_name: String,
    templates: Option<Vec<Template>>,
    confirm: bool,
    all_on: bool,
    log_cache: Option<Vec<String>>,
}

// ------------------------------------------------------------ storage ----

fn tpl_file() -> std::path::PathBuf {
    crate::fwupdate::data_dir().join("vorlagen.txt")
}

fn log_file() -> std::path::PathBuf {
    crate::fwupdate::data_dir().join("ereignisprotokoll.txt")
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02X}")).collect()
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len() / 2).filter_map(|i| u8::from_str_radix(s.get(2 * i..2 * i + 2)?, 16).ok()).collect()
}

/// One template per line: name, sensor type, article, UserConfig as hex.
pub fn load_templates() -> Vec<Template> {
    std::fs::read_to_string(tpl_file())
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let mut f = l.split('\t');
            let name = f.next()?.to_string();
            let sensor_type = f.next()?.parse().ok()?;
            let article = f.next()?.to_string();
            let uc = unhex(f.next()?);
            (uc.len() >= UC_LEN).then_some(Template { name, sensor_type, article, uc })
        })
        .collect()
}

fn save_templates(v: &[Template]) {
    let text: String = v.iter().map(|t| format!("{}\t{}\t{}\t{}\n", t.name.replace(['\t', '\n'], " "), t.sensor_type, t.article, hex(&t.uc))).collect();
    let _ = std::fs::create_dir_all(crate::fwupdate::data_dir());
    let _ = std::fs::write(tpl_file(), text);
}

/// Event log (app-side journal, like the original's EventLogService):
/// one line per successful change, newest last.
/// Demo detectors log into memory only.
pub fn log_event(detector: &str, text: &str, demo: bool) {
    use std::io::Write;
    let line = format!("{}\t{}\t{}", chrono::Local::now().format("%d.%m.%Y %H:%M"), detector.replace('\t', " "), text);
    if demo {
        DEMO_LOG.lock().map(|mut v| v.push(line)).ok();
        return;
    }
    let _ = std::fs::create_dir_all(crate::fwupdate::data_dir());
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(log_file()) {
        let _ = writeln!(f, "{line}");
    }
}

static DEMO_LOG: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

fn read_log(detector: &str, demo: bool) -> Vec<String> {
    let text = if demo { DEMO_LOG.lock().map(|v| v.join("\n")).unwrap_or_default() } else { std::fs::read_to_string(log_file()).unwrap_or_default() };
    let mut v: Vec<String> = text
        .lines()
        .filter_map(|l| {
            let mut f = l.splitn(3, '\t');
            let (t, d, e) = (f.next()?, f.next()?, f.next()?);
            (d == detector).then(|| format!("{t}   {e}"))
        })
        .collect();
    v.reverse();
    v
}

/// Text of a finished job for the event log.
pub fn event_text(op: &str) -> String {
    match op {
        "transfer" => "Einstellungen übertragen".into(),
        "rename" => "Name des Melders geändert".into(),
        "walk" => "Gehtest umgeschaltet".into(),
        "hvac8" => "HLK-Test umgeschaltet".into(),
        "allonoff" => "Alle Geräte ein-/ausgeschaltet".into(),
        "lightrep" => "Erkennung von Leuchtentausch geändert".into(),
        "calib" => "Kalibrierung angefordert".into(),
        "pin_off" => "PIN-Schutz entfernt".into(),
        "redled" => "Rote Fehler-LED geändert".into(),
        "template" => "Vorlage hochgeladen".into(),
        "resetdali" => "DALI-Eingänge zurückgesetzt".into(),
        "factory" => "Auf Werkseinstellungen zurücksetzen".into(),
        o if o.starts_with("pin:") => "PIN-Code gesetzt".into(),
        o if o.starts_with("dali") => "DALI-Einstellungen geändert".into(),
        o if o.starts_with("btn") => "Taster-Einstellungen geändert".into(),
        o if o.starts_with("fn") => "Funktionen geändert".into(),
        o => format!("Einstellung geändert ({o})"),
    }
}

// -------------------------------------------------------------- rules ----

/// Zone with the HVAC function (zone 2 of a 230 V master, zone 5 = internal
/// relay of a DALI master), if any.
fn hvac_zone(d: &SensorData) -> Option<usize> {
    [2usize, 5].into_iter().find(|&z| d.z8(z, Z_TYPE) == ZT_HVAC)
}

fn hvac8_on(d: &SensorData) -> bool {
    if d.is_dali_master() && d.hvac_sa != 255 {
        return d.bit(UC_DALI_FUNC2, D2_EXT_HVAC_8H);
    }
    hvac_zone(d).is_some_and(|z| d.zbit(z, ZF_8H))
}

fn set_hvac8(d: &mut SensorData, on: bool) {
    if d.is_dali_master() && d.hvac_sa != 255 {
        d.set_bit(UC_DALI_FUNC2, D2_EXT_HVAC_8H, on);
    } else if let Some(z) = hvac_zone(d) {
        d.set_zbit(z, ZF_8H, on);
    }
}

fn hvac_test_visible(d: &SensorData) -> bool {
    hvac_zone(d).is_some() || (d.is_dali_master() && d.hvac_sa != 255)
}

fn red_led_available(d: &SensorData) -> bool {
    d.profile.get(P_FUNC1).is_some_and(|b| b & 4 != 0)
}

fn light_replacement_visible(d: &SensorData) -> bool {
    d.is_dali_master() && d.fw_at_least(218)
}

fn calibration_visible(d: &SensorData) -> bool {
    d.is_dali_master() && !d.llm()
}

// --------------------------------------------------------------- pages ----

impl ToolPages {
    fn templates(&mut self) -> &mut Vec<Template> {
        self.templates.get_or_insert_with(load_templates)
    }

    fn go(&mut self, p: Page) {
        if let Some(cur) = self.page {
            self.back.push(cur);
        }
        self.page = Some(p);
        self.confirm = false;
        self.log_cache = None;
    }

    fn upload_uc(c: &mut PageCtx, op: &str, f: impl FnOnce(&mut SensorData)) {
        let mut d = c.data.clone();
        f(&mut d);
        c.job(op, Flow::Upload(vec![Block::UserConfig]), d);
    }

    /// Finished jobs of this module: message, follow-ups.
    fn results(&mut self, c: &mut PageCtx) {
        for (op, r) in c.done.to_vec() {
            let ok_text = match op.as_str() {
                "walk" | "hvac8" | "lightrep" | "redled" => "Übertragen.".to_string(),
                "hvac8read" => format!("Verstrichene Zeit: {} Stunden", c.data.hvac8_hours),
                "allonoff" => if self.all_on { "Alle Geräte sind eingeschaltet.".into() } else { "Alle Geräte sind ausgeschaltet.".into() },
                "calib" => "Anforderung wird an den Melder gesendet.".into(),
                "pin_off" => "PIN-Schutz entfernt.".into(),
                o if o.starts_with("pin:") => "PIN-Code gesetzt.".into(),
                "template" => "Vorlage hochgeladen.".into(),
                "resetdali" => "Zurücksetzen erfolgreich und Scan abgeschlossen.".into(),
                "factory" => "Der Melder wurde erfolgreich auf die Werkseinstellungen zurückgesetzt.".into(),
                "mscount" => format!("{} Nebenmelder verbunden.", c.data.secondary_count()),
                _ => continue,
            };
            *c.toast = Some(match r {
                Ok(()) => (ok_text, true),
                Err(e) => (e, false),
            });
            if r_is_ok(&c.done, &op) && (op == "factory" || op == "resetdali" || op.starts_with("pin")) {
                self.page = None;
                self.back.clear();
            }
        }
    }

    fn header(&mut self, ui: &mut egui::Ui, c: &mut PageCtx, title: &str, intro: &str) {
        match widgets::page_header(ui, &c.model.list_label(), title, intro) {
            HeaderAction::Back => {
                self.page = self.back.pop();
                self.confirm = false;
            }
            HeaderAction::Close => {
                self.page = None;
                self.back.clear();
                *c.close = true;
            }
            HeaderAction::None => {}
        }
        widgets::busy_bar(ui, c.busy);
        widgets::toast(ui, c.toast);
    }

    /// Row that opens a sub page: title, grey value and a chevron.
    fn row(ui: &mut egui::Ui, icon: Icon, title: &str, value: &str) -> bool {
        let lines = if value.is_empty() { vec![] } else { vec![value.to_string()] };
        let r = widgets::nav_card(ui, icon, title, &lines);
        ui.add_space(8.0);
        r
    }

    fn test_ui(&mut self, ui: &mut egui::Ui, c: &mut PageCtx) {
        let busy = c.is_busy();
        let d = c.data;
        if d.walk_test_capable() {
            widgets::section(ui, "Gehtest");
            let mut on = d.bit(UC_FUNC1, F1_WALKTEST);
            if widgets::toggle_row(ui, &mut on, "Gehtest", "Jede Erkennung schaltet das Licht kurz ein.") && !busy {
                Self::upload_uc(c, "walk", |d| d.set_bit(UC_FUNC1, F1_WALKTEST, on));
            }
            if widgets::grey_button(ui, "Live-Ansicht öffnen") {
                c.app.push(AppRequest::WalkView);
            }
        }
        let d = c.data;
        if hvac_test_visible(d) {
            widgets::section(ui, "HLK-Test");
            let mut on = hvac8_on(d);
            let sub = if on { format!("Der 8-Stunden-Test ist aktiviert. Verstrichene Zeit: {} Stunden", d.hvac8_hours) } else { "Schaltet die Heizung/Lüftung für 8 Stunden ein.".into() };
            if widgets::toggle_row(ui, &mut on, "HLK-Test", &sub) && !busy {
                Self::upload_uc(c, "hvac8", |d| set_hvac8(d, on));
            }
            if hvac8_on(c.data) && widgets::grey_button(ui, "Verstrichene Zeit lesen") && !busy {
                c.job("hvac8read", Flow::Hvac8Progress, c.data.clone());
            }
        }
        if c.data.is_dali_master() {
            widgets::section(ui, "Alle Geräte ein-/ausschalten");
            widgets::info(ui, "Schaltet alle Leuchten am DALI-Bus gemeinsam (Broadcast).");
            let mut on = self.all_on;
            if widgets::toggle_row(ui, &mut on, "Alle Geräte", "") && !busy {
                self.all_on = on;
                // DaliZoneControl: zone 10 = broadcast, command 1 ON / 0 OFF, level 0
                c.job("allonoff", Flow::Send { ty: 1030, payload: vec![10, on as u8, 0], reply: Some(1064) }, c.data.clone());
            }
        }
    }

    fn maintenance_ui(&mut self, ui: &mut egui::Ui, c: &mut PageCtx) {
        let d = c.data;
        if light_replacement_visible(d) && Self::row(ui, Icon::Bulb, "Erkennung von Leuchtentausch", if d.bit(UC_DALI_FUNC2, D2_AUTO_ADD) { "EIN" } else { "AUS" }) {
            self.go(Page::LightReplacement);
        }
        if calibration_visible(d) && Self::row(ui, Icon::Sun, "Kalibrierung", if d.calib_pending { "Angefordert..." } else { "" }) {
            self.go(Page::Calibration);
        }
        if Self::row(ui, Icon::Clock, "Ereignisprotokoll", "") {
            self.go(Page::EventLog);
        }
        let fw = if d.sw_text.is_empty() { crate::niko::show_version(&format!("{:04}", d.fw_app)) } else { d.sw_text.clone() };
        if Self::row(ui, Icon::Info, "Melder Firmware-Version", &fw) {
            c.app.push(AppRequest::Firmware);
        }
        if Self::row(ui, Icon::Link, "PIN-Schutz Melder", "Setzen oder entfernen") {
            self.pin.clear();
            self.go(Page::Pin);
        }
        if d.is_dali_master() && Self::row(ui, Icon::Link, "Master-Sekundär-Kommunikation", &format!("{} Nebenmelder", d.secondary_count())) {
            self.go(Page::MasterSecondary);
        }
    }

    fn notifications_ui(&mut self, ui: &mut egui::Ui, c: &mut PageCtx) {
        let list = c.data.notifications();
        if list.is_empty() {
            widgets::card(ui, |ui| {
                ui.label(RichText::new("Es sind keine Meldungen vorhanden").size(18.0));
            });
        }
        for (title, details, severe) in list {
            widgets::card(ui, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), egui::Sense::hover());
                    ui.painter().circle_filled(r.center(), 6.0, if severe { CORAL } else { AMBER });
                    ui.label(RichText::new(title).size(18.0).strong());
                });
                widgets::info(ui, details);
            });
        }
        if red_led_available(c.data) {
            widgets::section(ui, "Rote Fehler-LED des Melders");
            let mut on = c.data.bit(UC_FUNC1, F1_RED_LED);
            if widgets::toggle_row(ui, &mut on, "Rote Fehler-LED", "Die LED leuchtet rot, solange eine Störung vorliegt.") && !c.is_busy() {
                Self::upload_uc(c, "redled", |d| d.set_bit(UC_FUNC1, F1_RED_LED, on));
            }
        }
    }

    fn pin_ui(&mut self, ui: &mut egui::Ui, c: &mut PageCtx) {
        widgets::card(ui, |ui| {
            widgets::info(ui, "Mit einem PIN-Code kann nur verbinden, wer den Code kennt. Erlaubt sind die Zahlen 1000 bis 9999.");
            ui.add_space(6.0);
            ui.add(egui::TextEdit::singleline(&mut self.pin).hint_text("Neuer PIN-Code").password(true).desired_width(180.0).background_color(CARD_HI()).margin(vec2(10.0, 8.0)));
            self.pin.retain(|ch| ch.is_ascii_digit());
            self.pin.truncate(4);
        });
        let v: u16 = self.pin.parse().unwrap_or(0);
        let valid = (PIN_MIN..=PIN_MAX).contains(&v);
        if !self.pin.is_empty() && !valid {
            ui.label(RichText::new("Bitte eine Zahl von 1000 bis 9999 eingeben.").color(CORAL));
        }
        ui.horizontal(|ui| {
            if ui.add_enabled(valid && !c.is_busy(), egui::Button::new(RichText::new("PIN setzen").size(16.0).color(ON_AMBER)).fill(AMBER).corner_radius(22.0).min_size(vec2(160.0, 40.0))).clicked() {
                let b = v.to_le_bytes();
                c.job(&format!("pin:{}", self.pin), Flow::Send { ty: 307, payload: vec![1, b[0], b[1]], reply: Some(308) }, c.data.clone());
            }
            if ui.add_enabled(!c.is_busy(), egui::Button::new(RichText::new("PIN entfernen").size(16.0)).fill(CARD_HI()).corner_radius(22.0).min_size(vec2(160.0, 40.0))).clicked() {
                c.job("pin_off", Flow::Send { ty: 309, payload: vec![], reply: Some(310) }, c.data.clone());
            }
        });
    }

    fn save_template_ui(&mut self, ui: &mut egui::Ui, c: &mut PageCtx) {
        let st = c.data.sensor_type();
        if self.tpl_name.is_empty() {
            let n = self.templates().len() + 1;
            self.tpl_name = format!("Vorlage {n}");
        }
        widgets::card(ui, |ui| {
            widgets::form_label(ui, "Name der Vorlage");
            ui.add(egui::TextEdit::singleline(&mut self.tpl_name).char_limit(40).desired_width(320.0).background_color(CARD_HI()).margin(vec2(10.0, 8.0)));
        });
        let name = self.tpl_name.trim().to_string();
        let taken = self.templates().iter().any(|t| t.name == name);
        if taken {
            ui.label(RichText::new("Dieser Name wird bereits verwendet.").color(CORAL));
        }
        if widgets::done_button(ui, "Speichern", !name.is_empty() && !taken) {
            let t = Template { name, sensor_type: st, article: c.model.article.to_string(), uc: c.data.uc.clone() };
            let list = self.templates();
            list.push(t);
            let copy = list.clone();
            save_templates(&copy);
            *c.toast = Some(("Vorlage gespeichert".into(), true));
            self.tpl_name.clear();
            self.page = self.back.pop();
        }
    }

    fn apply_template_ui(&mut self, ui: &mut egui::Ui, c: &mut PageCtx) {
        let st = c.data.sensor_type();
        let ver = c.data.u8(UC_VERSION);
        let list: Vec<(usize, Template)> = self.templates().iter().cloned().enumerate().filter(|(_, t)| t.sensor_type == st).collect();
        if list.is_empty() {
            widgets::card(ui, |ui| {
                ui.label(RichText::new("Keine Vorlagen für diesen Meldertyp vorhanden.").size(18.0));
            });
        }
        let mut delete = None;
        for (k, t) in list {
            let fits = t.uc.get(UC_VERSION) == Some(&ver);
            widgets::card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&t.name).size(18.0).strong());
                        widgets::info(ui, &format!("Gespeichert von {}", t.article));
                        if !fits {
                            ui.label(RichText::new("Die Vorlage ist nicht mit dem Melder kompatibel (andere Melderversion).").color(CORAL));
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Löschen").clicked() {
                            delete = Some(k);
                        }
                        if ui.add_enabled(fits && !c.is_busy(), egui::Button::new(RichText::new("Hochladen").size(16.0).color(ON_AMBER)).fill(AMBER).corner_radius(20.0).min_size(vec2(130.0, 36.0))).clicked() {
                            let mut d = c.data.clone();
                            d.apply_template_uc(&t.uc);
                            c.job("template", Flow::Upload(vec![Block::UserConfig]), d);
                        }
                    });
                });
            });
        }
        if let Some(k) = delete {
            let list = self.templates();
            list.remove(k);
            let copy = list.clone();
            save_templates(&copy);
        }
    }

    fn confirm_button(&mut self, ui: &mut egui::Ui, c: &mut PageCtx, label: &str) -> bool {
        if !self.confirm {
            if widgets::done_button(ui, label, !c.is_busy()) {
                self.confirm = true;
            }
            return false;
        }
        widgets::card(ui, |ui| {
            ui.label(RichText::new("Sind Sie sicher, dass Sie fortfahren möchten?").size(18.0).strong().color(CORAL));
        });
        let mut go = false;
        ui.horizontal(|ui| {
            if widgets::grey_button(ui, "Abbrechen") {
                self.confirm = false;
            }
            if ui.add_enabled(!c.is_busy(), egui::Button::new(RichText::new(label).size(16.0).color(egui::Color32::WHITE)).fill(CORAL).corner_radius(22.0).min_size(vec2(260.0, 40.0))).clicked() {
                go = true;
                self.confirm = false;
            }
        });
        go
    }
}

fn r_is_ok(done: &[(String, Result<(), String>)], op: &str) -> bool {
    done.iter().any(|(o, r)| o == op && r.is_ok())
}

impl Pages for ToolPages {
    fn cards(&self, tab: Tab, c: &PageCtx) -> Vec<Card> {
        if tab != Tab::Info {
            return Vec::new();
        }
        let d = c.data;
        let card = |icon, title: &str, line: String, key: &str| Card { icon, title: title.into(), lines: if line.is_empty() { vec![] } else { vec![line] }, key: key.into() };
        let mut v = Vec::new();
        if d.walk_test_capable() || hvac_test_visible(d) || d.is_dali_master() {
            v.push(card(Icon::Walk, "Test", "Gehtest, HLK-Test, alle Geräte ein/aus".into(), "tools:test"));
        }
        v.push(card(Icon::Sliders, "Wartung", "Kalibrierung, Ereignisprotokoll, PIN-Schutz …".into(), "tools:maintenance"));
        let n = d.notifications().len();
        v.push(card(Icon::Info, "Mitteilungen", if n == 0 { "Keine Meldungen".into() } else { format!("{n} Meldung(en)") }, "tools:notifications"));
        v.push(card(Icon::Link, "Melderhandbuch", c.model.article.to_string(), "tools:manual"));
        v.push(card(Icon::Scenes, "Speichern in Meine Vorlagen", "Einstellungen als Vorlage sichern".into(), "tools:savetemplate"));
        v.push(card(Icon::Palette, "Vorlage anwenden", "Gespeicherte Einstellungen hochladen".into(), "tools:applytemplate"));
        if c.model.kind == Kind::DaliComfort {
            v.push(card(Icon::Button, "DALI-Eingänge zurücksetzen", "Taster und Drehregler am DALI-Bus löschen".into(), "tools:resetdali"));
        }
        v.push(card(Icon::Clock, "Reset in Werkseinstellungen", String::new(), "tools:factory"));
        v
    }

    fn open(&mut self, key: &str, c: &mut PageCtx) {
        let p = match key {
            "tools:test" => Page::Test,
            "tools:maintenance" => Page::Maintenance,
            "tools:notifications" => Page::Notifications,
            "tools:savetemplate" => Page::SaveTemplate,
            "tools:applytemplate" => Page::ApplyTemplate,
            "tools:resetdali" => Page::ResetDali,
            "tools:factory" => Page::Factory,
            "tools:calibration" => Page::Calibration,
            "tools:eventlog" => Page::EventLog,
            "tools:pin" => Page::Pin,
            "tools:lightreplacement" => Page::LightReplacement,
            "tools:mastersecondary" => Page::MasterSecondary,
            "tools:manual" => {
                c.app.push(AppRequest::Manual(c.model.article.to_string()));
                return;
            }
            _ => return,
        };
        self.back.clear();
        self.page = Some(p);
        self.confirm = false;
        self.log_cache = None;
        self.templates = None;
    }

    fn is_open(&self) -> bool {
        self.page.is_some()
    }

    fn ui(&mut self, ui: &mut egui::Ui, c: &mut PageCtx) {
        self.results(c);
        let Some(p) = self.page else { return };
        let (title, intro) = match p {
            Page::Test => ("Test", "Prüfe die Erfassung und die angeschlossenen Geräte."),
            Page::Maintenance => ("Wartung", ""),
            Page::LightReplacement => ("Erkennung von Leuchtentausch", "Der Melder erkennt ausgetauschte DALI-Leuchten und nimmt sie automatisch in ihre Zone auf."),
            Page::Calibration => ("Kalibrierung", "Die Tageslicht-Kalibrierung läuft, sobald das Licht aus ist, alle Nachlaufzeiten abgelaufen sind und weniger als 100 lx gemessen werden."),
            Page::EventLog => ("Ereignisprotokoll", "Änderungen, die mit diesem Programm am Melder gemacht wurden (auf diesem Computer gespeichert)."),
            Page::Pin => ("Pin-Schutz Melder", ""),
            Page::MasterSecondary => ("Master-Sekundär-Kommunikation", "Nebenmelder melden ihre Erfassung an diesen Master."),
            Page::Notifications => ("Mitteilungen", ""),
            Page::SaveTemplate => ("Speichern in Meine Vorlagen", "Die Einstellungen dieses Melders werden als Vorlage auf diesem Computer gespeichert."),
            Page::ApplyTemplate => ("Vorlage anwenden", "Netzwerk-ID, Tageslichtwerte und der Zonenmodus dieses Melders bleiben erhalten."),
            Page::ResetDali => ("DALI-Eingänge zurücksetzen", "Wenn eine neu hinzugefügte Taste bei einem Scan nicht gefunden wird, hilft es, die DALI-Eingänge zurückzusetzen."),
            Page::Factory => ("Auf Werkseinstellungen zurücksetzen", "Diese Aktion löscht alle aktuellen Einstellungen und stellt die Werkseinstellungen des Melders wieder her."),
        };
        self.header(ui, c, title, intro);
        if self.page.is_none() {
            return;
        }
        let h = (ui.available_height() - 20.0).max(120.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(h).show(ui, |ui| match p {
            Page::Test => self.test_ui(ui, c),
            Page::Maintenance => self.maintenance_ui(ui, c),
            Page::LightReplacement => {
                let mut on = c.data.bit(UC_DALI_FUNC2, D2_AUTO_ADD);
                if widgets::toggle_row(ui, &mut on, "Automatische Erkennung", "") && !c.is_busy() {
                    Self::upload_uc(c, "lightrep", |d| d.set_bit(UC_DALI_FUNC2, D2_AUTO_ADD, on));
                }
            }
            Page::Calibration => {
                if c.data.calib_pending {
                    widgets::card(ui, |ui| {
                        ui.label(RichText::new("Angefordert...").size(18.0).color(AMBER_TEXT()));
                    });
                }
                if widgets::done_button(ui, "Anforderung", !c.is_busy()) {
                    c.job("calib", Flow::Calibrate, c.data.clone());
                }
            }
            Page::EventLog => {
                let name = c.name.to_string();
                let demo = c.demo;
                let lines = self.log_cache.get_or_insert_with(|| read_log(&name, demo));
                if lines.is_empty() {
                    widgets::card(ui, |ui| {
                        ui.label(RichText::new("Noch keine Einträge").size(18.0));
                    });
                }
                widgets::card(ui, |ui| {
                    for l in lines.iter().take(200) {
                        ui.label(RichText::new(l).size(16.0));
                    }
                });
            }
            Page::Pin => self.pin_ui(ui, c),
            Page::MasterSecondary => {
                widgets::card(ui, |ui| {
                    ui.label(RichText::new(format!("{} Nebenmelder", c.data.secondary_count())).size(22.0).strong());
                    widgets::info(ui, "Die Anzahl stammt aus dem Profil des Melders.");
                });
                if widgets::grey_button(ui, "Neu lesen") && !c.is_busy() {
                    c.job("mscount", Flow::Load, c.data.clone());
                }
            }
            Page::Notifications => self.notifications_ui(ui, c),
            Page::SaveTemplate => self.save_template_ui(ui, c),
            Page::ApplyTemplate => self.apply_template_ui(ui, c),
            Page::ResetDali => {
                widgets::card(ui, |ui| {
                    ui.label(RichText::new("Dabei werden alle DALI-2-Eingabekonfigurationen (Taster, Drehregler) gelöscht. Das kann nicht rückgängig gemacht werden! Danach wird der Bus neu durchsucht.").size(17.0));
                });
                if self.confirm_button(ui, c, "DALI-Eingänge zurücksetzen") {
                    c.job("resetdali", Flow::ResetDaliInputs, c.data.clone());
                }
            }
            Page::Factory => {
                let custom = c.name != c.model.article;
                if custom {
                    widgets::card(ui, |ui| {
                        ui.label(RichText::new(format!("Der Name des Melders ({}) wird nicht zurückgesetzt.", c.name)).size(17.0));
                    });
                }
                if self.confirm_button(ui, c, "Auf Werkseinstellungen zurücksetzen") {
                    let name = custom.then(|| (c.model.short_id, c.name.to_string()));
                    c.job("factory", Flow::FactoryReset { name }, c.data.clone());
                }
            }
        });
    }

    fn reset(&mut self) {
        *self = ToolPages::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hvac_test_rules() {
        let mut d = crate::sensor::demo_data(Kind::Master230, 2, 218, false);
        d.set_z8(2, Z_TYPE, ZT_HVAC);
        assert!(hvac_test_visible(&d));
        set_hvac8(&mut d, true);
        assert!(hvac8_on(&d) && d.zbit(2, ZF_8H));
        let d1 = crate::sensor::demo_data(Kind::Slave230, 1, 218, false);
        assert!(!hvac_test_visible(&d1));
    }

    #[test]
    fn template_text_round_trip() {
        let uc: Vec<u8> = (0..UC_LEN as u32).map(|i| (i * 7) as u8).collect();
        assert_eq!(unhex(&hex(&uc)), uc);
    }
}
