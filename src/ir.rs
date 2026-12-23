// Infrared detectors through the real BLE-IR adapter ("Universal RC" gateway).
// Flow like the original: dongle type -> find/connect dongle -> choose IR
// detector series -> settings and commands, sent as IR telegrams through the
// adapter (see protocol.rs / MECHANICS.md).

use crate::ble::{Cmd, Event, Found};
use crate::graphics;
use crate::protocol::{self as pr, IrCmd, IrLux, IrSeries, IrSettings, IrTime};
use crate::i18n::tr;
use crate::theme::*;
use crate::urc::{self, Group};
use crate::urc_ui::{Act, Env, Sub, Tab, UrcPanel};
use eframe::egui::{self, RichText, Sense, Stroke, vec2};

#[derive(PartialEq, Clone, Copy)]
enum Step {
    DongleType,
    FindDongle,
    Series,
    Settings(IrSeries),
    Urc(u8),
}

/// Shown in the adapter search without "Unbekannte Geräte zeigen": devices
/// that announce the IR gateway service, the adapter used last time, or a
/// device with the manufacturer's address range that is not one of its
/// Bluetooth detectors (those are found on the Bluetooth page instead).
fn likely_adapter(f: &Found, last: &str) -> bool {
    adapter_like(&f.services, &f.address, &f.name, &f.manufacturer, last)
}

fn adapter_like(services: &[uuid::Uuid], address: &str, name: &str, manufacturer: &[(u16, Vec<u8>)], last: &str) -> bool {
    if services.contains(&pr::IRGATE_SERVICE) || (!last.is_empty() && address.eq_ignore_ascii_case(last)) {
        return true;
    }
    address.to_uppercase().starts_with("10:B9:F7") && crate::niko::advert_of(name, manufacturer).is_none()
}

#[derive(Default, Clone)]
struct DongleInfo {
    name: String,
    battery: Option<u8>,
    manufacturer: String,
    model: String,
    serial: String,
    firmware: String,
    software: String,
    ambient: Option<u16>,
}

pub struct IrTool {
    requests: Vec<Cmd>,
    step: Step,
    found: Vec<Found>,
    show_all: bool,
    scanning: bool,
    connecting: Option<String>,
    dongle: Option<DongleInfo>,
    without_dongle: bool,
    last_dongle: String,
    settings: IrSettings,
    busy: Option<(String, usize, usize)>,
    status: Option<(String, bool)>,
    log: Vec<String>,
    walk_running: bool,
    rename: String,
    urc: Option<UrcPanel>,
    /// false in the screenshot run: nothing is written to disk
    pub persist: bool,
    /// telegram sequences waiting for the running one (sent one at a time)
    queue: std::collections::VecDeque<(String, Vec<pr::Step>)>,
    cal: Option<u16>,
    search: String,
}

fn last_dongle_file() -> Option<std::path::PathBuf> {
    Some(crate::fwupdate::data_dir().join("last_dongle.txt"))
}

impl IrTool {
    pub fn new() -> Self {
        let last_dongle = last_dongle_file().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default().trim().to_string();
        IrTool {
            requests: Vec::new(),
            step: Step::DongleType,
            found: Vec::new(),
            show_all: false,
            scanning: false,
            connecting: None,
            dongle: None,
            without_dongle: false,
            last_dongle,
            settings: IrSettings::default(),
            busy: None,
            status: None,
            log: Vec::new(),
            walk_running: false,
            rename: String::new(),
            urc: None,
            persist: true,
            queue: Default::default(),
            cal: None,
            search: String::new(),
        }
    }

    /// Start routes for the Universal RC detectors: "urc" (catalogue) or
    /// "urc:<type>[:control|install|config|status|lux|desk|daylight|zones|change|enocean|tech|modes]".
    pub fn open_route(&mut self, spec: &str) -> bool {
        let mut it = spec.split(':');
        if it.next() != Some("urc") {
            return false;
        }
        self.without_dongle = true;
        let Some(ty) = it.next().and_then(|t| t.parse::<u8>().ok()) else {
            self.step = Step::Series;
            return true;
        };
        let mut p = UrcPanel::new(ty, self.persist);
        let (tab, sub) = match it.next().unwrap_or("control") {
            "install" => (Tab::Install, None),
            "config" => (Tab::Config, None),
            "status" => (Tab::Install, Some(Sub::Status)),
            "lux" => (Tab::Install, Some(Sub::LuxMeasure)),
            "desk" => (Tab::Config, Some(Sub::LuxAtDesk)),
            "daylight" => (Tab::Config, Some(Sub::Daylight)),
            "zones" | "zones-adressieren" | "zones-zuordnen" | "zones-fertig" => (Tab::Install, Some(Sub::Zones(false))),
            "change" | "change-durchgehen" => (Tab::Install, Some(Sub::Zones(true))),
            "enocean" => (Tab::Install, Some(Sub::EnOcean)),
            "tech" => (Tab::Config, Some(Sub::Tech)),
            "modes" => (Tab::Config, Some(Sub::Modes)),
            _ => (Tab::Control, None),
        };
        let which = spec.rsplit(':').next().unwrap_or("");
        p.open(tab, sub);
        match which {
            "zones-adressieren" => p.demo_wizard(1),
            "zones-zuordnen" | "change-durchgehen" => p.demo_wizard(2),
            "zones-fertig" => p.demo_wizard(3),
            _ => {}
        }
        p.acts.clear();
        self.urc = Some(p);
        self.step = Step::Urc(ty);
        true
    }

    fn open_urc(&mut self, ty: u8) {
        if let Some(p) = &mut self.urc {
            p.leave();
        }
        let p = UrcPanel::new(ty, self.persist);
        self.urc = Some(p);
        self.step = Step::Urc(ty);
    }

    pub fn open_demo_settings(&mut self) {
        self.without_dongle = true;
        self.step = Step::Settings(IrSeries::S41700Two);
        self.settings.lux2 = IrLux::Lux(200);
        self.settings.time2 = IrTime::Min(5);
    }

    /// One step back (settings → series → adapter search → adapter type);
    /// false when already at the first step.
    pub fn back(&mut self) -> bool {
        if let (Step::Urc(_), Some(p)) = (self.step, &mut self.urc) {
            if p.back() {
                self.flush_urc();
                return true;
            }
            p.leave();
            self.flush_urc();
        }
        self.step = match self.step {
            Step::Settings(_) | Step::Urc(_) => Step::Series,
            Step::Series => Step::FindDongle,
            Step::FindDongle => Step::DongleType,
            Step::DongleType => return false,
        };
        true
    }

    pub fn take_requests(&mut self) -> Vec<Cmd> {
        std::mem::take(&mut self.requests)
    }

    pub fn on_event(&mut self, e: &Event) {
        match e {
            Event::Scanning(on) => self.scanning = *on,
            Event::Device(f) => {
                if let Some(x) = self.found.iter_mut().find(|x| x.id == f.id) {
                    *x = f.clone();
                } else {
                    self.found.push(f.clone());
                }
                // auto-reconnect to the last used adapter (TryConnectAsLastSelected)
                if self.dongle.is_none() && self.connecting.is_none() && !self.last_dongle.is_empty() && f.address.eq_ignore_ascii_case(&self.last_dongle) && self.step == Step::FindDongle {
                    self.connect(f.clone());
                }
            }
            Event::Connected { name, chars, .. } => {
                if self.connecting.is_none() {
                    return;
                }
                let addr = self.connecting.take().unwrap_or_default();
                let have: Vec<uuid::Uuid> = chars.iter().map(|c| c.uuid).collect();
                let mut missing: Vec<String> = pr::REQUIRED.iter().filter(|u| !have.contains(u)).map(|u| u.to_string()).collect();
                if !have.contains(&pr::DALI_TRANSMIT) {
                    missing.push(format!("{} ({})", pr::DALI_TRANSMIT, tr("IR-Senden", "IR transmit")));
                }
                if !missing.is_empty() {
                    self.status = Some((trf!("{name} ist kein passender BLE-IR-Adapter (es fehlen: {}). Verbindung wird getrennt.", "{name} is not a suitable BLE-IR adapter (missing: {}). Disconnecting.", missing.join(", ")), false));
                    self.requests.push(Cmd::Disconnect);
                    return;
                }
                self.dongle = Some(DongleInfo { name: name.clone(), ..Default::default() });
                self.rename = name.clone();
                {
                    self.status = Some((trf!("Verbunden mit {name}", "Connected to {name}"), true));
                    self.last_dongle = addr.clone();
                    if let Some(f) = last_dongle_file() {
                        if let Some(d) = f.parent() {
                            let _ = std::fs::create_dir_all(d);
                        }
                        let _ = std::fs::write(f, &addr);
                    }
                    self.step = Step::Series;
                }
                for u in [pr::MANUFACTURER, pr::MODEL, pr::SERIAL, pr::FIRMWARE_REV, pr::SOFTWARE_REV, pr::BATTERY_LEVEL] {
                    self.requests.push(Cmd::Read(u));
                }
            }
            Event::ReadValue { uuid, data } | Event::Notification { uuid, data } => {
                if let Some(d) = &mut self.dongle {
                    let s = String::from_utf8_lossy(data).trim_end_matches('\0').to_string();
                    match *uuid {
                        u if u == pr::BATTERY_LEVEL => d.battery = data.first().copied(),
                        u if u == pr::MANUFACTURER => d.manufacturer = s,
                        u if u == pr::MODEL => d.model = s,
                        u if u == pr::SERIAL => d.serial = s,
                        u if u == pr::FIRMWARE_REV => d.firmware = s,
                        u if u == pr::SOFTWARE_REV => d.software = s,
                        u if u == pr::AMBIENT_VALUE && data.len() >= 2 => d.ambient = Some(u16::from_be_bytes([data[0], data[1]])),
                        u if u == crate::urc::AMBIENT_USER_CAL && data.len() >= 2 => self.cal = Some(u16::from_be_bytes([data[0], data[1]])),
                        _ => {}
                    }
                }
            }
            Event::Disconnected => {
                if self.dongle.is_some() {
                    self.status = Some((tr("Verbindung zum Adapter getrennt.", "Connection to the adapter lost.").into(), false));
                }
                self.dongle = None;
                self.connecting = None;
                self.busy = None;
                self.queue.clear();
            }
            Event::SeqProgress { label, done, total, sent } => {
                self.busy = Some((label.clone(), *done, *total));
                self.log.push(format!("→ {}", pr::hex(sent)));
            }
            Event::SeqDone { label, ok, msg } => {
                self.busy = None;
                self.status = Some((format!("{label}: {msg}"), *ok));
                if !*ok {
                    self.queue.clear();
                }
                if let Some((l, s)) = self.queue.pop_front() {
                    self.start_seq(l, s);
                }
            }
            Event::Error(m) => {
                if self.connecting.take().is_some() {
                    self.status = Some((m.clone(), false));
                }
            }
            _ => {}
        }
    }

    fn connect(&mut self, f: Found) {
        self.connecting = Some(f.address.clone());
        self.status = Some((trf!("Verbinde mit {}…", "Connecting to {}…", if f.name.is_empty() { &f.address } else { &f.name }), true));
        self.requests.push(Cmd::Connect(f.id));
    }

    fn start_seq(&mut self, label: String, steps: Vec<pr::Step>) {
        self.busy = Some((label.clone(), 0, steps.iter().filter(|s| matches!(s, pr::Step::Write(..))).count()));
        self.status = None;
        self.requests.push(Cmd::Sequence(label, steps));
    }

    /// Sends one telegram sequence; while one runs, the next waits in the queue
    /// (the original serialises all sends with a one-slot semaphore).
    fn run(&mut self, label: &str, steps: Vec<pr::Step>) {
        if self.dongle.is_some() {
            if self.busy.is_some() {
                self.queue.push_back((label.to_string(), steps));
            } else {
                self.start_seq(label.to_string(), steps);
            }
        } else {
            for l in crate::urc::hex_steps(&steps) {
                self.log.push(trf!("· {l} (nicht gesendet)", "· {l} (not sent)"));
            }
            if self.log.len() > 200 {
                self.log.drain(..self.log.len() - 200);
            }
            self.status = Some((trf!("{label}: Kein Adapter verbunden – Telegramme nur angezeigt.", "{label}: No adapter connected – telegrams only shown."), false));
        }
    }

    /// Carries out what the Universal RC panel asked for.
    fn flush_urc(&mut self) {
        let Some(p) = &mut self.urc else { return };
        let acts = std::mem::take(&mut p.acts);
        for a in acts {
            match a {
                Act::Send(l, s) => self.run(&l, s),
                Act::Ambient(on) => {
                    if self.dongle.is_some() {
                        self.requests.push(Cmd::WriteTo(pr::CONTROL_POINT, if on { crate::urc::AMBIENT_ON.to_vec() } else { crate::urc::AMBIENT_OFF.to_vec() }));
                    }
                }
                Act::ReadCal => {
                    if self.dongle.is_some() {
                        self.requests.push(Cmd::Read(crate::urc::AMBIENT_USER_CAL));
                    }
                }
                Act::WriteCal(raw) => {
                    self.cal = Some(raw);
                    if self.dongle.is_some() {
                        self.requests.push(Cmd::WriteTo(crate::urc::AMBIENT_USER_CAL, raw.to_be_bytes().to_vec()));
                    }
                }
                Act::Import(ty, v) => {
                    self.open_urc(ty);
                    if let Some(p) = &mut self.urc {
                        p.apply_json(&v);
                        let n = p.add_named(v);
                        p.tab = Tab::Config;
                        p.set_msg(trf!("Importiert: {n}", "Imported: {n}"));
                    }
                }
            }
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        self.dongle_bar(ui);
        ui.add_space(10.0);
        if let Some((m, ok)) = &self.status {
            ui.label(RichText::new(m).color(if *ok { GREEN } else { CORAL }));
            ui.add_space(4.0);
        }
        let salt = match self.step {
            Step::Urc(t) => format!("ir_urc_{t}"),
            _ => "ir_main".into(),
        };
        egui::ScrollArea::vertical().id_salt(salt).auto_shrink([false, false]).show(ui, |ui| match self.step {
            Step::DongleType => self.dongle_type_ui(ui),
            Step::FindDongle => self.find_ui(ui),
            Step::Series => self.series_ui(ui),
            Step::Settings(s) => self.settings_ui(ui, s),
            Step::Urc(_) => self.urc_ui(ui),
        });
        self.flush_urc();
    }

    fn urc_ui(&mut self, ui: &mut egui::Ui) {
        let env = Env { connected: self.dongle.is_some(), queued: self.queue.len() + usize::from(self.busy.is_some()), ambient: self.dongle.as_ref().and_then(|d| d.ambient), cal: self.cal, now: ui.input(|i| i.time) };
        if let Some((label, done, total)) = &self.busy {
            ui.horizontal(|ui| {
                ui.spinner();
                let more = if self.queue.is_empty() { String::new() } else { trf!(" · {} weitere warten", " · {} more waiting", self.queue.len()) };
                ui.label(trf!("{label}: {done} von {total} Telegrammen{more}", "{label}: {done} of {total} telegrams{more}"));
            });
        }
        let Some(p) = &mut self.urc else {
            self.step = Step::Series;
            return;
        };
        p.ui(ui, &env);
        ui.add_space(10.0);
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(tr("Gesendete Telegramme", "Sent telegrams")).size(17.0).strong());
            if self.log.is_empty() {
                ui.label(RichText::new(tr("Noch nichts gesendet.", "Nothing sent yet.")).color(MUTED()));
            }
            for l in self.log.iter().rev().take(8) {
                ui.label(RichText::new(l).monospace().small().color(MUTED()));
            }
        });
    }

    fn dongle_bar(&mut self, ui: &mut egui::Ui) {
        let narrow = ui.available_width() < 560.0;
        egui::Frame::new().fill(SIDEBAR()).corner_radius(12.0).inner_margin(12).stroke(Stroke::new(1.0_f32, LINE())).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(36.0, 48.0), Sense::hover());
                let col = if self.dongle.is_some() { GREEN } else { MUTED() };
                graphics::adapter_icon(ui.painter(), r.center(), col);
                ui.vertical(|ui| {
                    match &self.dongle {
                        Some(d) => {
                            ui.label(RichText::new(trf!("Adapter: {}", "Adapter: {}", d.name)).strong());
                            let mut info = Vec::new();
                            if let Some(b) = d.battery {
                                info.push(trf!("Akku {b} %", "Battery {b}%"));
                            }
                            if !d.firmware.is_empty() {
                                info.push(trf!("Produkt {}", "Product {}", d.firmware));
                            }
                            if !d.software.is_empty() {
                                info.push(trf!("Software {}", "Software {}", d.software));
                            }
                            ui.label(RichText::new(info.join(" · ")).small().color(MUTED()));
                            if let Some(b) = pr::firmware_build(&d.software) {
                                if b < pr::MIN_FIRMWARE_BUILD {
                                    ui.label(RichText::new(trf!("Adapter-Firmware veraltet (Build {b}, nötig {}). Bitte zuerst mit der Handy-App aktualisieren.", "Adapter firmware outdated (build {b}, {} required). Please update it with the phone app first.", pr::MIN_FIRMWARE_BUILD)).small().color(AMBER_TEXT()));
                                }
                            }
                            if d.battery.map(|b| b < 20).unwrap_or(false) {
                                ui.label(RichText::new(tr("Akku des Adapters fast leer.", "Adapter battery almost empty.")).small().color(AMBER_TEXT()));
                            }
                        }
                        None if self.without_dongle => {
                            ui.label(RichText::new(tr("Ohne Adapter", "No adapter")).strong());
                            ui.label(RichText::new(tr("Telegramme werden nur angezeigt, nicht gesendet.", "Telegrams are only shown, not sent.")).small().color(MUTED()));
                        }
                        None => {
                            ui.label(RichText::new(tr("Kein Adapter verbunden", "No adapter connected")).strong());
                            ui.label(RichText::new(tr("Verbinde den BLE-IR-Adapter, um Infrarot-Melder einzustellen.", "Connect the BLE-IR adapter to set up infrared detectors.")).small().color(MUTED()));
                        }
                    }
                });
                if !narrow {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| self.dongle_button(ui));
                }
            });
            // narrow screen (phone held upright): the button gets its own row
            if narrow {
                self.dongle_button(ui);
            }
        });
    }

    fn dongle_button(&mut self, ui: &mut egui::Ui) {
        if self.dongle.is_some() {
            if ui.button(tr("Trennen", "Disconnect")).clicked() {
                self.requests.push(Cmd::Disconnect);
            }
        } else if self.step != Step::FindDongle && ui.button(tr("Adapter suchen", "Search adapter")).clicked() {
            self.start_find();
        }
    }

    fn start_find(&mut self) {
        self.step = Step::FindDongle;
        self.without_dongle = false;
        self.found.clear();
        self.requests.push(Cmd::StartScan);
    }

    fn dongle_type_ui(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new(tr("Welchen Adapter verwendest du?", "Which adapter are you using?")).size(22.0).strong());
        ui.add_space(10.0);
        let mut pick = None;
        ui.horizontal_wrapped(|ui| {
            for (k, title, text, enabled) in [
                (1, tr("BLE-IR-Adapter", "BLE-IR adapter"), tr("Bluetooth-Adapter (Universal RC), der Infrarot-Befehle an den Melder sendet.", "Bluetooth adapter (Universal RC) that sends infrared commands to the detector."), true),
                (0, tr("Audio-Adapter", "Audio adapter"), tr("Infrarot-Adapter für die Kopfhörerbuchse – am PC nicht nutzbar.", "Infrared adapter for the headphone jack – not usable on a PC."), false),
                (2, tr("Ohne Adapter fortfahren", "Continue without adapter"), tr("Einstellungen ansehen, Telegramme werden nur angezeigt.", "View settings; telegrams are only shown."), true),
            ] {
                let w = ui.available_width().min(300.0);
                let (r, resp) = ui.allocate_exact_size(vec2(w, 130.0), if enabled { Sense::click() } else { Sense::hover() });
                let p = ui.painter();
                let hover = enabled && resp.hovered();
                p.rect_filled(r, 12.0, if hover { CARD_HI() } else { CARD() });
                p.rect_stroke(r, 12.0, Stroke::new(1.0_f32, if hover { AMBER } else { LINE() }), egui::StrokeKind::Inside);
                graphics::adapter_icon(p, r.left_center() + vec2(36.0, 0.0), if enabled { SKY } else { LINE() });
                p.text(r.left_top() + vec2(76.0, 22.0), egui::Align2::LEFT_TOP, title, egui::FontId::proportional(17.0), if enabled { TEXT() } else { MUTED() });
                let g = p.layout(text.to_string(), egui::FontId::proportional(13.0), MUTED(), r.width() - 92.0);
                p.galley(r.left_top() + vec2(76.0, 50.0), g, MUTED());
                if resp.clicked() {
                    pick = Some(k);
                }
            }
        });
        match pick {
            Some(1) => self.start_find(),
            Some(2) => {
                self.without_dongle = true;
                self.step = Step::Series;
            }
            _ => {}
        }
    }

    fn find_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(if self.scanning { tr("Suche nach BLE-IR-Adaptern…", "Searching for BLE-IR adapters…") } else { tr("BLE-IR-Adapter", "BLE-IR adapter") }).size(22.0).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(tr("⟳ Neu suchen", "⟳ Search again")).clicked() {
                    self.found.clear();
                    self.requests.push(Cmd::StartScan);
                }
                ui.checkbox(&mut self.show_all, tr("Unbekannte Geräte zeigen", "Show unknown devices"));
            });
        });
        ui.label(RichText::new(tr("Schalte den Adapter ein und halte ihn in die Nähe des PCs.", "Turn on the adapter and hold it near the PC.")).color(MUTED()));
        ui.add_space(8.0);
        let mut list: Vec<Found> = self
            .found
            .iter()
            .filter(|f| self.show_all || likely_adapter(f, &self.last_dongle))
            .cloned()
            .collect();
        list.sort_by_key(|f| -(f.rssi.unwrap_or(-127) as i32));
        if list.is_empty() {
            ui.label(RichText::new(tr("Noch kein Adapter gefunden. Wenn dein Adapter nicht erscheint, aktiviere „Unbekannte Geräte zeigen“.", "No adapter found yet. If your adapter does not appear, turn on \"Show unknown devices\".")).color(MUTED()));
        }
        let mut connect = None;
        for f in list {
            card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(36.0, 48.0), Sense::hover());
                    let is_gate = f.services.contains(&pr::IRGATE_SERVICE);
                    graphics::adapter_icon(ui.painter(), r.center(), if is_gate { SKY } else { LINE() });
                    ui.vertical(|ui| {
                        ui.label(RichText::new(if f.name.is_empty() { tr("(ohne Namen)", "(no name)") } else { &f.name }).strong());
                        let mut t = format!("{} · {} dBm", f.address, f.rssi.unwrap_or(0));
                        if is_gate {
                            t.push_str(tr(" · IR-Adapter", " · IR adapter"));
                        }
                        if f.address.eq_ignore_ascii_case(&self.last_dongle) {
                            t.push_str(tr(" · zuletzt verwendet", " · last used"));
                        }
                        ui.label(RichText::new(t).small().color(MUTED()));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let busy = self.connecting.as_deref() == Some(f.address.as_str());
                        if ui.add_enabled(self.connecting.is_none(), egui::Button::new(if busy { tr("Verbinde…", "Connecting…") } else { tr("Verbinden", "Connect") })).clicked() {
                            connect = Some(f.clone());
                        }
                    });
                });
            });
            ui.add_space(6.0);
        }
        if let Some(f) = connect {
            self.connect(f);
        }
    }

    /// One row of the detector catalogue; true when clicked.
    fn catalog_row(ui: &mut egui::Ui, color: egui::Color32, name: &str, sub: &str, motion: bool) -> bool {
        let phone = compact(ui);
        let w = ui.available_width();
        let g2 = ui.painter().layout(sub.to_string(), egui::FontId::proportional(13.0), MUTED(), w - 66.0 - 40.0);
        let top = if phone { 10.0 } else { 12.0 };
        let sub_y = if phone { 34.0 } else { 38.0 };
        let h = (sub_y + g2.size().y + top).max(if phone { 60.0 } else { 66.0 });
        let (r, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
        let p = ui.painter();
        let hover = resp.hovered();
        p.rect_filled(r, 12.0, if hover { CARD_HI() } else { CARD() });
        p.rect_stroke(r, 12.0, Stroke::new(1.0_f32, if hover { AMBER } else { LINE() }), egui::StrokeKind::Inside);
        let c = r.left_center() + vec2(32.0, 0.0);
        p.circle_filled(c, 21.0, color.gamma_multiply(0.15));
        graphics::detector_icon(p, c, 12.0, color, motion);
        let tx = r.left() + 66.0;
        let g = p.layout_no_wrap(name.to_string(), egui::FontId::proportional(if phone { 15.5 } else { 17.0 }), TEXT());
        p.galley(egui::pos2(tx, r.top() + top), g, TEXT());
        p.galley(egui::pos2(tx, r.top() + sub_y), g2, MUTED());
        graphics::chevron(p, egui::pos2(r.right() - 22.0, r.center().y), MUTED(), false);
        ui.add_space(6.0);
        resp.clicked()
    }

    fn series_ui(&mut self, ui: &mut egui::Ui) {
        ui.label(title(tr("Welchen Infrarot-Melder möchtest du einstellen?", "Which infrared detector do you want to set up?"), title_size(ui, 24.0)));
        ui.label(RichText::new(tr("Typ oder Artikelnummer steht auf dem Typenschild des Melders.", "The type or article number is on the detector's rating plate.")).color(MUTED()));
        ui.add_space(8.0);
        ui.add(egui::TextEdit::singleline(&mut self.search).hint_text(tr("🔍 Name oder Artikelnummer suchen", "🔍 Search name or article number")).desired_width(ui.available_width().min(420.0)));
        ui.add_space(8.0);
        let q = self.search.trim().to_lowercase();
        let hit = |s: &str| q.is_empty() || s.to_lowercase().contains(&q);
        let mut pick = None;
        let mut pick_urc = None;
        // the Niko IR series with their own settings page
        let niko: Vec<IrSeries> = IrSeries::ALL.into_iter().filter(|s| hit(s.name()) || hit("niko")).collect();
        if !niko.is_empty() {
            ui.label(RichText::new(tr("Niko IR-Melder (41-400 / 41-700)", "Niko IR detectors (41-400 / 41-700)")).size(18.0).family(bold()));
            ui.add_space(4.0);
            for s in niko {
                if Self::catalog_row(ui, SKY, s.name(), &if s.channels() > 1 { trf!("{} Kanäle · Luxwert, Nachlaufzeit, Befehle", "{} channels · lux level, switch-off delay, commands", s.channels()) } else { trf!("{} Kanal · Luxwert, Nachlaufzeit, Befehle", "{} channel · lux level, switch-off delay, commands", s.channels()) }, s == IrSeries::S41400) {
                    pick = Some(s);
                }
            }
            ui.add_space(6.0);
        }
        for g in Group::ALL {
            let list: Vec<&urc::Product> = urc::PRODUCTS.iter().filter(|p| p.group == g && (hit(p.name) || hit(&p.display_name()) || hit(p.art))).collect();
            if list.is_empty() {
                continue;
            }
            ui.label(RichText::new(format!("{} ({})", g.label(), list.len())).size(18.0).family(bold()));
            ui.add_space(4.0);
            for p in list {
                let caps = urc::caps(p.ty);
                let col = egui::Color32::from_rgb((p.color >> 16) as u8, (p.color >> 8) as u8, p.color as u8);
                let kind = match caps.family {
                    urc::Family::Standard => tr("Luxwert, Zeit, Empfindlichkeit", "Lux level, time, sensitivity"),
                    urc::Family::DaliBroadcast => tr("Luxwert, Zeit, Standby", "Lux level, time, standby"),
                    urc::Family::DaliBasic => tr("DALI Basic · Zonen, Status, EnOcean", "DALI Basic · zones, status, EnOcean"),
                    urc::Family::DaliComfort => tr("DALI Comfort · Zonen, Szenen, HLK, Status", "DALI Comfort · zones, scenes, HVAC, status"),
                    urc::Family::Duo => tr("2 Kanäle", "2 channels"),
                };
                if Self::catalog_row(ui, col, &p.display_name(), &trf!("Art.-Nr. {} · {} · {}", "Art. no. {} · {} · {}", p.art, caps.proto.name(), kind), g != Group::Outdoor) {
                    pick_urc = Some(p.ty);
                }
            }
            ui.add_space(6.0);
        }
        if let Some(t) = pick_urc {
            self.open_urc(t);
        }
        if let Some(s) = pick {
            self.settings = IrSettings::default();
            if s.channels() > 1 {
                self.settings.lux2 = IrLux::Lux(200);
                self.settings.time2 = IrTime::Min(2);
            }
            if !s.lux_options().contains(&self.settings.lux1) {
                self.settings.lux1 = IrLux::Lux(300);
            }
            self.step = Step::Settings(s);
        }
    }

    fn settings_ui(&mut self, ui: &mut egui::Ui, s: IrSeries) {
        let phone = compact(ui);
        if ui.available_width() < 560.0 {
            // narrow smartphone: button above the title so the title can wrap
            if ui.button(tr("‹ Melder wählen", "‹ Choose detector")).clicked() {
                self.step = Step::Series;
            }
            ui.label(RichText::new(trf!("Infrarot-Melder {}", "Infrared detector {}", s.name())).size(19.0).strong());
        } else {
            ui.horizontal(|ui| {
                if ui.button(tr("‹ Melder wählen", "‹ Choose detector")).clicked() {
                    self.step = Step::Series;
                }
                ui.label(RichText::new(trf!("Infrarot-Melder {}", "Infrared detector {}", s.name())).size(22.0).strong());
            });
        }
        // label column and dropdown width that fit the window
        let (lw, cw) = if phone { (100.0, (ui.available_width() - 100.0 - 60.0).clamp(110.0, 200.0)) } else { (160.0, 200.0) };
        ui.add_space(6.0);
        egui::Frame::new().fill(SKY_LIGHT()).corner_radius(14.0).inner_margin(14).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(tr("Richte den Adapter auf den Melder", "Point the adapter at the detector")).strong().color(TEXT()));
            ui.label(RichText::new(tr("Halte den Adapter auf den Melder gerichtet, bis die LED des Melders grün blinkt.", "Keep the adapter pointed at the detector until the detector's LED flashes green.")).color(MUTED()));
        });
        ui.add_space(8.0);
        let busy = self.busy.is_some();
        if let Some((label, done, total)) = &self.busy {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(trf!("{label}: {done} von {total} Telegrammen", "{label}: {done} of {total} telegrams"));
            });
            ui.add(egui::ProgressBar::new(if *total > 0 { *done as f32 / *total as f32 } else { 0.0 }).desired_width(ui.available_width().min(400.0)));
            ui.add_space(6.0);
        }
        // settings
        let mut send = false;
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(tr("Luxwert und Nachlaufzeit", "Lux level and switch-off delay")).size(18.0).strong());
            for ch in 1..=s.channels() {
                if s.channels() > 1 {
                    ui.label(RichText::new(trf!("Kanal {ch}", "Channel {ch}")).strong().color(AMBER_TEXT()));
                }
                let (lux, time) = if ch == 1 { (&mut self.settings.lux1, &mut self.settings.time1) } else { (&mut self.settings.lux2, &mut self.settings.time2) };
                ui.horizontal(|ui| {
                    ui.add_sized([lw, 24.0], egui::Label::new(tr("Luxwert", "Lux level")));
                    egui::ComboBox::from_id_salt(("irlux", ch)).width(cw).selected_text(lux.label()).show_ui(ui, |ui| {
                        for o in s.lux_options() {
                            ui.selectable_value(lux, o, o.label());
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.add_sized([lw, 24.0], egui::Label::new(tr("Nachlaufzeit", "Switch-off delay")));
                    egui::ComboBox::from_id_salt(("irtime", ch)).width(cw).selected_text(time.label()).show_ui(ui, |ui| {
                        for o in s.time_options() {
                            ui.selectable_value(time, o, o.label());
                        }
                    });
                });
            }
            ui.add_space(6.0);
            if ui.add_enabled(!busy, pill(tr("Einstellungen senden", "Send settings"))).clicked() {
                send = true;
            }
        });
        if send {
            let st = self.settings;
            self.run(tr("Einstellungen senden", "Send settings"), pr::settings_steps(s, &st));
        }
        ui.add_space(8.0);
        // commands
        let mut cmd: Option<(&str, Vec<pr::Step>)> = None;
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(tr("Befehle", "Commands")).size(18.0).strong());
            ui.add_enabled_ui(!busy, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if !self.walk_running {
                        if ui.button(tr("Gehtest starten", "Start walk test")).clicked() {
                            cmd = Some((tr("Gehtest starten", "Start walk test"), pr::command_steps(s, IrCmd::TestOn)));
                            self.walk_running = true;
                        }
                    } else if ui.button(tr("Gehtest beenden", "End walk test")).clicked() {
                        cmd = Some((tr("Gehtest beenden", "End walk test"), pr::command_steps(s, IrCmd::TestOff)));
                        self.walk_running = false;
                    }
                    if ui.button(tr("Melder-LED ein/aus", "Detector LED on/off")).clicked() {
                        cmd = Some((tr("LED ein/aus", "LED on/off"), pr::command_steps(s, IrCmd::IndicationOnOff)));
                    }
                    if s.supports(IrCmd::Auto) && ui.button(tr("Licht automatisch", "Light automatic")).clicked() {
                        cmd = Some((tr("Automatik", "Automatic"), pr::command_steps(s, IrCmd::Auto)));
                    }
                    for ch in 1..=s.channels() {
                        let (on, st) = if ch == 1 { (IrCmd::LightOnOffCh1, IrCmd::StatusCh1) } else { (IrCmd::LightOnOffCh2, IrCmd::StatusCh2) };
                        let suffix = if s.channels() > 1 { trf!(" (Kanal {ch})", " (channel {ch})") } else { String::new() };
                        if s.supports(on) && ui.button(trf!("Licht dauerhaft ein/aus{suffix}", "Light permanently on/off{suffix}")).clicked() {
                            cmd = Some((tr("Licht ein/aus", "Light on/off"), pr::command_steps(s, on)));
                        }
                        if s.supports(st) && ui.button(trf!("Lux/Zeit anzeigen{suffix}", "Show lux/time{suffix}")).clicked() {
                            cmd = Some((tr("Status", "Status"), pr::command_steps(s, st)));
                        }
                        if ui.button(trf!("Luxwert einlernen{suffix}", "Learn lux level{suffix}")).clicked() {
                            let mut st = IrSettings { lux1: IrLux::NoChange, time1: IrTime::NoChange, lux2: IrLux::NoChange, time2: IrTime::NoChange };
                            if ch == 1 {
                                st.lux1 = IrLux::Learn;
                            } else {
                                st.lux2 = IrLux::Learn;
                            }
                            cmd = Some((tr("Luxwert einlernen", "Learn lux level"), pr::settings_steps(s, &st)));
                        }
                    }
                    if ui.add(egui::Button::new(RichText::new(tr("Werkseinstellungen", "Factory settings")).color(CORAL))).clicked() {
                        cmd = Some((tr("Werkseinstellungen", "Factory settings"), pr::command_steps(s, IrCmd::FactoryReset)));
                    }
                });
            });
        });
        if let Some((l, st)) = cmd {
            self.run(l, st);
        }
        ui.add_space(8.0);
        if let Some(d) = self.dongle.clone() {
            card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(tr("Adapter", "Adapter")).size(18.0).strong());
                ui.label(RichText::new(trf!("{} {} · Seriennr. {} · Produkt {} · Software {}", "{} {} · Serial no. {} · Product {} · Software {}", d.manufacturer, d.model, d.serial, d.firmware, d.software)).small().color(MUTED()));
                if let Some(a) = d.ambient {
                    ui.label(RichText::new(trf!("Umgebungslicht-Messwert: {a}", "Ambient light reading: {a}")).small().color(MUTED()));
                }
                ui.horizontal_wrapped(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.rename).desired_width(ui.available_width().min(200.0)));
                    if ui.button(tr("Adapter umbenennen", "Rename adapter")).clicked() && !self.rename.trim().is_empty() {
                        self.requests.push(Cmd::WriteTo(pr::DEVICE_NAME, self.rename.trim().as_bytes().to_vec()));
                    }
                });
            });
            ui.add_space(8.0);
        }
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(tr("Gesendete Telegramme", "Sent telegrams")).size(18.0).strong());
            if self.log.is_empty() {
                ui.label(RichText::new(tr("Noch nichts gesendet.", "Nothing sent yet.")).color(MUTED()));
            }
            for l in self.log.iter().rev().take(12) {
                ui.label(RichText::new(l).monospace().color(MUTED()));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adapter_search_hides_other_devices() {
        let none: Vec<(u16, Vec<u8>)> = Vec::new();
        // the IR gateway service or the adapter used last time: shown
        assert!(adapter_like(&[pr::IRGATE_SERVICE], "AA:BB:CC:00:11:22", "", &none, ""));
        assert!(adapter_like(&[], "AA:BB:CC:00:11:22", "", &none, "aa:bb:cc:00:11:22"));
        // any other Bluetooth device (phone, headphones …): hidden
        assert!(!adapter_like(&[], "AA:BB:CC:00:11:22", "Kopfhörer", &none, ""));
        // a Bluetooth detector of the manufacturer: hidden (not an adapter)
        let mut d = vec![0x10, 0xB9, 0xF7, 0x0F, 0x57, 0x34, 5];
        let mut name = b"Buero 1".to_vec();
        name.resize(14, 0);
        d.extend_from_slice(&name);
        d.extend_from_slice(&[0, 1, 0]);
        d.resize(24, 0);
        assert!(!adapter_like(&[], "10:B9:F7:0F:57:34", "", &[(0x0059, d)], ""));
        assert!(!adapter_like(&[], "10:B9:F7:0F:57:35", "Niko Boot", &none, ""));
        // the manufacturer's address range without a detector advert: shown
        assert!(adapter_like(&[], "10:B9:F7:22:33:44", "IR", &none, ""));
    }
}
