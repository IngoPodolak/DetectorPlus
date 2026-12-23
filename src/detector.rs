// The detector configuration tool, rebuilt as one module of the hub.
// All option lists, defaults and rules come from MECHANICS.md (sources are
// the original's .NET types/methods). Bluetooth is replaced by the demo
// sensors the original also ships (Niko.DemoSensors / BleClientDemo).

use crate::flows::{Block, Flow, FlowMsg};
use crate::graphics;
use crate::i18n::tr;
use crate::pages::{AppRequest, PageCtx, Pages};
use crate::sensor::{DemoSensor, SensorData};
use crate::theme::*;
use eframe::egui::{self, Align2, Color32, FontId, RichText, Sense, pos2, vec2};
use std::sync::{Arc, Mutex};

// ---------------------------------------------------------------- data ----

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Master230,
    Slave230,
    DaliStandard,
    DaliBms,
    DaliComfort,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Master230 => tr("230 V Master", "230 V master"),
            Kind::Slave230 => tr("230 V Nebenmelder", "230 V secondary detector"),
            Kind::DaliStandard => tr("DALI-2 Master Standard", "DALI-2 master standard"),
            Kind::DaliBms => tr("DALI-2 Nebenmelder / GLT", "DALI-2 secondary detector / BMS"),
            Kind::DaliComfort => tr("DALI-2 Master Komfort", "DALI-2 master comfort"),
        }
    }
    /// Wording of the original's detector list ("P41MR, 230 V detector, secondary detector").
    pub fn list_label(self, short: &str, channels: u8) -> String {
        match self {
            Kind::Master230 => {
                let ch = if channels > 1 { tr("Kanäle", "channels") } else { tr("Kanal", "channel") };
                trf!("{short}, 230-V-Melder, {} {}, Master", "{short}, 230 V detector, {} {}, master", channels, ch)
            }
            Kind::Slave230 => trf!("{short}, 230-V-Melder, Nebenmelder", "{short}, 230 V detector, secondary detector"),
            Kind::DaliStandard | Kind::DaliComfort => trf!("{short}, DALI-2, Master", "{short}, DALI-2, master"),
            Kind::DaliBms => trf!("{short}, DALI-2, Nebenmelder und GLT", "{short}, DALI-2, secondary detector and BMS"),
        }
    }
    pub fn is_dali(self) -> bool {
        matches!(self, Kind::DaliStandard | Kind::DaliBms | Kind::DaliComfort)
    }
    pub fn color(self) -> Color32 {
        match self {
            Kind::Master230 => AMBER,
            Kind::Slave230 => SKY,
            Kind::DaliStandard => GREEN,
            Kind::DaliBms => VIOLET,
            Kind::DaliComfort => CORAL,
        }
    }
    /// Dashboard tabs per detector kind (SensorModelFactory.Get*TitleAndCategories).
    pub fn tabs(self, channels: u8) -> Vec<Tab> {
        let _ = channels;
        match self {
            Kind::Master230 => vec![Tab::Channels, Tab::Buttons, Tab::FineTuning, Tab::Functions, Tab::Info],
            Kind::Slave230 | Kind::DaliBms => vec![Tab::FineTuning, Tab::Info],
            Kind::DaliStandard => vec![Tab::DaliSettings, Tab::FineTuning, Tab::Buttons, Tab::Info],
            Kind::DaliComfort => vec![Tab::DaliSettings, Tab::FineTuning, Tab::Buttons, Tab::Functions, Tab::Info],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Channels,
    DaliSettings,
    FineTuning,
    Buttons,
    Functions,
    Info,
    WalkTest,
}

impl Tab {
    fn label(self) -> &'static str {
        match self {
            Tab::Channels => tr("Kanäle", "Channels"),
            Tab::DaliSettings => tr("Einstellungen", "Settings"),
            Tab::FineTuning => tr("Feinabstimmung", "Fine tuning"),
            Tab::Buttons => tr("Taster", "Buttons"),
            Tab::Functions => tr("Funktionen", "Functions"),
            Tab::Info => "Info",
            Tab::WalkTest => tr("Gehtest", "Walk test"),
        }
    }
    /// Line under the tabs, like the original's "Define the settings for the detector".
    fn subtitle(self) -> &'static str {
        match self {
            Tab::Channels | Tab::DaliSettings => tr("Lege die Einstellungen für den Melder fest", "Define the settings for the detector"),
            Tab::FineTuning => tr("Wähle die Einstellung, die du feinabstimmen möchtest", "Choose the setting you want to fine-tune"),
            Tab::Buttons => tr("Lege fest, was die Taster bewirken", "Define what the buttons do"),
            Tab::Functions => tr("Wähle eine Zusatzfunktion des Melders", "Choose an additional function of the detector"),
            Tab::Info | Tab::WalkTest => "",
        }
    }
}

// Option lists (seconds unless noted)
pub const TIMER_230: [u32; 21] = [15, 30, 120, 300, 600, 900, 1200, 1500, 1800, 2100, 2400, 2700, 3000, 3300, 3600, 4500, 5400, 7200, 65533, 65534, 65535];
pub const TIMER_DALI: [u32; 18] = [30, 120, 300, 600, 900, 1200, 1500, 1800, 2100, 2400, 2700, 3000, 3300, 3600, 4500, 5400, 7200, 65535];
pub const HVAC_ON: [u32; 6] = [0, 60, 120, 180, 240, 300];
pub const HVAC_OFF: [u32; 17] = [60, 120, 300, 600, 900, 1200, 1500, 1800, 2100, 2400, 2700, 3000, 3300, 3600, 4500, 5400, 7200];
pub const LUX: [u32; 13] = [20, 50, 100, 150, 200, 300, 400, 500, 750, 1000, 1500, 2000, 65535];
pub const LIGHT_LEVELS: [u8; 12] = [0, 1, 10, 20, 30, 40, 50, 60, 70, 80, 90, 100];
pub const FADE_TIME_S: [f32; 15] = [0.7, 1.0, 1.4, 2.0, 2.8, 4.0, 5.7, 8.0, 11.3, 16.0, 22.6, 32.0, 45.3, 64.0, 90.5];
pub const FADE_RATE: [f32; 15] = [358.0, 253.0, 179.0, 127.0, 89.4, 63.3, 44.7, 31.6, 22.4, 15.8, 11.2, 7.9, 5.6, 4.0, 2.8];
pub fn sens_names() -> [&'static str; 5] {
    [tr("Aus", "Off"), tr("Minimum", "Minimum"), tr("Niedrig", "Low"), tr("Hoch", "High"), tr("Maximum", "Maximum")]
}
pub const WALKTEST_LIGHT_ON_S: f64 = 5.0;
pub const NAME_MAX: usize = 13;
/// Calm list of real detectors (rebuild choice, not from the original).
const CALM_SMOOTH_S: f32 = 4.0;
const CALM_RESORT_S: f64 = 4.0;
const CALM_MARGIN_DB: f32 = 6.0;

pub fn fmt_duration(s: u32) -> String {
    match s {
        0 => tr("Deaktiviert", "Disabled").into(),
        65533 => tr("Impuls alle 20 s", "Pulse every 20 s").into(),
        65534 => tr("Impuls jede Minute", "Pulse every minute").into(),
        65535 => tr("Unendlich", "Infinite").into(),
        s if s < 60 => format!("{s} s"),
        s => format!("{} min", s / 60),
    }
}

pub fn fmt_lux(l: u32) -> String {
    if l == 65535 { tr("Keine Tageslichtsteuerung", "No daylight control").into() } else { format!("{l} lx") }
}

/// Radius share of the nominal range for a sensitivity step (estimated).
pub fn sens_scale(s: u8) -> f32 {
    match s {
        0 => 0.0,
        1 => 0.45,
        2 => 0.65,
        3 => 0.85,
        _ => 1.0,
    }
}

#[derive(Clone, PartialEq)]
pub struct Channel {
    pub off_delay: u32,
    pub lux: u32,
    pub off_above_lux: bool,
    pub manual_on: bool, // BehaviourEnum: 0 auto, 1 manual
    pub hvac: bool,      // channel 2 function: Lighting=0, HVAC=1
    pub hvac_on_delay: u32,
    pub hvac_off_delay: u32,
}

#[derive(Clone, PartialEq)]
pub struct Config {
    pub name: String,
    pub pin: Option<String>,
    pub sens: [u8; 3],
    pub sens_all: bool,
    pub channels: Vec<Channel>,
    pub comm_id: u8,
    pub button_only_on: bool,
    pub button_channel: u8,
    pub hold_ms: u32,
    pub dali_buttons: [usize; 4],
    pub presence_level: u8,
    pub absence_level: u8,
    pub dali_max: u8,
    pub dali_min: u8,
    pub dali_power_on: Option<u8>, // None = remember last level (255)
    pub dali_sysfail: u8,
    pub fade_time: usize, // 0 = none, 1..=15
    pub fade_rate: usize, // 1..=15
    pub standby_delay: u32,
    pub orientation_level: u8,
    pub night_mode: bool,
    pub night_presence: u32,
    pub night_no_presence: u32,
    pub scenes: Vec<u8>,
    pub tw_presets: [(u32, u32); 4],
    pub hcl: [(u32, u32); 24],
}

impl Config {
    pub fn demo(model: &Model) -> Self {
        let dali = model.kind.is_dali();
        let ch = Channel {
            off_delay: if dali { 900 } else { 300 },
            lux: if dali { 300 } else { 500 },
            off_above_lux: true, // CFG_ZONE_COMMON_FUNC1 = 114 has bit 2 set
            manual_on: false,
            hvac: false,
            hvac_on_delay: 0,
            hvac_off_delay: 600,
        };
        let mut channels = vec![ch.clone()];
        if model.channels > 1 {
            channels.push(Channel { hvac: true, ..ch });
        }
        Config {
            name: model.article.to_string(),
            pin: if model.locked { Some("0000".into()) } else { None },
            sens: [3, 3, 3],
            sens_all: true,
            channels,
            comm_id: 0,
            button_only_on: false,
            button_channel: 1,
            hold_ms: 500,
            dali_buttons: [0, 0, 5, 6],
            presence_level: if dali { 40 } else { 20 },
            absence_level: 20,
            dali_max: 100,
            dali_min: 1,
            dali_power_on: Some(100),
            dali_sysfail: 100,
            fade_time: 5,
            fade_rate: 7,
            standby_delay: 300,
            orientation_level: 10,
            night_mode: false,
            night_presence: 300,
            night_no_presence: 65535,
            scenes: vec![80, 50, 20],
            tw_presets: [(0, 0); 4],
            hcl: [(2700, 20); 24],
        }
    }
}

impl Model {
    pub fn list_label(&self) -> String {
        self.kind.list_label(self.short, self.channels)
    }
    /// Mounting type in the language shown (`mount` itself stays German data).
    pub fn mount_text(&self) -> &'static str {
        crate::catalog::mount_text(self.mount)
    }
}

#[derive(Clone)]
pub struct Model {
    /// ShortId 1..49 as sent in the advertisement (sensorSourceBLE.json).
    pub short_id: u8,
    pub article: &'static str,
    pub short: &'static str,
    pub kind: Kind,
    pub channels: u8,
    pub range_m: u32,
    pub mount: &'static str,
    pub motion: bool,
    pub locked: bool,
}

pub struct Device {
    pub model: Model,
    pub mac: String,
    pub rssi: i32,
    pub saved: Config,
    pub edit: Config,
    pub appear_at: f64,
    /// Application firmware version shown in Info and the update list.
    pub fw_app: String,
    /// Set for a real detector connected over Bluetooth.
    pub real: Option<RealLink>,
    /// Everything the detector stores (sensor.rs), as last confirmed.
    pub data: SensorData,
    /// Demo detectors: the simulated detector that answers the jobs.
    pub sim: Option<Arc<Mutex<DemoSensor>>>,
}

/// What the app keeps about a connected real detector.
#[derive(Clone)]
pub struct RealLink {
    pub boot: String,
    pub actor: String,
    pub sw_text: String,
}

/// Model of a scanned detector: by article number (older advertisement) or
/// by ShortId (BleAdapter::GetBleDevice / FilterByProductNumber).
/// "10b9f714f760", "10-B9-F7-14-F7-60" … → "10:B9:F7:14:F7:60"; None unless 12 hex digits.
pub fn normalize_mac(s: &str) -> Option<String> {
    let hex: String = s.chars().filter(|c| c.is_ascii_hexdigit()).map(|c| c.to_ascii_uppercase()).collect();
    let rest = s.chars().filter(|c| !c.is_ascii_hexdigit() && !matches!(c, ':' | '-' | ' ' | '.')).count();
    if hex.len() != 12 || rest > 0 {
        return None;
    }
    Some(hex.as_bytes().chunks(2).map(|c| String::from_utf8_lossy(c).to_string()).collect::<Vec<_>>().join(":"))
}

pub fn model_of(a: &crate::niko::Advert) -> Option<Model> {
    if !a.article.is_empty() {
        return crate::catalog::by_article(&a.article);
    }
    crate::catalog::by_short_id(a.short_id)
}

/// Demo mode: every one of the 49 Bluetooth models (catalog.rs).
fn demo_models() -> Vec<Model> {
    let mut v = crate::catalog::all();
    // one locked detector to show the PIN flow (P42MR 2 channels, estimated)
    if let Some(m) = v.iter_mut().find(|m| m.short_id == 5) {
        m.locked = true;
    }
    v
}

// --------------------------------------------------------------- state ----

#[derive(PartialEq)]
enum Screen {
    Scan,
    Pin(usize),
    /// PIN entry before connecting a real, PIN-protected detector.
    RealPin,
    Dashboard(usize),
}

/// Detail page opened from a settings card (the original opens one page per
/// setting, with a back arrow and a "Done" button).
#[derive(Clone, Copy, PartialEq)]
enum Detail {
    Channel(usize),
    Lux,
    Sensitivity,
}

impl Detail {
    fn title(self) -> String {
        match self {
            Detail::Channel(c) => trf!("Kanal {}", "Channel {}", c + 1),
            Detail::Lux => tr("Luxwert", "Lux level").into(),
            Detail::Sensitivity => tr("Empfindlichkeit", "Sensitivity").into(),
        }
    }
    /// Help topic (help.rs finds it by German title words, so always the German title).
    fn help_key(self) -> &'static str {
        let de = match self {
            Detail::Channel(c) => format!("Kanal {}", c + 1),
            Detail::Lux => "Luxwert".to_string(),
            Detail::Sensitivity => "Empfindlichkeit".to_string(),
        };
        crate::help::key_for_title(&de)
    }
    fn intro(self) -> &'static str {
        match self {
            Detail::Channel(_) => tr("Lege fest, wann der Kanal einschaltet und wie lange er nachläuft.", "Define when the channel switches on and how long it stays on."),
            Detail::Lux => tr("Unterhalb dieses Luxwerts schaltet der Melder das Licht ein.", "The detector switches the light on below this lux level."),
            Detail::Sensitivity => tr("Stelle die Empfindlichkeit für jeden Sektor des Erfassungsbereichs ein.", "Set the sensitivity for each sector of the detection area."),
        }
    }
}

pub struct LogLine {
    pub t: f64,
    pub text: String,
}

pub struct DetectorTool {
    pub devices: Vec<Device>,
    screen: Screen,
    scan_started: f64,
    tab: Tab,
    pin_input: String,
    pin_error: bool,
    pub templates: Vec<(String, Kind, Config)>,
    pub log: Vec<LogLine>,
    status: Option<(String, bool, f64)>,
    walk: WalkTest,
    filter_bt: bool,
    selected: Option<usize>,
    /// Bluetooth commands for the app to forward to the radio thread.
    pub requests: Vec<crate::ble::Cmd>,
    pub real_found: Vec<crate::ble::Found>,
    pub real_status: String,
    /// also list Bluetooth devices that are not recognised as detectors
    show_unknown: bool,
    /// connect by hand: MAC text, index into catalog::all(), optional PIN
    manual_mac: String,
    manual_model: usize,
    manual_pin: String,
    /// MAC to connect to as soon as it shows up in the scan
    pending_mac: Option<String>,
    /// Real detector being connected: (scan entry, advertisement, model, PIN).
    real_target: Option<(crate::ble::Found, crate::niko::Advert, Model, Option<String>)>,
    real_selected: Option<String>,
    real_busy: Option<String>,
    /// Calm list: order of the real detectors, smoothed signal per detector,
    /// time of the last re-sort and of the last frame.
    real_order: Vec<String>,
    real_rssi: std::collections::HashMap<String, f32>,
    real_sorted_at: f64,
    real_last_t: f64,
    pub configured: Vec<String>,
    detail: Option<Detail>,
    tools_open: bool,
    /// "Meldernamen zuweisen" is shown first (detector without a name)
    name_prompt: bool,
    fw_path: String,
    fw_result: Option<Result<crate::cyacd::Report, String>>,
    // ---- jobs (flows.rs) and the settings page modules
    clock: f64,
    flow_tx: std::sync::mpsc::Sender<FlowMsg>,
    flow_rx: std::sync::mpsc::Receiver<FlowMsg>,
    /// Running job: (op, text, progress) and the device it belongs to.
    busy: Option<(String, String, f32)>,
    busy_dev: Option<usize>,
    /// Jobs finished since the last frame.
    done: Vec<(String, Result<(), String>)>,
    jobs: Vec<(String, Flow, SensorData)>,
    page_toast: Option<(String, bool)>,
    /// Requests from the pages to the app (manual, firmware page …).
    pub app_requests: Vec<AppRequest>,
    pub logged_in: bool,
    dali: crate::page_dali::DaliPages,
    buttons: crate::page_buttons::ButtonPages,
    funcs: crate::page_functions::FunctionPages,
    tools: crate::page_tools::ToolPages,
}

#[derive(Default)]
struct WalkTest {
    running: bool,
    t0: f64,
    light_until: f64,
    detections: u32,
    was_inside: bool,
}

impl DetectorTool {
    pub fn new() -> Self {
        let mut devices: Vec<Device> = demo_models()
            .into_iter()
            .enumerate()
            .map(|(i, model)| {
                // demo: most run the previous version, some are current already;
                // DALI Comfort runs 02.34 so every Comfort function is shown
                let fw_app: String = if model.kind == Kind::DaliComfort { "0234".into() } else if i % 4 == 3 { "0219".into() } else { "0218".into() };
                let data = crate::sensor::demo_data(model.kind, model.channels, fw_app.parse().unwrap_or(218), model.range_m >= 14 && !model.motion);
                let mut cfg = Config::demo(&model);
                crate::niko::config_from_bytes(&data.uc, model.kind, model.channels, &mut cfg);
                Device {
                    mac: format!("10:B9:F7:{:02X}:{:02X}:{:02X}", 0x30 + i, (i * 37) % 256, (i * 91 + 17) % 256),
                    rssi: -48 - ((i as i32 * 23) % 45),
                    saved: cfg.clone(),
                    edit: cfg,
                    appear_at: 0.25 + i as f64 * 0.05,
                    fw_app,
                    real: None,
                    sim: Some(Arc::new(Mutex::new(DemoSensor::new(data.clone())))),
                    data,
                    model,
                }
            })
            .collect();
        // identical articles get "-1", "-2" … like the original's demo list (353-751421-1)
        let mut seen: std::collections::HashMap<&'static str, u32> = Default::default();
        for d in devices.iter_mut() {
            let n = seen.entry(d.model.article).or_insert(0);
            if *n > 0 {
                d.saved.name = format!("{}-{}", d.model.article, n);
                d.edit.name = d.saved.name.clone();
            }
            *n += 1;
        }
        let (flow_tx, flow_rx) = std::sync::mpsc::channel();
        DetectorTool {
            devices,
            screen: Screen::Scan,
            scan_started: -1.0,
            tab: Tab::Info,
            pin_input: String::new(),
            pin_error: false,
            templates: Vec::new(),
            log: Vec::new(),
            status: None,
            walk: WalkTest::default(),
            filter_bt: true,
            selected: None,
            requests: Vec::new(),
            real_found: Vec::new(),
            real_status: tr("Suche wird gestartet…", "Starting search…").into(),
            show_unknown: false,
            manual_mac: String::new(),
            manual_model: 0,
            manual_pin: String::new(),
            pending_mac: None,
            real_target: None,
            real_selected: None,
            real_busy: None,
            real_order: Vec::new(),
            real_rssi: Default::default(),
            real_sorted_at: 0.0,
            real_last_t: 0.0,
            configured: Vec::new(),
            detail: None,
            tools_open: false,
            name_prompt: false,
            fw_path: String::new(),
            fw_result: None,
            clock: 0.0,
            flow_tx,
            flow_rx,
            busy: None,
            busy_dev: None,
            done: Vec::new(),
            jobs: Vec::new(),
            page_toast: None,
            app_requests: Vec::new(),
            logged_in: false,
            dali: Default::default(),
            buttons: Default::default(),
            funcs: Default::default(),
            tools: Default::default(),
        }
    }

    // ------------------------------------------------------------ jobs ----

    /// Start the queued jobs of the open detector: demo detectors answer on a
    /// worker thread, real ones through the Bluetooth thread.
    fn start_jobs(&mut self, ctx: &egui::Context) {
        let Screen::Dashboard(i) = self.screen else {
            self.jobs.clear();
            return;
        };
        for (op, flow, data) in std::mem::take(&mut self.jobs) {
            if self.busy.is_some() {
                break;
            }
            self.busy = Some((op.clone(), tr("Bitte warten…", "Please wait…").into(), 0.0));
            self.busy_dev = Some(i);
            match (&self.devices[i].real, &self.devices[i].sim) {
                (Some(_), _) => self.requests.push(crate::ble::Cmd::DetFlow { op, flow, data }),
                (None, Some(sim)) => crate::flows::spawn_demo(sim.clone(), op, flow, data, self.flow_tx.clone(), ctx.clone()),
                (None, None) => {
                    self.busy = None;
                    self.done.push((op, Err(tr("Kein Melder verbunden.", "No detector connected.").into())));
                }
            }
        }
    }

    fn poll_jobs(&mut self) {
        while let Ok(m) = self.flow_rx.try_recv() {
            self.on_flow(m);
        }
    }

    /// Bring the Config used by the older pages in line with the bytes;
    /// unsaved edits there stay as they are.
    fn sync_config(&mut self, i: usize) {
        let d = &mut self.devices[i];
        let dirty = d.edit != d.saved;
        let (kind, ch) = (d.model.kind, d.model.channels);
        crate::niko::config_from_bytes(&d.data.uc, kind, ch, &mut d.saved);
        if !dirty {
            d.edit = d.saved.clone();
        }
    }

    /// True while the detector list is shown (the app then shows the project
    /// title and the Bluetooth® / IR tabs above it).
    pub fn in_list(&self) -> bool {
        self.screen == Screen::Scan
    }

    /// Used by the `--page` start option to open a given tab directly.
    pub fn open_tab(&mut self, idx: usize, tab: &str) {
        self.open_first_dashboard(idx);
        self.tab = match tab {
            "fine" => Tab::FineTuning,
            "walk" => {
                self.walk = WalkTest { running: true, t0: 0.0, ..Default::default() };
                Tab::WalkTest
            }
            "functions" => Tab::Functions,
            "dali" => Tab::DaliSettings,
            "info" => Tab::Info,
            "channel" => {
                self.detail = Some(Detail::Channel(0));
                Tab::Channels
            }
            "sens" => {
                self.detail = Some(Detail::Sensitivity);
                Tab::FineTuning
            }
            _ => self.tab,
        };
    }

    /// The app's back button: close the open page, then the detector.
    /// Returns false when the detector list is shown already.
    pub fn back(&mut self) -> bool {
        if self.name_prompt {
            self.name_prompt = false;
            return true;
        }
        if self.tools_open {
            self.tools_open = false;
            return true;
        }
        match self.screen {
            Screen::Scan => {
                if self.selected.is_some() || self.real_selected.is_some() {
                    self.selected = None;
                    self.real_selected = None;
                    return true;
                }
                false
            }
            Screen::Pin(_) | Screen::RealPin => {
                self.real_target = None;
                self.screen = Screen::Scan;
                true
            }
            Screen::Dashboard(i) => {
                let open_mod = self.dali.is_open() || self.buttons.is_open() || self.funcs.is_open() || self.tools.is_open();
                if self.tools_open {
                    self.tools_open = false;
                } else if open_mod {
                    self.reset_pages();
                } else if self.detail.is_some() {
                    self.detail = None;
                } else if self.tab == Tab::WalkTest {
                    self.walk.running = false;
                    self.tab = Tab::Info;
                } else {
                    self.close_detector(i);
                }
                true
            }
        }
    }

    /// Show the live walk-test view of the open detector.
    pub fn show_walk(&mut self) {
        if let Screen::Dashboard(_) = self.screen {
            self.reset_pages();
            self.detail = None;
            if self.tab != Tab::WalkTest {
                self.walk = WalkTest { running: true, t0: self.clock, ..Default::default() };
            }
            self.tab = Tab::WalkTest;
        }
    }

    /// `--page x:<key>` (DALI Comfort), `xstd:<key>` (DALI Standard) or
    /// `x230:<key>` (230 V master, 2 channels): open that page directly.
    /// A key naming a tab ("tab:Buttons" …) only selects the tab.
    pub fn open_route(&mut self, spec: &str) -> bool {
        let Some((kind, key)) = spec.split_once(':') else { return false };
        let pick = |d: &Device| match kind {
            "x" => d.model.kind == Kind::DaliComfort,
            "xstd" => d.model.kind == Kind::DaliStandard,
            "x230" => d.model.kind == Kind::Master230 && d.model.channels > 1,
            "x230s" => d.model.kind == Kind::Master230,
            "xbms" => d.model.kind == Kind::DaliBms,
            _ => false,
        };
        let Some(i) = self.devices.iter().position(pick) else { return false };
        self.open_first_dashboard(i);
        if key == "werkzeuge" {
            // the round tools menu, opened
            self.tools_open = true;
        } else if key == "name" {
            self.devices[i].edit.name.clear();
            self.name_prompt = true;
        } else if let Some(t) = key.strip_prefix("tab:") {
            if let Some(tab) = self.devices[i].model.kind.tabs(self.devices[i].model.channels).into_iter().find(|t2| format!("{t2:?}").eq_ignore_ascii_case(t)) {
                self.tab = tab;
            }
        } else if !key.is_empty() {
            self.open_page(i, key);
        }
        true
    }

    pub fn open_first_dashboard(&mut self, idx: usize) {
        self.screen = Screen::Dashboard(idx);
        self.detail = None;
        self.tools_open = false;
        self.name_prompt = false;
        self.reset_pages();
        self.tab = self.devices[idx].model.kind.tabs(self.devices[idx].model.channels)[0];
    }

    fn telegram(&mut self, now: f64, ty: u16, name: &str) {
        self.log.push(LogLine { t: now, text: trf!("→ Telegramm {ty} ({name})", "→ Telegram {ty} ({name})") });
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let now = ui.input(|i| i.time);
        self.clock = now;
        if self.scan_started < 0.0 {
            self.scan_started = now;
        }
        self.poll_jobs();
        match self.screen {
            Screen::Scan => self.scan_ui(ui, now),
            Screen::Pin(i) => self.pin_ui(ui, i, now),
            Screen::RealPin => self.real_pin_ui(ui),
            Screen::Dashboard(i) => self.dashboard_ui(ui, i, now),
        }
        self.done.clear();
        let ctx = ui.ctx().clone();
        self.start_jobs(&ctx);
        if self.busy.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    /// Ask for the PIN of a protected real detector, then connect with it.
    fn real_pin_ui(&mut self, ui: &mut egui::Ui) {
        ui.add_space(40.0);
        let name = self.real_target.as_ref().map(|t| t.2.list_label()).unwrap_or_default();
        ui.vertical_centered(|ui| {
            card_frame().show(ui, |ui| {
                ui.set_width(380.0);
                ui.vertical_centered(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 20.0, CARD_HI());
                    graphics::lock(ui.painter(), r.center(), AMBER);
                    ui.label(title(tr("Melder entsperren", "Unlock detector"), 24.0));
                    ui.label(RichText::new(trf!("{name} ist mit einem PIN-Code geschützt.", "{name} is protected with a PIN code.")).color(MUTED()));
                    ui.add_space(8.0);
                    let r = ui.add(egui::TextEdit::singleline(&mut self.pin_input).hint_text(tr("Vierstelliger PIN-Code", "Four-digit PIN code")).password(true).desired_width(180.0).horizontal_align(egui::Align::Center));
                    self.pin_input.retain(|c| c.is_ascii_digit());
                    self.pin_input.truncate(4);
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.button(tr("Abbrechen", "Cancel")).clicked() {
                            self.real_target = None;
                            self.screen = Screen::Scan;
                        }
                        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if ui.add_enabled(self.pin_input.len() == 4, pill(tr("Verbinden", "Connect")).min_size(vec2(160.0, 40.0))).clicked() || (enter && self.pin_input.len() == 4) {
                            let pin = self.pin_input.clone();
                            if let Some(t) = self.real_target.as_mut() {
                                t.3 = Some(pin.clone());
                                self.requests.push(crate::ble::Cmd::DetConnect { id: t.0.id.clone(), pin: pin.parse().ok() });
                                self.real_busy = Some(tr("Verbinde…", "Connecting…").into());
                            }
                            self.screen = Screen::Scan;
                        }
                    });
                });
            });
        });
    }

    /// Progress and results of jobs (flows.rs).
    fn on_flow(&mut self, m: FlowMsg) {
        let now = self.clock;
        match m {
            FlowMsg::Progress { op, text, frac } => {
                if let Some(b) = self.busy.as_mut() {
                    if b.0 == op {
                        b.1 = text;
                        b.2 = frac;
                    }
                }
            }
            FlowMsg::Done { op, result } => {
                let dev = self.busy_dev.take().filter(|&i| i < self.devices.len());
                self.busy = None;
                match (result, dev) {
                    (Ok(data), Some(i)) => {
                        self.devices[i].data = data;
                        self.sync_config(i);
                        match op.as_str() {
                            "load" => {
                                let d = &mut self.devices[i];
                                let (kind, ch) = (d.model.kind, d.model.channels);
                                crate::niko::config_from_bytes(&d.data.uc, kind, ch, &mut d.saved);
                                d.edit = d.saved.clone();
                                self.log.push(LogLine { t: now, text: tr("← Melderdaten gelesen", "← Detector data read").into() });
                            }
                            "transfer" => {
                                let d = &mut self.devices[i];
                                let new_name = d.edit.name.clone();
                                let rename = new_name != d.saved.name;
                                let keep = d.saved.name.clone();
                                d.saved = d.edit.clone();
                                d.saved.name = keep;
                                self.status = Some((tr("Einstellungen übertragen (ACK).", "Settings transferred (ACK).").into(), true, now));
                                self.log.push(LogLine { t: now, text: "← ACK".into() });
                                if rename {
                                    let payload = crate::niko::name_payload(d.model.short_id, &new_name);
                                    let data = d.data.clone();
                                    self.jobs.push(("rename".into(), Flow::Send { ty: crate::niko::T_SET_NAME, payload, reply: Some(crate::niko::T_SET_NAME + 1) }, data));
                                }
                                let n = self.devices[i].saved.name.clone();
                                if !self.configured.contains(&n) {
                                    self.configured.push(n);
                                }
                            }
                            "rename" => {
                                let d = &mut self.devices[i];
                                d.saved.name = d.edit.name.clone();
                                self.status = Some((tr("Name übertragen.", "Name transferred.").into(), true, now));
                            }
                            "pin_off" | "factory" => {
                                let d = &mut self.devices[i];
                                d.saved.pin = None;
                                d.edit.pin = None;
                            }
                            o if o.starts_with("pin:") => {
                                let d = &mut self.devices[i];
                                d.saved.pin = Some(o[4..].to_string());
                                d.edit.pin = d.saved.pin.clone();
                            }
                            _ => {}
                        }
                        // app-side event log (EventLogService): changes only
                        let quiet = ["load", "hvac8read", "mscount"].contains(&op.as_str()) || ["read", "scan", "learn", "query"].iter().any(|w| op.contains(w));
                        if !quiet {
                            // demo detectors are logged for this session only
                            crate::page_tools::log_event(&self.devices[i].saved.name, &crate::page_tools::event_text(&op), self.devices[i].sim.is_some());
                        }
                        self.done.push((op, Ok(())));
                    }
                    (Ok(_), None) => self.done.push((op, Ok(()))),
                    (Err(e), _) => {
                        self.log.push(LogLine { t: now, text: format!("← {op}: {e}") });
                        if op == "transfer" || op == "rename" || op == "load" {
                            self.status = Some((e.clone(), false, now));
                        }
                        self.done.push((op, Err(e)));
                    }
                }
            }
        }
    }

    /// Answers from a real detector (Bluetooth thread).
    pub fn on_det_event(&mut self, e: &crate::detble::DetEvent, now: f64) {
        use crate::detble::DetEvent;
        match e {
            DetEvent::Status(s) => self.real_busy = Some(s.clone()),
            DetEvent::Ready(info) => {
                self.real_busy = None;
                let Some((f, a, model, pin)) = self.real_target.clone() else { return };
                let mut cfg = Config::demo(&model);
                crate::niko::config_from_bytes(&info.config, model.kind, model.channels, &mut cfg);
                cfg.name = if a.name.is_empty() { model.article.to_string() } else { a.name.clone() };
                cfg.pin = pin;
                let mut data = SensorData::empty(model.kind);
                data.uc = info.config.clone();
                data.fw_app = info.app.parse().unwrap_or(0);
                data.sw_text = info.sw_text.clone();
                data.actor = info.actor.clone();
                let dev = Device {
                    data: data.clone(),
                    sim: None,
                    mac: if a.mac.is_empty() { f.address.clone() } else { a.mac.clone() },
                    rssi: f.rssi.unwrap_or(-70) as i32,
                    saved: cfg.clone(),
                    edit: cfg,
                    appear_at: 0.0,
                    fw_app: info.app.clone(),
                    real: Some(RealLink { boot: info.boot.clone(), actor: info.actor.clone(), sw_text: info.sw_text.clone() }),
                    model,
                };
                self.devices.retain(|d| d.real.is_none());
                self.devices.push(dev);
                let i = self.devices.len() - 1;
                // the list under Info starts fresh with this real detector
                // (no lines left over from demo detectors)
                self.log.clear();
                self.log.push(LogLine { t: now, text: trf!("← Melder verbunden, Firmware {}", "← Detector connected, firmware {}", info.sw_text) });
                self.walk = WalkTest::default();
                self.open_first_dashboard(i);
                // read everything else (profile, buttons, DALI bus …) like the original
                self.jobs.push(("load".into(), Flow::Load, data));
            }
            DetEvent::Result { op, ok, msg, data } => {
                let real = self.devices.iter().position(|d| d.real.is_some());
                if op == "connect" {
                    self.real_busy = None;
                    self.real_status = msg.clone();
                    self.screen = Screen::Scan;
                    return;
                }
                let Some(i) = real else { return };
                let d = &mut self.devices[i];
                if *ok {
                    if data.len() >= crate::sensor::UC_LEN {
                        d.data.uc = data.clone();
                    }
                    match op.as_str() {
                        "config" => {
                            let name_changed = d.edit.name != d.saved.name;
                            let keep_name = d.saved.name.clone();
                            d.saved = d.edit.clone();
                            if name_changed {
                                d.saved.name = keep_name;
                                self.requests.push(crate::ble::Cmd::DetRename { short_id: d.model.short_id, name: d.edit.name.clone() });
                            }
                            self.status = Some((tr("Einstellungen übertragen (ACK).", "Settings transferred (ACK).").into(), true, now));
                            let n = d.saved.name.clone();
                            if !self.configured.contains(&n) {
                                self.configured.push(n);
                            }
                        }
                        "rename" => {
                            d.saved.name = d.edit.name.clone();
                            self.status = Some((tr("Name übertragen.", "Name transferred.").into(), true, now));
                        }
                        "reset" => {
                            let mut c = d.saved.clone();
                            crate::niko::config_from_bytes(&d.data.uc, d.model.kind, d.model.channels, &mut c);
                            d.saved = c.clone();
                            d.edit = c;
                            self.status = Some((tr("Melder auf Werkseinstellungen zurückgesetzt.", "Detector reset to factory settings.").into(), true, now));
                        }
                        "pin" => {
                            d.saved.pin = d.edit.pin.clone();
                            self.status = Some((tr("PIN-Code geändert.", "PIN code changed.").into(), true, now));
                        }
                        _ => {}
                    }
                } else {
                    self.status = Some((msg.clone(), false, now));
                }
                self.log.push(LogLine { t: now, text: format!("← {op}: {}", if *ok { "ACK".to_string() } else { msg.clone() }) });
            }
            DetEvent::Closed => {}
            DetEvent::Flow(m) => self.on_flow(m.clone()),
        }
    }

    // ------------------------------------------------------------ scan ----
    /// Real Bluetooth detectors: anything that advertises the detector service
    /// (NikoBleDevice: 0003cdd0-0000-1000-8000-00805f9b0131).
    /// Real detectors, recognised from their advertisement like the original
    /// (manufacturer data with 10:B9:F7 + ShortId, or the article number).
    /// Keeps the list of real detectors calm: the signal is smoothed over a
    /// few seconds, the order is checked only every 4 s and two neighbours
    /// swap only when the lower one is clearly stronger (6 dB). While a
    /// detector is selected nothing moves; new detectors join at the end.
    fn calm_order(&mut self, list: &[(crate::ble::Found, crate::niko::Advert, Option<Model>)], now: f64) {
        let dt = (now - self.real_last_t).clamp(0.0, 1.0) as f32;
        self.real_last_t = now;
        let k = 1.0 - (-dt / CALM_SMOOTH_S).exp();
        for (f, _, _) in list {
            let key = format!("{:?}", f.id);
            let r = f.rssi.unwrap_or(-100) as f32;
            let s = self.real_rssi.entry(key.clone()).or_insert(r);
            *s += (r - *s) * k;
            if !self.real_order.contains(&key) {
                // a new detector goes to where its signal belongs, unless one is selected
                let pos = if self.real_selected.is_some() {
                    self.real_order.len()
                } else {
                    let rssi = &self.real_rssi;
                    self.real_order.iter().position(|o| rssi.get(o).copied().unwrap_or(-100.0) < r).unwrap_or(self.real_order.len())
                };
                self.real_order.insert(pos, key);
            }
        }
        if self.real_selected.is_some() || now - self.real_sorted_at < CALM_RESORT_S {
            return;
        }
        self.real_sorted_at = now;
        let s = |o: &String| self.real_rssi.get(o).copied().unwrap_or(-100.0);
        let mut order = self.real_order.clone();
        for i in 1..order.len() {
            if s(&order[i]) > s(&order[i - 1]) + CALM_MARGIN_DB {
                order.swap(i, i - 1);
            }
        }
        self.real_order = order;
    }

    /// All other Bluetooth devices in range that are not recognised as a
    /// detector: name, address, signal and raw manufacturer data, so a detector
    /// with an unexpected advertisement can still be spotted.
    fn unknown_ui(&mut self, ui: &mut egui::Ui, known: &[(crate::ble::Found, crate::niko::Advert, Option<Model>)]) {
        let mut others: Vec<crate::ble::Found> = self.real_found.iter().filter(|f| !known.iter().any(|(k, _, _)| k.id == f.id)).cloned().collect();
        others.sort_by_key(|f| -(f.rssi.unwrap_or(-127) as i32));
        ui.add_space(10.0);
        ui.label(title(trf!("Weitere Bluetooth®-Geräte in Reichweite ({})", "More Bluetooth® devices in range ({})", others.len()), title_size(ui, 20.0)));
        ui.label(RichText::new(tr("Geräte, die nicht als Melder erkannt werden. Niko-Geräte (Adresse 10:B9:F7…) sind markiert.", "Devices not recognized as detectors. Niko devices (address 10:B9:F7…) are highlighted.")).color(MUTED()));
        ui.add_space(6.0);
        if others.is_empty() {
            ui.label(RichText::new(tr("Keine weiteren Geräte gefunden.", "No other devices found.")).color(MUTED()));
        }
        for f in others {
            let niko = f.address.to_uppercase().starts_with("10:B9:F7") || f.manufacturer.iter().any(|(_, d)| d.windows(3).any(|w| w == [0x10, 0xB9, 0xF7]));
            card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
                    graphics::detector_line_icon(ui.painter(), r.center(), if niko { AMBER_TEXT() } else { MUTED() }, f.rssi.unwrap_or(-90) as i32);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(if f.name.is_empty() { tr("(ohne Namen)", "(no name)") } else { f.name.as_str() }).size(17.0).color(TEXT()));
                        ui.label(RichText::new(format!("{} · {} dBm", f.address, f.rssi.unwrap_or(0))).color(MUTED()));
                        if niko {
                            ui.label(RichText::new(tr("Niko-Gerät – Werbedaten nicht als Melder erkannt", "Niko device – advertisement not recognized as a detector")).color(AMBER_TEXT()));
                        }
                        for (cid, d) in f.manufacturer.iter().take(2) {
                            let hex: Vec<String> = d.iter().take(26).map(|b| format!("{b:02X}")).collect();
                            ui.add(egui::Label::new(RichText::new(trf!("Hersteller 0x{cid:04X}: {}{}", "Manufacturer 0x{cid:04X}: {}{}", hex.join(" "), if d.len() > 26 { " …" } else { "" })).monospace().small().color(MUTED())).wrap());
                        }
                        if !f.services.is_empty() {
                            ui.label(RichText::new(trf!("{} Dienst(e)", "{} service(s)", f.services.len())).small().color(MUTED()));
                        }
                        let busy = self.real_busy.is_some();
                        if ui.add_enabled(!busy, egui::Button::new(RichText::new(tr("Verbinden", "Connect")).size(15.0)).fill(CARD_HI()).corner_radius(18.0).min_size(vec2(130.0, 34.0))).on_hover_text(tr("Mit dem oben gewählten Melder-Typ verbinden", "Connect using the detector type selected above")).clicked() {
                            let mac = crate::niko::advert_of(&f.name, &f.manufacturer).map(|a| a.mac).filter(|m| !m.is_empty()).unwrap_or(f.address.clone());
                            // known short ID in the advertisement: preselect that type
                            if let Some(a) = crate::niko::advert_of(&f.name, &f.manufacturer) {
                                if let Some(k) = crate::catalog::all().iter().position(|m| m.short_id == a.short_id) {
                                    self.manual_model = k;
                                }
                            }
                            self.manual_mac = mac.clone();
                            self.pending_mac = normalize_mac(&mac);
                        }
                    });
                });
            });
            ui.add_space(6.0);
        }
    }

    /// Connect by hand: MAC address, detector type and an optional PIN. Used for
    /// unknown devices and detectors whose advertisement is not recognised.
    fn manual_ui(&mut self, ui: &mut egui::Ui) {
        let models = crate::catalog::all();
        let phone = compact(ui);
        ui.add_space(10.0);
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(title(tr("Mit Gerät verbinden (MAC-Adresse)", "Connect to device (MAC address)"), title_size(ui, 20.0)));
            ui.label(RichText::new(tr("Für Melder, die nicht in der Liste erscheinen: MAC-Adresse eingeben oder unten bei einem Gerät „Verbinden“ wählen, dann den Melder-Typ angeben.", "For detectors that do not appear in the list: enter the MAC address or choose “Connect” on a device below, then select the detector type.")).color(MUTED()));
            ui.add_space(6.0);
            let field_w = |ui: &egui::Ui, max: f32| ui.available_width().clamp(100.0, max);
            ui.horizontal(|ui| {
                crate::widgets::form_label(ui, tr("MAC-Adresse", "MAC address"));
                let w = field_w(ui, 240.0);
                ui.add(egui::TextEdit::singleline(&mut self.manual_mac).hint_text("10:B9:F7:14:F7:60").background_color(CARD_HI()).desired_width(w));
            });
            ui.horizontal(|ui| {
                crate::widgets::form_label(ui, tr("Melder-Typ", "Detector type"));
                let cur = models.get(self.manual_model).map(|m| if phone { format!("{} · {}", m.short, m.article) } else { format!("{} · {}", m.list_label(), m.article) }).unwrap_or_default();
                let w = field_w(ui, 420.0);
                egui::ComboBox::from_id_salt("manual_model").width(w).height(360.0).selected_text(cur).show_ui(ui, |ui| {
                    for (k, m) in models.iter().enumerate() {
                        ui.selectable_value(&mut self.manual_model, k, format!("{} · {}", m.list_label(), m.article));
                    }
                });
            });
            ui.horizontal(|ui| {
                crate::widgets::form_label(ui, tr("PIN (falls gesetzt)", "PIN (if set)"));
                let w = field_w(ui, 140.0);
                ui.add(egui::TextEdit::singleline(&mut self.manual_pin).hint_text(tr("ohne PIN", "no PIN")).password(true).background_color(CARD_HI()).desired_width(w));
                self.manual_pin.retain(|c| c.is_ascii_digit());
                self.manual_pin.truncate(4);
            });
            ui.add_space(6.0);
            let mac = normalize_mac(&self.manual_mac);
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(mac.is_some() && self.real_busy.is_none(), pill(tr("Verbinden", "Connect"))).clicked() {
                    self.pending_mac = mac.clone();
                }
                if self.pending_mac.is_some() && ui.button(tr("Abbrechen", "Cancel")).clicked() {
                    self.pending_mac = None;
                }
            });
            if !self.manual_mac.trim().is_empty() && mac.is_none() {
                ui.label(RichText::new(tr("Bitte 12 Hex-Ziffern eingeben, z. B. 10:B9:F7:14:F7:60.", "Please enter 12 hex digits, e.g. 10:B9:F7:14:F7:60.")).color(CORAL));
            }
            if let Some(p) = &self.pending_mac {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new(trf!("Warte, bis {p} in Reichweite gefunden wird …", "Waiting for {p} to be found in range …")).color(AMBER_TEXT()));
                });
            }
        });
    }

    /// Start route: real detectors with the unknown-device list and manual connect open.
    /// Start option: the first demo detector is chosen (its frame turns).
    pub fn select_first(&mut self) {
        self.filter_bt = true;
        self.selected = Some(0);
    }

    /// Detector list with demo detectors (true) or real ones (false).
    pub fn set_demo(&mut self, demo: bool) {
        if self.filter_bt != demo && !demo {
            self.requests.push(crate::ble::Cmd::StartScan);
        }
        self.filter_bt = demo;
        self.selected = None;
    }

    pub fn open_unknown_list(&mut self) {
        self.filter_bt = false;
        self.show_unknown = true;
    }

    /// Connects as soon as the device with the entered MAC is in the scan.
    fn try_manual_connect(&mut self) {
        let Some(mac) = self.pending_mac.clone() else { return };
        if self.real_busy.is_some() {
            return;
        }
        let hit = self.real_found.iter().find(|f| {
            normalize_mac(&f.address).as_deref() == Some(mac.as_str()) || crate::niko::advert_of(&f.name, &f.manufacturer).map(|a| normalize_mac(&a.mac).as_deref() == Some(mac.as_str())).unwrap_or(false)
        });
        let Some(f) = hit.cloned() else { return };
        let Some(m) = crate::catalog::all().get(self.manual_model).cloned() else { return };
        self.pending_mac = None;
        let a = crate::niko::advert_of(&f.name, &f.manufacturer).unwrap_or(crate::niko::Advert { mac: mac.clone(), short_id: m.short_id, article: String::new(), name: f.name.clone(), network_id: 0, locked: false, boot: false });
        let pin = if self.manual_pin.len() == 4 { Some(self.manual_pin.clone()) } else { None };
        self.requests.push(crate::ble::Cmd::DetConnect { id: f.id.clone(), pin: pin.as_deref().and_then(|p| p.parse().ok()) });
        self.real_target = Some((f, a, m, pin));
        self.real_busy = Some(trf!("Verbinde mit {mac}…", "Connecting to {mac}…"));
    }

    fn real_ui(&mut self, ui: &mut egui::Ui, now: f64) {
        let busy = self.real_busy.clone();
        // status on its own line and wrapped, so a long message never makes
        // the page wider than the screen
        if let Some(b) = &busy {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.add(egui::Label::new(RichText::new(b).color(AMBER_TEXT())).wrap());
            });
        } else if !self.real_status.is_empty() {
            ui.add(egui::Label::new(RichText::new(&self.real_status).color(MUTED())).wrap());
        }
        ui.checkbox(&mut self.show_unknown, tr("Unbekannte Geräte zeigen", "Show unknown devices"));
        ui.add_space(6.0);
        let mut list: Vec<(crate::ble::Found, crate::niko::Advert, Option<Model>)> = self
            .real_found
            .iter()
            .filter_map(|f| {
                let a = crate::niko::advert_of(&f.name, &f.manufacturer)?;
                let m = model_of(&a);
                if m.is_none() && !a.boot {
                    return None;
                }
                Some((f.clone(), a, m))
            })
            .collect();
        self.calm_order(&list, now);
        let order = &self.real_order;
        list.sort_by_key(|(f, _, _)| order.iter().position(|k| *k == format!("{:?}", f.id)).unwrap_or(usize::MAX));
        if list.is_empty() {
            ui.label(RichText::new(tr("Noch kein Bluetooth®-Melder gefunden. Der Melder muss eingeschaltet und in Reichweite sein.", "No Bluetooth® detector found yet. The detector must be switched on and in range.")).color(MUTED()));
        }
        let mut connect = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let w = ui.available_width();
            let g = ListGeom::new(ui);
            for (f, a, m) in &list {
                let key = format!("{:?}", f.id);
                let sel = self.real_selected.as_deref() == Some(key.as_str());
                let (rect, resp) = ui.allocate_exact_size(vec2(w, g.height(sel && m.is_some())), Sense::click());
                let p = ui.painter();
                let lift = ui.ctx().animate_bool_with_time(ui.id().with(("real_lift", &key)), resp.hovered() && !sel, 0.15);
                if lift > 0.0 {
                    p.rect_filled(rect.translate(vec2(0.0, 3.0 * lift)).expand(1.0), 15.0, Color32::from_black_alpha((22.0 * lift) as u8));
                }
                p.rect_filled(rect, 14.0, if sel { AMBER } else { CARD().lerp_to_gamma(CARD_HOVER(), lift) });
                if sel {
                    // a light runs around the chosen detector
                    let phase = (ui.input(|inp| inp.time) * 0.28).fract() as f32;
                    graphics::running_frame(p, rect.shrink(1.5), 13.0, phase, ON_AMBER);
                }
                let rssi = self.real_rssi.get(&key).map(|v| v.round() as i32).unwrap_or(f.rssi.unwrap_or(-80) as i32);
                graphics::detector_line_icon(p, rect.left_top() + vec2(g.icon_x, 46.0), if sel { ON_AMBER } else { TEXT() }, rssi);
                let tx = rect.left() + g.text_x;
                let (t1, t2) = match m {
                    Some(m) => (m.list_label(), if a.name.is_empty() { m.article.to_string() } else { format!("{} · {}", a.name, m.article) }),
                    None => (tr("Melder im Bootloader", "Detector in bootloader").to_string(), tr("Bitte über „Firmware-Update“ fertig aktualisieren", "Please finish updating via “Firmware update”").to_string()),
                };
                p.text(pos2(tx, rect.top() + 26.0), Align2::LEFT_TOP, t1, FontId::proportional(g.f1), if sel { ON_AMBER } else { TEXT() });
                p.text(pos2(tx, rect.top() + 56.0), Align2::LEFT_TOP, t2, FontId::proportional(g.f2), if sel { ON_AMBER } else { MUTED() });
                let mac = if a.mac.is_empty() { f.address.clone() } else { a.mac.clone() };
                p.text(pos2(tx, rect.top() + 80.0), Align2::LEFT_TOP, format!("{mac} · {rssi} dBm"), FontId::proportional(g.f2), if sel { ON_AMBER } else { MUTED() });
                if a.locked {
                    graphics::lock(p, pos2(rect.right() - 30.0, rect.top() + 30.0), if sel { ON_AMBER } else { MUTED() });
                }
                if sel && m.is_some() && busy.is_none() {
                    let br = egui::Rect::from_min_size(pos2(rect.right() - 170.0, rect.bottom() - 60.0), vec2(150.0, 44.0));
                    let bresp = ui.interact(br, ui.id().with(("rconnect", &key)), Sense::click());
                    p.rect_filled(br, 22.0, if bresp.hovered() { CARD_PRESS() } else { CARD() });
                    p.text(br.center(), Align2::CENTER_CENTER, tr("Verbinden", "Connect"), FontId::proportional(16.0), TEXT());
                    if bresp.clicked() {
                        connect = Some((f.clone(), a.clone(), m.clone().unwrap()));
                    }
                }
                if resp.clicked() {
                    // a second click releases the selection, then the list may re-sort
                    self.real_selected = if sel { None } else { Some(key.clone()) };
                }
                if resp.double_clicked() && m.is_some() && busy.is_none() {
                    connect = Some((f.clone(), a.clone(), m.clone().unwrap()));
                }
                ui.add_space(6.0);
            }
            if self.show_unknown {
                self.manual_ui(ui);
                self.unknown_ui(ui, &list);
            }
        });
        self.try_manual_connect();
        if let Some((f, a, m)) = connect {
            let locked = a.locked;
            self.real_target = Some((f.clone(), a, m, None));
            if locked {
                self.pin_input.clear();
                self.screen = Screen::RealPin;
            } else {
                self.requests.push(crate::ble::Cmd::DetConnect { id: f.id, pin: None });
                self.real_busy = Some(tr("Verbinde…", "Connecting…").into());
            }
        }
    }

    fn scan_ui(&mut self, ui: &mut egui::Ui, now: f64) {
        let elapsed = now - self.scan_started;
        let searching = elapsed < 2.4;
        // "Select a Bluetooth® detector ..." line with info mark, like BleDetectorsPage
        let fs = if compact(ui) { 15.0 } else { 17.0 };
        let narrow = ui.available_width() < PHONE_MAX_W - 40.0;
        ui.horizontal(|ui| {
            if searching && self.filter_bt {
                ui.spinner();
                ui.label(RichText::new(tr("Suche nach Bluetooth®-Meldern…", "Searching for Bluetooth® detectors…")).size(fs));
            } else {
                ui.label(RichText::new(tr("Wähle einen Bluetooth®-Melder …", "Select a Bluetooth® detector …")).size(fs));
            }
            crate::help::mark(ui, "scan");
            if !narrow {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| self.scan_buttons(ui, now, [0, 1, 2]));
            }
        });
        // on a narrow screen (phone held upright) the buttons get their own row
        if narrow {
            ui.horizontal_wrapped(|ui| self.scan_buttons(ui, now, [2, 1, 0]));
        }
        ui.add_space(10.0);
        if !self.filter_bt {
            self.real_ui(ui, now);
            return;
        }
        // visible devices, strongest signal first (BleDetectorsPage ordering)
        let mut idx: Vec<usize> = (0..self.devices.len()).filter(|&i| self.devices[i].appear_at <= elapsed).collect();
        idx.sort_by_key(|&i| -self.devices[i].rssi);
        let mut open = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let w = ui.available_width();
            let g = ListGeom::new(ui);
            for &i in &idx {
                let d = &self.devices[i];
                let sel = self.selected == Some(i);
                let (rect, resp) = ui.allocate_exact_size(vec2(w, g.height(sel)), Sense::click());
                let p = ui.painter();
                // hover: the card lifts a little (soft shadow)
                let lift = ui.ctx().animate_bool_with_time(ui.id().with(("card_lift", i)), resp.hovered() && !sel, 0.15);
                if lift > 0.0 {
                    p.rect_filled(rect.translate(vec2(0.0, 3.0 * lift)).expand(1.0), 15.0, Color32::from_black_alpha((22.0 * lift) as u8));
                }
                let fill = if sel { AMBER } else { CARD().lerp_to_gamma(CARD_HOVER(), lift) };
                p.rect_filled(rect, 14.0, fill);
                if sel {
                    // a light runs around the chosen detector while its LED is on
                    let phase = (ui.input(|inp| inp.time) * 0.28).fract() as f32;
                    graphics::running_frame(p, rect.shrink(1.5), 13.0, phase, ON_AMBER);
                }
                graphics::detector_line_icon(p, rect.left_top() + vec2(g.icon_x, 46.0), if sel { ON_AMBER } else { TEXT() }, d.rssi);
                if sel {
                    p.circle_filled(rect.left_top() + vec2(g.icon_x + 22.0, 24.0), 5.0, GREEN);
                }
                let tx = rect.left() + g.text_x;
                p.text(pos2(tx, rect.top() + 26.0), Align2::LEFT_TOP, d.model.list_label(), FontId::proportional(g.f1), if sel { ON_AMBER } else { TEXT() });
                p.text(pos2(tx, rect.top() + 56.0), Align2::LEFT_TOP, &d.edit.name, FontId::proportional(g.f2), if sel { ON_AMBER } else { MUTED() });
                let third = if sel { tr("Die LED des Melders leuchtet grün", "The detector's LED is lit green").to_string() } else { d.mac.clone() };
                p.text(pos2(tx, rect.top() + 80.0), Align2::LEFT_TOP, third, FontId::proportional(g.f2), if sel { ON_AMBER } else { MUTED() });
                if d.saved.pin.is_some() {
                    graphics::lock(p, pos2(rect.right() - 30.0, rect.top() + 30.0), if sel { ON_AMBER } else { MUTED() });
                }
                if sel {
                    let br = egui::Rect::from_min_size(pos2(rect.right() - 170.0, rect.bottom() - 60.0), vec2(150.0, 44.0));
                    let bresp = ui.interact(br, ui.id().with(("connect", i)), Sense::click());
                    p.rect_filled(br, 22.0, if bresp.hovered() { CARD_PRESS() } else { CARD() });
                    p.text(br.center(), Align2::CENTER_CENTER, tr("Verbinden", "Connect"), FontId::proportional(16.0), TEXT());
                    if bresp.clicked() {
                        open = Some(i);
                    }
                }
                if resp.clicked() {
                    // first click selects (the detector's LED lights green), the button connects
                    self.selected = Some(i);
                }
                if resp.double_clicked() {
                    open = Some(i);
                }
                ui.add_space(6.0);
            }
        });
        if let Some(i) = open {
            self.connect(i, now);
        }
    }

    /// "Demo-Melder", "Echte Melder", "Neu suchen" in the given order.
    fn scan_buttons(&mut self, ui: &mut egui::Ui, now: f64, order: [u8; 3]) {
        for b in order {
            match b {
                0 => {
                    if ui.button(tr("⟳ Neu suchen", "⟳ Search again")).clicked() {
                        self.scan_started = now;
                        self.selected = None;
                        if !self.filter_bt {
                            self.real_found.clear();
                            self.real_order.clear();
                            self.real_rssi.clear();
                            self.real_selected = None;
                            self.requests.push(crate::ble::Cmd::StartScan);
                        }
                    }
                }
                1 => {
                    if ui.selectable_label(!self.filter_bt, tr("Echte Melder", "Real detectors")).clicked() && self.filter_bt {
                        self.filter_bt = false;
                        self.requests.push(crate::ble::Cmd::StartScan);
                    }
                }
                _ => {
                    if ui.selectable_label(self.filter_bt, tr("Demo-Melder", "Demo detectors")).clicked() {
                        self.filter_bt = true;
                    }
                }
            }
        }
    }

    fn connect(&mut self, i: usize, now: f64) {
        self.telegram(now, 16, "Login");
        if self.devices[i].saved.pin.is_some() {
            self.pin_input.clear();
            self.pin_error = false;
            self.screen = Screen::Pin(i);
        } else {
            self.enter_dashboard(i, now);
        }
    }

    fn enter_dashboard(&mut self, i: usize, now: f64) {
        self.telegram(now, 265, "GetSensorProfile");
        self.telegram(now, 267, "GetUserConfig");
        self.devices[i].edit = self.devices[i].saved.clone();
        self.walk = WalkTest::default();
        self.open_first_dashboard(i);
        // like the original: a detector without a name asks for one first
        self.name_prompt = self.devices[i].saved.name.trim().is_empty();
    }

    /// "Meldernamen zuweisen": name field with counter, "Überspringen" and
    /// "Speichern" (the name is sent with the next transfer).
    fn name_prompt_ui(&mut self, ui: &mut egui::Ui, i: usize) {
        let phone = compact(ui);
        ui.horizontal(|ui| {
            let (r, resp) = ui.allocate_exact_size(vec2(36.0, 40.0), Sense::click());
            graphics::chevron(ui.painter(), r.center(), if resp.hovered() { MUTED() } else { TEXT() }, true);
            if resp.on_hover_text(tr("Zurück", "Back")).clicked() {
                self.name_prompt = false;
            }
        });
        ui.add_space(if phone { 4.0 } else { 14.0 });
        ui.label(RichText::new(self.devices[i].model.list_label()).size(if phone { 14.0 } else { 17.0 }).color(crate::widgets::LIGHT_GREY()));
        ui.add_space(4.0);
        ui.label(title(tr("Meldernamen zuweisen", "Assign detector name"), title_size(ui, 30.0)));
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("Meldername", "Detector name")).size(15.0).color(crate::widgets::GREY_TEXT()));
            crate::help::mark(ui, "general");
        });
        let w = ui.available_width().min(520.0);
        let r = crate::widgets::counted_field(ui, &mut self.devices[i].edit.name, NAME_MAX, tr("Eingabefeld", "Input field"), w);
        ui.add_space(16.0);
        ui.label(RichText::new(tr("Du kannst den Namen jederzeit im Reiter „Info“ ändern. Er kann ganz rechts in der Reiterleiste liegen; dann musst du nach rechts wischen.", "You can change the name at any time on the “Info” tab. It may be at the far right of the tab bar; then scroll to the right.")).size(if phone { 15.5 } else { 17.0 }));
        ui.add_space(10.0);
        ui.label(RichText::new(trf!("Die maximale Länge des Namens beträgt {NAME_MAX} Zeichen.", "The maximum name length is {NAME_MAX} characters.")).size(if phone { 15.5 } else { 17.0 }));
        ui.add_space(24.0);
        let enter = r.lost_focus() && ui.input(|inp| inp.key_pressed(egui::Key::Enter));
        ui.horizontal(|ui| {
            let bw = ((ui.available_width() - 16.0) / 2.0).min(240.0);
            let skip = egui::Button::new(RichText::new(tr("Überspringen", "Skip")).size(17.0)).fill(CARD()).stroke(egui::Stroke::new(1.0_f32, TEXT())).corner_radius(26.0).min_size(vec2(bw, 52.0));
            if ui.add(skip).clicked() {
                self.devices[i].edit.name.clear();
                self.name_prompt = false;
            }
            ui.add_space(8.0);
            let ok = !self.devices[i].edit.name.trim().is_empty();
            let save = egui::Button::new(RichText::new(tr("Speichern", "Save")).size(17.0).color(if ok { ON_AMBER } else { MUTED() })).fill(if ok { AMBER } else { CARD_HI() }).corner_radius(26.0).min_size(vec2(bw, 52.0));
            if ui.add_enabled(ok, save).clicked() || (enter && ok) {
                self.name_prompt = false;
            }
        });
    }

    // ------------------------------------------------------------- pin ----
    fn pin_ui(&mut self, ui: &mut egui::Ui, i: usize, now: f64) {
        ui.add_space(40.0);
        ui.vertical_centered(|ui| {
            card_frame().show(ui, |ui| {
                ui.set_width(360.0);
                ui.vertical_centered(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 20.0, CARD_HI());
                    graphics::lock(ui.painter(), r.center(), AMBER);
                    ui.heading(tr("Melder entsperren", "Unlock detector"));
                    ui.label(RichText::new(trf!("{} ist mit einem PIN-Code geschützt.", "{} is protected with a PIN code.", self.devices[i].saved.name)).color(MUTED()));
                    ui.add_space(8.0);
                    let r = ui.add(egui::TextEdit::singleline(&mut self.pin_input).hint_text(tr("Vierstelliger PIN-Code", "Four-digit PIN code")).password(true).desired_width(180.0).horizontal_align(egui::Align::Center));
                    self.pin_input.retain(|c| c.is_ascii_digit());
                    self.pin_input.truncate(4);
                    if self.pin_error {
                        ui.label(RichText::new(tr("Falscher PIN-Code", "Wrong PIN code")).color(CORAL));
                    }
                    ui.label(RichText::new(tr("Demo: PIN 0000", "Demo: PIN 0000")).small().color(MUTED()));
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.button(tr("Abbrechen", "Cancel")).clicked() {
                            self.screen = Screen::Scan;
                        }
                        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if ui.add_enabled(self.pin_input.len() == 4, egui::Button::new(RichText::new(tr("Entsperren", "Unlock")).strong().color(ON_AMBER)).fill(MINT_DARK)).clicked() || (enter && self.pin_input.len() == 4) {
                            self.telegram(now, 305, "CheckPinCode");
                            if Some(&self.pin_input) == self.devices[i].saved.pin.as_ref() {
                                self.enter_dashboard(i, now);
                            } else {
                                self.pin_error = true;
                            }
                        }
                    });
                });
            });
        });
    }

    // ------------------------------------------------------- dashboard ----
    fn dashboard_ui(&mut self, ui: &mut egui::Ui, i: usize, now: f64) {
        if self.name_prompt {
            self.name_prompt_ui(ui, i);
            return;
        }
        let kind = self.devices[i].model.kind;
        let tabs = kind.tabs(self.devices[i].model.channels);
        let dirty = self.devices[i].edit != self.devices[i].saved;
        // a settings page of a module owns the whole area
        let (open_mod, _) = self.with_pages(i, now, |m, _| m.iter().any(|p| p.is_open()));
        if open_mod {
            let (_, close) = self.with_pages(i, now, |m, c| {
                if let Some(p) = m.into_iter().find(|p| p.is_open()) {
                    p.ui(ui, c);
                }
            });
            if close {
                self.close_detector(i);
            }
            // on phones the round button would cover the page's own controls
            if !compact(ui) {
                self.tools_fab(ui, i, now);
            }
            return;
        }
        if let Some(d) = self.detail {
            self.detail_ui(ui, i, d);
            return;
        }
        // header
        let phone = compact(ui);
        if phone {
            // smartphone: title and X, then the transfer button on its own row
            let mut close = false;
            ui.horizontal(|ui| {
                let w = ui.available_width() - 48.0;
                ui.allocate_ui(vec2(w, 0.0), |ui| {
                    ui.vertical(|ui| {
                        ui.add(egui::Label::new(title(self.devices[i].model.list_label(), 20.0)).wrap());
                        ui.label(RichText::new(format!("{} · {}", self.devices[i].edit.name, self.devices[i].mac)).size(13.0).color(MUTED()));
                    });
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| close = close_x(ui));
            });
            if close {
                self.close_detector(i);
                return;
            }
            if dirty || self.busy.is_some() {
                ui.horizontal(|ui| {
                    self.transfer_button(ui, i, now, dirty);
                    if dirty && ui.button(tr("Verwerfen", "Discard")).clicked() {
                        self.devices[i].edit = self.devices[i].saved.clone();
                    }
                });
            }
        } else {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(title(self.devices[i].model.list_label(), 32.0));
                    ui.label(RichText::new(format!("{} · {}", self.devices[i].edit.name, self.devices[i].mac)).color(MUTED()));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // the original's "X" closes the detector and returns to the list
                    if close_x(ui) {
                        self.close_detector(i);
                    }
                    ui.add_space(12.0);
                    self.transfer_button(ui, i, now, dirty);
                    if dirty && ui.button(tr("Verwerfen", "Discard")).clicked() {
                        self.devices[i].edit = self.devices[i].saved.clone();
                    }
                });
            });
            if self.screen == Screen::Scan {
                return;
            }
        }
        let _ = kind;
        if let Some((msg, ok, t)) = &self.status {
            if now - t < 4.0 {
                ui.label(RichText::new(msg).color(if *ok { GREEN } else { CORAL }));
            }
        }
        crate::widgets::busy_bar(ui, self.busy.as_ref().map(|(a, b, c)| (a.as_str(), b.as_str(), *c)));
        ui.add_space(if phone { 4.0 } else { 10.0 });
        // tab bar: bold titles, the active one black with an amber underline
        // (the walk test is reached through the round tools button);
        // on a phone smaller and scrollable sideways
        let (fs, pad, h) = if phone { (17.0, 22.0, 40.0) } else { (24.0, 40.0, 50.0) };
        egui::ScrollArea::horizontal().id_salt("dash_tabs").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
            ui.horizontal(|ui| {
                for t in tabs.iter().copied() {
                    let sel = self.tab == t;
                    let galley = ui.painter().layout_no_wrap(t.label().to_string(), bold_font(fs), TEXT());
                    let (r, resp) = ui.allocate_exact_size(vec2(galley.size().x + pad, h), Sense::click());
                    let col = if sel { TEXT() } else if resp.hovered() { STRONG_GREY() } else { crate::widgets::LIGHT_GREY() };
                    ui.painter().text(r.center_top() + vec2(0.0, h * 0.4), Align2::CENTER_CENTER, t.label(), bold_font(fs), col);
                    // the amber line grows from the middle when a tab is chosen
                    let grow = ui.ctx().animate_bool_with_time(ui.id().with(("tab_line", t.label())), sel, 0.2);
                    if grow > 0.0 {
                        let half = r.width() / 2.0 * grow;
                        ui.painter().rect_filled(egui::Rect::from_min_max(pos2(r.center().x - half, r.bottom() - 5.0), pos2(r.center().x + half, r.bottom())), 0.0, AMBER);
                    }
                    if sel {
                        // keep the active tab in view (also after opening a page
                        // directly or turning the phone)
                        let seen_id = egui::Id::new("dash_tab_seen");
                        let key = format!("{}/{}", t.label(), ui.ctx().screen_rect().width() as i32);
                        if resp.clicked() || ui.ctx().data(|d| d.get_temp::<String>(seen_id)) != Some(key.clone()) {
                            resp.scroll_to_me(Some(egui::Align::Center));
                            ui.ctx().data_mut(|d| d.insert_temp(seen_id, key));
                        }
                    }
                    if resp.clicked() {
                        self.tab = t;
                    }
                }
            });
        });
        ui.add_space(if phone { 8.0 } else { 14.0 });
        let mut open = None;
        let mut open_key: Option<String> = None;
        let tab = self.tab;
        let (mod_cards, _) = self.with_pages(i, now, |m, c| m.iter().flat_map(|p| p.cards(tab, c)).collect::<Vec<_>>());
        egui::ScrollArea::vertical().id_salt(("dash_tab", format!("{:?}", self.tab))).auto_shrink([false, false]).show(ui, |ui| match self.tab {
            Tab::Info => {
                self.info_ui(ui, i, now);
                for card in &mod_cards {
                    ui.add_space(10.0);
                    if nav_card(ui, card.icon, &card.title, &card.lines) {
                        open_key = Some(card.key.clone());
                    }
                }
                ui.add_space(90.0);
            }
            Tab::WalkTest => self.walk_ui(ui, i, now),
            t => {
                ui.label(RichText::new(t.subtitle()).size(19.0));
                ui.add_space(14.0);
                for (icon, name, lines, d) in self.cards(i, t) {
                    if nav_card(ui, icon, &name, &lines) {
                        open = Some(d);
                    }
                    ui.add_space(10.0);
                }
                for card in &mod_cards {
                    if nav_card(ui, card.icon, &card.title, &card.lines) {
                        open_key = Some(card.key.clone());
                    }
                    ui.add_space(10.0);
                }
                ui.add_space(90.0); // room for the round tools button
            }
        });
        if open.is_some() {
            self.detail = open;
        }
        if let Some(k) = open_key {
            self.open_page(i, &k);
        }
        self.tools_fab(ui, i, now);
    }

    /// "Auf Melder übertragen": writes the 160-byte block (demo and real
    /// alike), or only the name when nothing else changed.
    fn transfer_button(&mut self, ui: &mut egui::Ui, i: usize, now: f64, dirty: bool) {
        let busy = self.busy.as_ref().is_some_and(|b| b.0 == "transfer" || b.0 == "rename");
        let w = if compact(ui) { (ui.available_width() - 110.0).clamp(150.0, 220.0) } else { 200.0 };
        let btn = egui::Button::new(RichText::new(if busy { tr("Überträgt…", "Transferring…") } else { tr("Auf Melder übertragen", "Transfer to detector") }).size(16.0).color(if dirty { ON_AMBER } else { MUTED() })).fill(if dirty { AMBER } else { CARD_HI() }).corner_radius(24.0).min_size(vec2(w, 42.0));
        if ui.add_enabled(dirty && self.busy.is_none(), btn).clicked() {
            self.telegram(now, 269, "SetUserConfig");
            let d = &self.devices[i];
            let mut data = d.data.clone();
            data.uc = crate::niko::config_to_bytes(&d.data.uc, d.model.kind, &d.edit);
            if data.uc == d.data.uc && d.edit.name != d.saved.name {
                let payload = crate::niko::name_payload(d.model.short_id, &d.edit.name);
                self.jobs.push(("rename".into(), Flow::Send { ty: crate::niko::T_SET_NAME, payload, reply: Some(crate::niko::T_SET_NAME + 1) }, data));
            } else {
                self.jobs.push(("transfer".into(), Flow::Upload(vec![Block::UserConfig]), data));
            }
        }
    }

    /// Run `f` with the four page modules and a PageCtx for detector `i`;
    /// also returns whether a page asked to close the detector.
    fn with_pages<R>(&mut self, i: usize, now: f64, f: impl FnOnce([&mut dyn Pages; 4], &mut PageCtx) -> R) -> (R, bool) {
        let DetectorTool { devices, busy, done, jobs, page_toast, app_requests, logged_in, dali, buttons, funcs, tools, .. } = self;
        let d = &devices[i];
        let mut close = false;
        let r = {
            let mut c = PageCtx {
                model: &d.model,
                name: &d.saved.name,
                data: &d.data,
                busy: busy.as_ref().map(|(a, b, p)| (a.as_str(), b.as_str(), *p)),
                done: done.as_slice(),
                jobs,
                toast: page_toast,
                close: &mut close,
                logged_in: *logged_in,
                demo: d.real.is_none(),
                app: app_requests,
                now,
            };
            f([dali as &mut dyn Pages, buttons, funcs, tools], &mut c)
        };
        (r, close)
    }

    /// Open the page behind a module card (every module checks the key).
    pub fn open_page(&mut self, i: usize, key: &str) {
        self.tools_open = false;
        self.page_toast = None;
        let now = self.clock;
        self.with_pages(i, now, |m, c| {
            for p in m {
                if !p.is_open() {
                    p.open(key, c);
                }
            }
        });
    }

    fn close_detector(&mut self, i: usize) {
        if self.devices[i].edit != self.devices[i].saved {
            self.devices[i].edit = self.devices[i].saved.clone();
        }
        self.walk.running = false;
        self.detail = None;
        self.tools_open = false;
        self.screen = Screen::Scan;
        if self.devices[i].real.is_some() {
            self.requests.push(crate::ble::Cmd::DetClose);
            self.devices.remove(i);
        }
        self.reset_pages();
    }

    fn reset_pages(&mut self) {
        self.dali.reset();
        self.buttons.reset();
        self.funcs.reset();
        self.tools.reset();
        self.page_toast = None;
        self.jobs.clear();
    }

    /// Summary cards of a dashboard tab: icon, title, grey value lines and
    /// the detail page they open.
    fn cards(&self, i: usize, tab: Tab) -> Vec<(graphics::Icon, String, Vec<String>, Detail)> {
        use graphics::Icon;
        let d = &self.devices[i];
        let e = &d.edit;
        let kind = d.model.kind;
        let mut v = Vec::new();
        match tab {
            Tab::Channels => {
                for (c, ch) in e.channels.iter().enumerate() {
                    if ch.hvac {
                        let (on_d, off_d) = (fmt_duration(ch.hvac_on_delay), fmt_duration(ch.hvac_off_delay));
                        v.push((Icon::Hvac, trf!("Kanal {} – HLK", "Channel {} – HVAC", c + 1), vec![if ch.hvac_on_delay == 0 { tr("Sofort einschalten", "Switch on immediately").into() } else { trf!("Einschalten nach {}", "Switch on after {}", on_d) }, trf!("Ausschalten nach {}", "Switch off after {}", off_d)], Detail::Channel(c)));
                    } else {
                        v.push((
                            Icon::Bulb,
                            trf!("Kanal {} – Beleuchtung", "Channel {} – Lighting", c + 1),
                            vec![trf!("Nachlaufzeit {} · {}", "Switch-off delay {} · {}", fmt_duration(ch.off_delay), fmt_lux(ch.lux)), if ch.manual_on { tr("Manuell einschalten", "Switch on manually").into() } else { tr("Automatisch einschalten", "Switch on automatically").into() }],
                            Detail::Channel(c),
                        ));
                    }
                }
            }
            Tab::FineTuning => {
                let s = |k: usize| sens_names()[e.sens[k] as usize];
                let line = if e.sens_all { trf!("Alle Sektoren: {}", "All sectors: {}", s(0)) } else { trf!("Sektor A: {}, Sektor B: {}, Sektor C: {}", "Sector A: {}, Sector B: {}, Sector C: {}", s(0), s(1), s(2)) };
                v.push((Icon::Radar, tr("Empfindlichkeit", "Sensitivity").into(), vec![line], Detail::Sensitivity));
                // DALI light levels and lux live on the DALI pages (page_dali.rs)
                if kind == Kind::Master230 {
                    let lines = e.channels.iter().enumerate().filter(|(_, c)| !c.hvac).map(|(k, c)| if e.channels.len() > 1 { trf!("Kanal {}: {}", "Channel {}: {}", k + 1, fmt_lux(c.lux)) } else { fmt_lux(c.lux) }).collect();
                    v.push((Icon::Sun, tr("Luxwert", "Lux level").into(), lines, Detail::Lux));
                }
            }
            // settings, buttons and functions come from the page modules
            Tab::DaliSettings | Tab::Buttons | Tab::Functions | Tab::Info | Tab::WalkTest => {}
        }
        v
    }

    /// One setting on its own page: back arrow, detector name in grey, bold
    /// title, the form and an amber "Fertig" pill (AssignDevicesPage style).
    fn detail_ui(&mut self, ui: &mut egui::Ui, i: usize, d: Detail) {
        ui.horizontal(|ui| {
            let (r, resp) = ui.allocate_exact_size(vec2(36.0, 40.0), Sense::click());
            graphics::chevron(ui.painter(), r.center(), if resp.hovered() { MUTED() } else { TEXT() }, true);
            if resp.on_hover_text(tr("Zurück", "Back")).clicked() {
                self.detail = None;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if close_x(ui) {
                    self.close_detector(i);
                }
                crate::help::mark(ui, d.help_key());
            });
        });
        if self.detail.is_none() || self.screen == Screen::Scan {
            return;
        }
        ui.add_space(18.0);
        ui.label(RichText::new(self.devices[i].model.list_label()).size(17.0).color(crate::widgets::LIGHT_GREY()));
        ui.add_space(6.0);
        ui.label(title(d.title(), title_size(ui, 30.0)));
        ui.add_space(10.0);
        ui.label(RichText::new(d.intro()).size(18.0));
        ui.add_space(14.0);
        let h = (ui.available_height() - 86.0).max(120.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(h).show(ui, |ui| match d {
            Detail::Channel(c) => self.channel_ui(ui, i, c),
            Detail::Lux => self.lux_ui(ui, i),
            Detail::Sensitivity => self.fine_ui(ui, i),
        });
        ui.add_space(14.0);
        ui.vertical_centered(|ui| {
            if ui.add(pill(tr("Fertig", "Done")).min_size(vec2(ui.available_width().min(380.0), 52.0))).clicked() {
                self.detail = None;
            }
        });
    }

    /// Floating black round button with the tools mark (bottom right). It
    /// opens the walk test and the detector info/tools.
    fn tools_fab(&mut self, ui: &mut egui::Ui, i: usize, now: f64) {
        let _ = i;
        let screen = ui.ctx().screen_rect();
        // the free area: on phones without the status/navigation bar strips
        let area = ui.ctx().available_rect().intersect(screen);
        let rad = if compact(ui) { 30.0 } else { 40.0 };
        let c = area.right_bottom() - vec2(rad + 44.0, rad + 44.0) * if rad < 40.0 { 0.75 } else { 1.0 };
        let ctx = ui.ctx().clone();
        // 0 = closed, 1 = open; everything below follows this smoothly
        let t = ctx.animate_bool_with_time(egui::Id::new("tools_anim"), self.tools_open, 0.22);
        // dimmed page behind the open menu (like the original); a click closes it
        if t > 0.0 {
            egui::Area::new(egui::Id::new("tools_dim")).order(egui::Order::Middle).fixed_pos(screen.min).show(&ctx, |ui| {
                let resp = ui.allocate_rect(screen, Sense::click());
                ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha((150.0 * t) as u8));
                if resp.clicked() {
                    self.tools_open = false;
                }
            });
        }
        egui::Area::new(egui::Id::new("tools_fab")).order(egui::Order::Foreground).fixed_pos(c - vec2(rad, rad)).show(&ctx, |ui| {
            let (r, resp) = ui.allocate_exact_size(vec2(rad * 2.0, rad * 2.0), Sense::click());
            let hov = ctx.animate_bool_with_time(egui::Id::new("tools_fab_hover"), resp.hovered(), 0.12);
            let p = ui.painter();
            let (fab_lo, fab_hi) = if is_dark() { (Color32::from_rgb(0x2e, 0x2e, 0x2e), Color32::from_rgb(0x46, 0x46, 0x46)) } else { (Color32::from_rgb(0x1c, 0x1c, 0x1c), Color32::from_rgb(0x38, 0x38, 0x38)) };
            let rr = rad * (1.0 + 0.06 * hov);
            p.circle_filled(r.center() + vec2(0.0, 2.0 + 2.0 * hov), rr, Color32::from_black_alpha(40));
            p.circle_filled(r.center(), rr, fab_lo.lerp_to_gamma(fab_hi, hov));
            // the tools mark turns into an amber "X" while the menu opens
            if t < 0.5 {
                graphics::tools(p, r.center(), AMBER.gamma_multiply(1.0 - t * 2.0));
            } else {
                graphics::close_mark(p, r.center(), rad * 0.42, 1.0 - t, AMBER.gamma_multiply((t - 0.5) * 2.0));
            }
            if resp.on_hover_text(if self.tools_open { tr("Schließen", "Close") } else { tr("Werkzeuge", "Tools") }).clicked() {
                self.tools_open = !self.tools_open;
            }
        });
        if t <= 0.0 {
            return;
        }
        // the original's tools menu: amber round buttons with labels, stacked
        // upwards above the round button
        let (tool_cards, _) = self.with_pages(i, now, |m, c| m[3].cards(Tab::Info, c));
        let entries: Vec<(graphics::Pic, String, String)> = tool_cards.into_iter().map(|c| (graphics::tool_pic(&c.key), c.title, c.key)).collect();
        let phone = compact(ui);
        let (ir, step, fs): (f32, f32, f32) = if phone { (21.0, 54.0, 15.5) } else { (25.0, 64.0, 17.0) };
        let n = entries.len();
        // low screen (phone sideways): entries move closer together
        let room = c.y - rad - 30.0 - screen.top();
        let step = step.min(room / n.max(1) as f32).max(34.0);
        let ir = ir.min(step * 0.42);
        let mut pick = None;
        let menu_w = 380.0_f32.min(screen.width() - 24.0);
        let menu = egui::Rect::from_min_max(pos2(c.x + rad * 0.0 + ir + 8.0 - menu_w, c.y - rad - 14.0 - n as f32 * step), pos2(c.x + ir + 8.0, c.y - rad - 6.0));
        egui::Area::new(egui::Id::new("tools_menu")).order(egui::Order::Foreground).fixed_pos(menu.min).show(&ctx, |ui| {
            ui.allocate_rect(menu, Sense::hover());
            for (j, (pic, name, key)) in entries.iter().enumerate() {
                // the lowest entry appears first, the others follow upwards
                let k_from_fab = (n - 1 - j) as f32;
                let tj = ((t * (1.0 + 0.07 * n as f32)) - 0.07 * k_from_fab).clamp(0.0, 1.0);
                if tj <= 0.0 {
                    continue;
                }
                let ease = 1.0 - (1.0 - tj).powi(3);
                let target_y = menu.top() + step * (j as f32 + 0.5);
                let y = c.y + (target_y - c.y) * ease;
                let cc = pos2(c.x, y);
                let row = egui::Rect::from_min_max(pos2(menu.left(), y - step / 2.0 + 3.0), pos2(cc.x + ir + 6.0, y + step / 2.0 - 3.0));
                let resp = ui.interact(row, egui::Id::new(("tools_entry", j)), Sense::click());
                let hov = ctx.animate_bool_with_time(egui::Id::new(("tools_entry_hover", j)), resp.hovered(), 0.12);
                let p = ui.painter();
                let r_now = ir * (1.0 + 0.2 * hov);
                p.circle_filled(cc + vec2(0.0, 2.0), r_now, Color32::from_black_alpha((50.0 * ease) as u8));
                p.circle_filled(cc, r_now, AMBER.gamma_multiply(ease));
                graphics::pictogram(p, cc, *pic, ON_AMBER.gamma_multiply(ease), (ir / 24.0) * (1.0 + 0.2 * hov));
                p.text(pos2(cc.x - ir - 18.0 - 4.0 * hov, y), Align2::RIGHT_CENTER, name, FontId::proportional(fs + hov), Color32::WHITE.gamma_multiply(ease));
                if resp.clicked() {
                    pick = Some(key.clone());
                }
            }
        });
        let pick: Option<Result<Tab, String>> = pick.map(Err);
        match pick {
            Some(Ok(tab)) => {
                if tab == Tab::WalkTest && self.tab != Tab::WalkTest {
                    self.walk = WalkTest::default();
                }
                self.reset_pages();
                self.detail = None;
                self.tab = tab;
                self.tools_open = false;
            }
            Some(Err(key)) => {
                self.reset_pages();
                self.detail = None;
                self.tools_open = false;
                self.open_page(i, &key);
            }
            None => {}
        }
    }

    /// Firmware file check with the rules of the original's update library
    /// (see cyacd.rs). Reads and checks only; nothing is flashed.
    fn firmware_ui(&mut self, ui: &mut egui::Ui) {
        // a file dropped onto the window is taken as well
        let dropped: Option<String> = ui.ctx().input(|i| i.raw.dropped_files.iter().find_map(|f| f.path.as_ref().map(|p| p.display().to_string())));
        let mut run = false;
        if let Some(p) = dropped {
            self.fw_path = p;
            run = true;
        }
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(tr("Firmware-Datei prüfen", "Check firmware file")).size(18.0).strong());
            ui.label(RichText::new(tr("Ziehe eine .cyacd- oder .cyacd2-Datei auf das Fenster oder gib den Pfad ein. Die Datei wird nur geprüft, nicht auf den Melder geschrieben.", "Drag a .cyacd or .cyacd2 file onto the window or enter the path. The file is only checked, not written to the detector.")).color(MUTED()));
            ui.horizontal(|ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut self.fw_path).hint_text(tr("Pfad zur Firmware-Datei", "Path to firmware file")).desired_width((ui.available_width() - 90.0).clamp(120.0, 420.0)));
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.button(tr("Prüfen", "Check")).clicked() || enter {
                    run = true;
                }
            });
            match &self.fw_result {
                None => {}
                Some(Err(e)) => {
                    ui.label(RichText::new(e).color(CORAL));
                }
                Some(Ok(r)) => {
                    let ok = r.bad_rows.is_empty();
                    ui.label(RichText::new(if ok { tr("Datei in Ordnung", "File OK") } else { tr("Datei fehlerhaft", "File faulty") }).strong().color(if ok { GREEN } else { CORAL }));
                    egui::Grid::new("fw").num_columns(2).spacing([24.0, 4.0]).show(ui, |ui| {
                        let mut row = |k: &str, v: String| {
                            ui.label(RichText::new(k).color(MUTED()));
                            ui.label(v);
                            ui.end_row();
                        };
                        row("Format", if r.version == 0 { ".cyacd (Version 0)".into() } else { ".cyacd2 (Version 1)".into() });
                        row(tr("Chip-Kennung", "Chip ID"), trf!("{:08X}, Revision {}", "{:08X}, revision {}", r.silicon_id, r.silicon_rev));
                        if let Some(a) = r.app_id {
                            row(tr("Anwendung", "Application"), a.to_string());
                        }
                        if let Some(p) = r.product_id {
                            row(tr("Produkt-Kennung", "Product ID"), format!("{p:08X}"));
                        }
                        row(tr("Prüfverfahren", "Check method"), if r.checksum_crc { "CRC-16".into() } else { tr("Summe", "Sum").into() });
                        row(tr("Datenzeilen", "Data rows"), trf!("{} ({} Bytes)", "{} ({} bytes)", r.rows, r.data_bytes));
                        row(tr("Prüfwert der Datei", "File checksum"), format!("{:04X}", r.fingerprint));
                        if !ok {
                            let list: Vec<String> = r.bad_rows.iter().take(8).map(|n| n.to_string()).collect();
                            row(tr("Fehlerhafte Zeilen", "Faulty rows"), format!("{}{}", list.join(", "), if r.bad_rows.len() > 8 { " …" } else { "" }));
                        }
                    });
                }
            }
        });
        if run && !self.fw_path.trim().is_empty() {
            let path = self.fw_path.trim().trim_matches('"').to_string();
            self.fw_result = Some(match std::fs::read(&path) {
                Ok(bytes) => crate::cyacd::check(&path, &String::from_utf8_lossy(&bytes)),
                Err(e) => Err(trf!("Datei kann nicht gelesen werden: {e}", "Cannot read file: {e}")),
            });
        }
    }

    fn lux_ui(&mut self, ui: &mut egui::Ui, i: usize) {
        let n = self.devices[i].edit.channels.len();
        for c in 0..n {
            let ch = &mut self.devices[i].edit.channels[c];
            if ch.hvac {
                continue;
            }
            card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                if n > 1 {
                    ui.label(RichText::new(trf!("Kanal {}", "Channel {}", c + 1)).size(18.0).strong());
                }
                lux_picker(ui, ("lux", c), &mut ch.lux);
                ui.checkbox(&mut ch.off_above_lux, tr("Ausschalten oberhalb des Luxwerts", "Switch off above lux level"));
            });
            ui.add_space(8.0);
        }
    }

    fn channel_ui(&mut self, ui: &mut egui::Ui, i: usize, c: usize) {
        let two = self.devices[i].model.channels > 1;
        {
            let ch = &mut self.devices[i].edit.channels[c];
            card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                if c == 1 && two {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(tr("Funktion:", "Function:"));
                        ui.selectable_value(&mut ch.hvac, false, tr("Beleuchtung", "Lighting"));
                        ui.selectable_value(&mut ch.hvac, true, tr("HLK (Heizung/Lüftung/Klima)", "HVAC (heating/ventilation/air conditioning)"));
                    });
                }
                if ch.hvac {
                    combo(ui, ("hvon", c), tr("Einschaltverzögerung", "Switch-on delay"), &mut ch.hvac_on_delay, &HVAC_ON, fmt_duration);
                    combo(ui, ("hvoff", c), tr("Ausschaltverzögerung", "Switch-off delay"), &mut ch.hvac_off_delay, &HVAC_OFF, fmt_duration);
                } else {
                    combo(ui, ("off", c), tr("Nachlaufzeit (Ausschaltverzögerung)", "Run-on time (switch-off delay)"), &mut ch.off_delay, &TIMER_230, fmt_duration);
                    lux_picker(ui, ("lux", c), &mut ch.lux);
                    ui.checkbox(&mut ch.off_above_lux, tr("Ausschalten oberhalb des Luxwerts", "Switch off above lux level"));
                    ui.horizontal_wrapped(|ui| {
                        ui.label(tr("Geräte einschalten:", "Switch on devices:"));
                        ui.selectable_value(&mut ch.manual_on, false, tr("Bei erkannter Bewegung", "On detected motion"));
                        ui.selectable_value(&mut ch.manual_on, true, tr("Manuell (z. B. Taster)", "Manually (e.g. push button)"));
                    });
                }
            });
            ui.add_space(8.0);
        }
    }

    fn fine_ui(&mut self, ui: &mut egui::Ui, i: usize) {
        let range = self.devices[i].model.range_m as f32;
        let e = &mut self.devices[i].edit;
        // narrow screens: picture above the settings instead of beside them
        let narrow = ui.available_width() < 760.0;
        let layout = if narrow { egui::Layout::top_down(egui::Align::Center) } else { egui::Layout::left_to_right(egui::Align::Min) };
        ui.with_layout(layout, |ui| {
            let size = if narrow { ui.available_width().min(420.0) } else { ui.available_width().min(420.0).max(280.0) };
            let (r, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
            graphics::coverage(ui.painter(), r, range, e.sens, sens_scale, false);
            ui.vertical(|ui| {
                card_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(tr("Empfindlichkeit des Melders", "Detector sensitivity")).size(18.0).strong());
                    ui.label(RichText::new(tr("Der Erfassungsbereich ist in drei Sektoren zu je 120° geteilt.", "The detection area is divided into three sectors of 120° each.")).color(MUTED()));
                    ui.checkbox(&mut e.sens_all, tr("Alle Sektoren gleich einstellen", "Set all sectors the same"));
                    if e.sens_all {
                        let mut v = e.sens[0];
                        sens_row(ui, tr("Alle Sektoren", "All sectors"), &mut v, AMBER_TEXT());
                        e.sens = [v; 3];
                    } else {
                        for (k, name) in [tr("Sektor A", "Sector A"), tr("Sektor B", "Sector B"), tr("Sektor C", "Sector C")].iter().enumerate() {
                            sens_row(ui, name, &mut e.sens[k], graphics::SECTOR_COLORS[k]);
                        }
                    }
                    ui.add_space(4.0);
                    ui.label(RichText::new(trf!("Nennreichweite {} m. Die Fläche je Stufe ist eine Schätzung für die Vorschau.", "Nominal range {} m. The area per step is an estimate for the preview.", range as u32)).small().color(MUTED()));
                });
            });
        });
    }

    fn info_ui(&mut self, ui: &mut egui::Ui, i: usize, now: f64) {
        let _ = now;
        let kind = self.devices[i].model.kind;
        {
            let d = &mut self.devices[i];
            card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(tr("Melder", "Detector")).size(18.0).strong());
                egui::Grid::new("info").num_columns(2).spacing([24.0, 6.0]).show(ui, |ui| {
                    ui.label(tr("Meldername", "Detector name"));
                    let w = (ui.available_width()).clamp(180.0, 320.0);
                    let r = crate::widgets::counted_field(ui, &mut d.edit.name, NAME_MAX, tr("Eingabefeld", "Input field"), w);
                    r.on_hover_text(trf!("Die maximale Länge des Namens beträgt {NAME_MAX} Zeichen", "The maximum name length is {NAME_MAX} characters"));
                    ui.end_row();
                    for (k, v) in [
                        (tr("Artikelnummer", "Article number"), d.model.article.to_string()),
                        (tr("Typ", "Type"), format!("{} – {}", d.model.short, if d.model.motion { tr("Bewegungsmelder 360°", "Motion detector 360°") } else { tr("Präsenzmelder 360°", "Presence detector 360°") })),
                        (tr("Technik", "Technology"), kind.label().to_string()),
                        (tr("Kanäle", "Channels"), d.model.channels.to_string()),
                        (tr("Reichweite", "Range"), format!("{} m", d.model.range_m)),
                        (tr("Montage", "Mounting"), d.model.mount_text().to_string()),
                        (tr("Adresse", "Address"), d.mac.clone()),
                        ("Firmware", match &d.real {
                            Some(r) if r.sw_text.is_empty() => format!("App {} · Boot {}", crate::niko::show_version(&d.fw_app), crate::niko::show_version(&r.boot)),
                            Some(r) => r.sw_text.clone(),
                            None => format!("App {} · Boot 5.12 · BLE 3.5.2.344", d.fw_app),
                        }),
                        (tr("Aktor-Firmware", "Actor firmware"), match &d.real {
                            Some(r) if !r.actor.is_empty() => crate::niko::show_version(&r.actor),
                            _ => "–".to_string(),
                        }),
                    ] {
                        ui.label(RichText::new(k).color(MUTED()));
                        ui.label(v);
                        ui.end_row();
                    }
                });
            });
        }
        // PIN, templates, factory reset … are on the tools pages (page_tools.rs)
        ui.add_space(8.0);
        self.firmware_ui(ui);
        ui.add_space(8.0);
        let (real, mac, rssi) = {
            let d = &self.devices[i];
            (d.real.is_some(), d.mac.clone(), d.rssi)
        };
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            if real {
                // a real detector: the telegrams really sent over Bluetooth
                ui.label(RichText::new(tr("Kommunikation (Bluetooth)", "Communication (Bluetooth)")).size(18.0).strong());
                ui.label(RichText::new(trf!("Verbunden mit {mac} · Signal {rssi} dBm", "Connected to {mac} · Signal {rssi} dBm")).color(GREEN));
            } else {
                ui.label(RichText::new(tr("Kommunikation (simuliert)", "Communication (simulated)")).size(18.0).strong());
                ui.label(RichText::new(tr("Demo-Melder: die Antworten kommen von einem nachgebildeten Melder in der App.", "Demo detector: the replies come from a simulated detector in the app.")).color(MUTED()));
            }
            if self.log.is_empty() {
                ui.label(RichText::new(tr("Noch nichts gesendet.", "Nothing sent yet.")).color(MUTED()));
            }
            for l in self.log.iter().rev().take(8) {
                ui.label(RichText::new(format!("{:>7.1} s  {}", l.t, l.text)).monospace().color(MUTED()));
            }
        });
    }

    fn walk_ui(&mut self, ui: &mut egui::Ui, i: usize, now: f64) {
        let range = self.devices[i].model.range_m as f32;
        let sens = self.devices[i].edit.sens;
        ui.horizontal(|ui| {
            if !self.walk.running {
                if ui.add(egui::Button::new(RichText::new(tr("▶ Gehtest starten", "▶ Start walk test")).strong().color(Color32::BLACK)).fill(MINT)).clicked() {
                    self.walk = WalkTest { running: true, t0: now, ..Default::default() };
                    self.log.push(LogLine { t: now, text: "→ CFG_WALKTEST_ACTIVE = 1".into() });
                }
            } else if ui.add(egui::Button::new(RichText::new(tr("■ Gehtest beenden", "■ Stop walk test")).strong()).fill(CORAL)).clicked() {
                self.walk.running = false;
                self.log.push(LogLine { t: now, text: "→ CFG_WALKTEST_ACTIVE = 0".into() });
            }
            ui.label(RichText::new(trf!("Erkennungen: {}", "Detections: {}", self.walk.detections)).strong());
        });
        ui.label(RichText::new(tr("Im Gehtest schaltet jede Erkennung das Licht für 5 Sekunden ein. Der Test läuft, bis du ihn beendest.", "During the walk test, every detection switches the light on for 5 seconds. The test runs until you stop it.")).color(MUTED()));
        ui.add_space(6.0);
        // leave room on the right for the lamp beside the picture
        let size = (ui.available_width() - 72.0).min(ui.available_height().max(360.0)).min(520.0).max(200.0);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), size), Sense::hover());
        let light_on = self.walk.running && now < self.walk.light_until;
        let room = egui::Rect::from_center_size(r.center() - vec2(if r.width() < size + 140.0 { 30.0 } else { 0.0 }, 0.0), vec2(size, size));
        let (c, ppm) = graphics::coverage(ui.painter(), room, range, sens, sens_scale, light_on);
        graphics::bulb(ui.painter(), room.right_top() + vec2(24.0, 30.0), 12.0, light_on);
        if self.walk.running {
            // the simulated person walks a looping path through the room
            let t = ((now - self.walk.t0) * 0.12) as f32;
            let rr = range * 1.15 * (0.55 + 0.45 * (t * 1.7).sin());
            let ang = t * 2.0;
            let pos_m = vec2(ang.cos(), ang.sin()) * rr;
            let at = c + pos_m * ppm;
            // inside the detection area of the sector the person stands in?
            let a = (pos_m.y.atan2(pos_m.x) + std::f32::consts::PI / 2.0).rem_euclid(std::f32::consts::TAU);
            let sector = ((a / (std::f32::consts::TAU / 3.0)) as usize).min(2);
            let inside = pos_m.length() <= range * sens_scale(sens[sector]);
            if inside && !self.walk.was_inside {
                self.walk.detections += 1;
                self.walk.light_until = now + WALKTEST_LIGHT_ON_S;
            } else if inside {
                self.walk.light_until = now + WALKTEST_LIGHT_ON_S;
            }
            self.walk.was_inside = inside;
            graphics::person(ui.painter(), at, inside);
            ui.ctx().request_repaint();
        }
    }
}

// ------------------------------------------------------------- widgets ----

use crate::widgets::{close_x, nav_card};

/// Sizes of a detector list card (tablet / smartphone).
struct ListGeom {
    icon_x: f32,
    text_x: f32,
    f1: f32,
    f2: f32,
    phone: bool,
}

impl ListGeom {
    fn new(ui: &egui::Ui) -> Self {
        if compact(ui) {
            ListGeom { icon_x: 34.0, text_x: 76.0, f1: 15.5, f2: 13.0, phone: true }
        } else {
            ListGeom { icon_x: 56.0, text_x: 124.0, f1: 18.0, f2: 14.5, phone: false }
        }
    }
    /// The selected card makes room for the "Verbinden" button below the texts on a phone.
    fn height(&self, selected: bool) -> f32 {
        if self.phone && selected { 176.0 } else { 124.0 }
    }
}

/// Too little room for label and control side by side (phones): the label
/// goes above the control.
fn stacked(ui: &egui::Ui) -> bool {
    ui.available_width() < 560.0
}

fn combo<T: PartialEq + Copy>(ui: &mut egui::Ui, id: impl std::hash::Hash, label: &str, v: &mut T, opts: &[T], fmt: impl Fn(T) -> String) {
    let show = |ui: &mut egui::Ui, w: f32, v: &mut T| {
        egui::ComboBox::from_id_salt(id).width(w).selected_text(fmt(*v)).height(320.0).show_ui(ui, |ui| {
            for o in opts {
                ui.selectable_value(v, *o, fmt(*o));
            }
        });
    };
    if stacked(ui) {
        ui.label(label);
        let w = (ui.available_width() - 24.0).min(280.0);
        show(ui, w, v);
        ui.add_space(4.0);
    } else {
        ui.horizontal(|ui| {
            form_label(ui, label);
            show(ui, 200.0, v);
        });
    }
}

fn lux_picker(ui: &mut egui::Ui, id: impl std::hash::Hash, lux: &mut u32) {
    let _ = id;
    let slider = |ui: &mut egui::Ui, lux: &mut u32| {
        let mut idx = LUX.iter().position(|l| l == lux).unwrap_or(7);
        let r = ui.add(egui::Slider::new(&mut idx, 0..=LUX.len() - 1).show_value(false));
        if r.changed() {
            *lux = LUX[idx];
        }
        ui.label(RichText::new(fmt_lux(*lux)).strong().color(AMBER_TEXT()));
    };
    if stacked(ui) {
        ui.label(tr("Luxwert", "Lux level"));
        ui.horizontal(|ui| {
            ui.spacing_mut().slider_width = (ui.available_width() - 90.0).max(120.0);
            slider(ui, lux);
        });
    } else {
        ui.horizontal(|ui| {
            form_label(ui, tr("Luxwert", "Lux level"));
            slider(ui, lux);
        });
    }
}

fn sens_row(ui: &mut egui::Ui, label: &str, v: &mut u8, col: Color32) {
    if stacked(ui) {
        ui.label(RichText::new(label).color(col));
        ui.horizontal_wrapped(|ui| {
            for (k, n) in sens_names().iter().enumerate() {
                ui.selectable_value(v, k as u8, *n);
            }
        });
    } else {
        ui.horizontal(|ui| {
            ui.add_sized([110.0, 20.0], egui::Label::new(RichText::new(label).color(col)));
            for (k, n) in sens_names().iter().enumerate() {
                ui.selectable_value(v, k as u8, *n);
            }
        });
    }
}

fn form_label(ui: &mut egui::Ui, text: &str) {
    ui.allocate_ui_with_layout(vec2(290.0, 28.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_width(290.0);
        ui.label(text);
    });
}

#[cfg(test)]
mod mac_tests {
    #[test]
    fn normalize() {
        assert_eq!(super::normalize_mac("10b9f714f760").as_deref(), Some("10:B9:F7:14:F7:60"));
        assert_eq!(super::normalize_mac("10-B9-F7-14-F7-60").as_deref(), Some("10:B9:F7:14:F7:60"));
        assert_eq!(super::normalize_mac("10:B9:F7:14:F7"), None);
        assert_eq!(super::normalize_mac("10:B9:F7:14:F7:6G"), None);
    }
}
