// Firmware update for many detectors: download the firmware package once
// (Niko portal), keep it offline, scan continuously, update every detector
// found one after another, keep a list (MAC, type, firmware before/after,
// status) that can be viewed and exported, and optionally rename each detector
// so its version is visible. Package and update rules: MECHANICS.md.

use crate::detble::{FwEvent, FwJob};
use crate::detector::{DetectorTool, Kind, NAME_MAX};
use crate::i18n::tr;
use crate::niko;
use crate::theme::*;
use eframe::egui::{self, Color32, RichText, vec2};
use std::path::PathBuf;
use std::sync::Arc;

/// The app's own folder on Android (set once at start).
pub static APP_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

pub fn data_dir() -> PathBuf {
    // Windows: %APPDATA%; Linux: $XDG_DATA_HOME or ~/.local/share; macOS:
    // ~/Library/Application Support; Android: the app's internal folder.
    if let Some(d) = APP_DIR.get() {
        return d.join("detector_tool");
    }
    let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = if cfg!(windows) {
        env("APPDATA")
    } else if cfg!(target_os = "macos") {
        env("HOME").map(|h| h.join("Library").join("Application Support"))
    } else {
        env("XDG_DATA_HOME").or_else(|| env("HOME").map(|h| h.join(".local").join("share")))
    };
    base.unwrap_or_else(std::env::temp_dir).join("detector_tool")
}

pub fn firmware_dir() -> PathBuf {
    data_dir().join("firmware")
}

fn list_file() -> PathBuf {
    data_dir().join("update_liste.csv")
}

/// Versions carried in the package name (FileSensorVersion: 4 characters at
/// offsets 6, 10, 14, 18, 22, 26, 30 of the 38-character name).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BundleVersions {
    pub s230: String,
    pub slave_bms: String,
    pub dali_comf: String,
    pub bldr: String,
    pub comf_actor: String,
    pub dali_std: String,
    pub std_actor: String,
}

impl BundleVersions {
    pub fn parse(name: &str) -> Option<Self> {
        if name.chars().count() != crate::cloud::BUNDLE_NAME_LEN || !name.is_ascii() {
            return None;
        }
        let at = |o: usize| name[o..o + 4].to_string();
        Some(BundleVersions { s230: at(6), slave_bms: at(10), dali_comf: at(14), bldr: at(18), comf_actor: at(22), dali_std: at(26), std_actor: at(30) })
    }
    pub fn app_for(&self, k: Kind) -> String {
        match k {
            Kind::Master230 | Kind::Slave230 => self.s230.clone(),
            Kind::DaliBms => self.slave_bms.clone(),
            Kind::DaliStandard => self.dali_std.clone(),
            Kind::DaliComfort => self.dali_comf.clone(),
        }
    }
    pub fn actor_for(&self, k: Kind) -> Option<String> {
        match k {
            Kind::DaliStandard => Some(self.std_actor.clone()),
            Kind::DaliComfort => Some(self.comf_actor.clone()),
            _ => None,
        }
    }
    /// Image tags in the package: BL1 bootloader, AP1 230 V, AP3 secondary
    /// DALI/BMS, AP4 DALI comfort, AP6 DALI standard, AP2/AP5 actors.
    pub fn app_tag(k: Kind) -> &'static str {
        match k {
            Kind::Master230 | Kind::Slave230 => "AP1",
            Kind::DaliBms => "AP3",
            Kind::DaliComfort => "AP4",
            Kind::DaliStandard => "AP6",
        }
    }
    pub fn actor_tag(k: Kind) -> Option<&'static str> {
        match k {
            Kind::DaliComfort => Some("AP2"),
            Kind::DaliStandard => Some("AP5"),
            _ => None,
        }
    }
}

/// The images of one package, loaded for a transfer.
pub struct FwImages {
    pub versions: BundleVersions,
    pub files: Vec<(String, String)>,
}

impl FwImages {
    /// First file whose name holds the tag and ".cyacd" (GetCyadFile).
    pub fn image(&self, tag: &str) -> Option<(&str, &str)> {
        self.files.iter().find(|(n, _)| n.contains(tag) && n.to_ascii_lowercase().contains(".cyacd")).map(|(n, t)| (n.as_str(), t.as_str()))
    }
}

pub struct Bundle {
    pub name: String,
    pub dir: PathBuf,
    pub versions: Option<BundleVersions>,
    pub images: Vec<(String, Result<crate::cyacd::Report, String>)>,
}

impl Bundle {
    fn load(zip: PathBuf) -> Self {
        let name = zip.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let dir = crate::cloud::unzip_bundle(&zip).unwrap_or_else(|_| zip.with_extension(""));
        let mut images: Vec<(String, Result<crate::cyacd::Report, String>)> = std::fs::read_dir(&dir)
            .map(|rd| {
                rd.flatten()
                    .filter(|e| e.file_name().to_string_lossy().to_ascii_lowercase().contains(".cyacd"))
                    .map(|e| {
                        let n = e.file_name().to_string_lossy().to_string();
                        let r = std::fs::read(e.path()).map_err(|x| x.to_string()).and_then(|b| crate::cyacd::check(&n, &String::from_utf8_lossy(&b)));
                        (n, r)
                    })
                    .collect()
            })
            .unwrap_or_default();
        images.sort_by(|a, b| a.0.cmp(&b.0));
        Bundle { versions: BundleVersions::parse(&name), name, dir, images }
    }

    fn load_images(&self) -> Result<FwImages, String> {
        let versions = self.versions.clone().ok_or(tr("Paketname ohne Versionsangaben", "Package name without version information"))?;
        let mut files = Vec::new();
        for (n, r) in &self.images {
            if r.is_ok() {
                let text = std::fs::read_to_string(self.dir.join(n)).map_err(|e| e.to_string())?;
                files.push((n.clone(), text));
            }
        }
        Ok(FwImages { versions, files })
    }
}

/// How found detectors get their update (rebuild choice, asked for by the person).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum UpdateMode {
    /// Every found detector is updated, one after another.
    All,
    /// Only ticked detectors are updated, in the order they were ticked.
    Selected,
    /// Each detector has its own "Update" button; clicks are done in order.
    Manual,
}

impl UpdateMode {
    pub fn label(self) -> &'static str {
        match self {
            UpdateMode::All => tr("Alle automatisch", "All automatically"),
            UpdateMode::Selected => tr("Nur nach Auswahl", "Selected only"),
            UpdateMode::Manual => tr("Alle manuell", "All manually"),
        }
    }
    fn hint(self) -> &'static str {
        match self {
            UpdateMode::All => tr("Jeder gefundene Melder wird sofort nacheinander aktualisiert.", "Every detector found is updated immediately, one after another."),
            UpdateMode::Selected => tr(
                "Gefundene Melder werden nur gelistet. Erst wenn das Kästchen vor einem Melder markiert ist, wird er aktualisiert – in der Reihenfolge der Markierung.",
                "Detectors found are only listed. A detector is updated once the box in front of it is ticked – in the order of ticking.",
            ),
            UpdateMode::Manual => tr(
                "Gefundene Melder werden gelistet. Jeder hat einen eigenen Update-Knopf; mehrere Klicks werden in der Reihenfolge der Klicks abgearbeitet.",
                "Detectors found are listed. Each has its own Update button; several clicks are processed in the order of the clicks.",
            ),
        }
    }
    fn key(self) -> &'static str {
        match self {
            UpdateMode::All => "alle",
            UpdateMode::Selected => "auswahl",
            UpdateMode::Manual => "manuell",
        }
    }
    fn from_key(s: &str) -> Option<Self> {
        [UpdateMode::All, UpdateMode::Selected, UpdateMode::Manual].into_iter().find(|m| m.key() == s.trim())
    }
}

fn mode_file() -> PathBuf {
    data_dir().join("update_modus.txt")
}

#[derive(Clone, PartialEq, Debug)]
pub enum Status {
    /// Listed, not chosen for an update yet.
    Found,
    /// In the queue.
    Waiting,
    Running(f32, String),
    Done,
    UpToDate,
    Failed(String),
}

impl Status {
    fn text(&self) -> String {
        match self {
            Status::Found => tr("Gefunden", "Found").into(),
            Status::Waiting => tr("Wartet", "Waiting").into(),
            Status::Running(p, s) => format!("{s} {:.0} %", p * 100.0),
            Status::Done => tr("Aktualisiert", "Updated").into(),
            Status::UpToDate => tr("Bereits aktuell", "Already up to date").into(),
            Status::Failed(m) => trf!("Fehler: {m}", "Error: {m}"),
        }
    }
    fn color(&self) -> Color32 {
        match self {
            Status::Done | Status::UpToDate => GREEN,
            Status::Failed(_) => CORAL,
            Status::Running(..) => AMBER_TEXT(),
            Status::Waiting | Status::Found => MUTED(),
        }
    }
    fn key(&self) -> &'static str {
        match self {
            Status::Found => "gefunden",
            Status::Waiting => "wartet",
            Status::Running(..) => "läuft",
            Status::Done => "aktualisiert",
            Status::UpToDate => "bereits aktuell",
            Status::Failed(_) => "fehler",
        }
    }
}

pub struct Entry {
    pub mac: String,
    pub name: String,
    pub model: String,
    pub fw_before: String,
    pub fw_after: String,
    pub status: Status,
    pub time: String,
    pub renamed: String,
    pub demo: bool,
    kind: Option<Kind>,
    short_id: u8,
    locked: bool,
    id: Option<btleplug::platform::PeripheralId>,
    started_at: f64,
    /// Seen as "Niko Boot": an update was interrupted and the detector waits
    /// in its bootloader.
    pub boot: bool,
    /// Bluetooth address it was seen under (to recognise it in the bootloader).
    address: String,
}

/// Detector kinds a person can pick for a detector stuck in the bootloader
/// (the bootloader does not tell its kind).
/// Type column of a detector found only in the bootloader, kind not known yet.
pub const BOOT_MODEL: &str = "Im Bootloader";

pub const BOOT_KINDS: [Kind; 5] = [Kind::Master230, Kind::Slave230, Kind::DaliBms, Kind::DaliStandard, Kind::DaliComfort];

fn kinds_file() -> PathBuf {
    data_dir().join("update_typen.txt")
}

/// Kinds remembered when an update started: Bluetooth address → kind, so a
/// detector that hangs in the bootloader afterwards is recognised.
fn remembered_kinds() -> Vec<(String, Kind)> {
    std::fs::read_to_string(kinds_file())
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let (a, k) = l.split_once(';')?;
            let k = BOOT_KINDS.get(k.trim().parse::<usize>().ok()?)?;
            Some((a.trim().to_string(), *k))
        })
        .collect()
}

fn remember_kind(address: &str, kind: Kind) {
    if address.is_empty() {
        return;
    }
    let mut v = remembered_kinds();
    v.retain(|(a, _)| !a.eq_ignore_ascii_case(address));
    v.push((address.to_string(), kind));
    let start = v.len().saturating_sub(500);
    let text: String = v[start..].iter().map(|(a, k)| format!("{a};{}\n", BOOT_KINDS.iter().position(|x| x == k).unwrap_or(0))).collect();
    let _ = std::fs::create_dir_all(data_dir());
    let _ = std::fs::write(kinds_file(), text);
}

pub struct FwUpdate {
    pub bundles: Vec<Bundle>,
    pub active: Option<usize>,
    images: Option<(usize, Arc<FwImages>)>,
    pub entries: Vec<Entry>,
    /// Searching for detectors in the surroundings.
    pub auto: bool,
    pub mode: UpdateMode,
    /// MAC addresses waiting for their update, in the order chosen.
    pub queue: Vec<String>,
    pub demo: bool,
    pub rename: bool,
    pub pattern: String,
    pub pin: String,
    pub msg: Option<(String, bool)>,
    /// Bluetooth commands for the app to forward.
    pub requests: Vec<crate::ble::Cmd>,
    pub real_found: Vec<crate::ble::Found>,
    download: Option<crate::cloud::Task<Result<PathBuf, String>>>,
    next_demo_at: f64,
    dirty_list: bool,
    save_list: bool,
    /// update log: steps, repeats and errors of the real updates
    pub log: Vec<String>,
    /// the app ran into an internal error last time (note at the top)
    pub crash_note: bool,
    /// time of the last "Kopieren" (for the short confirmation)
    copied_at: f64,
}

fn log_file() -> PathBuf {
    data_dir().join("update_protokoll.txt")
}

impl FwUpdate {
    pub fn new(persist: bool) -> Self {
        let mut s = FwUpdate {
            bundles: Vec::new(),
            active: None,
            images: None,
            entries: Vec::new(),
            auto: false,
            mode: UpdateMode::Selected,
            queue: Vec::new(),
            demo: true,
            rename: false,
            pattern: "{name}_{version}".into(),
            pin: String::new(),
            msg: None,
            requests: Vec::new(),
            real_found: Vec::new(),
            download: None,
            next_demo_at: 0.0,
            dirty_list: false,
            save_list: persist,
            log: Vec::new(),
            crash_note: false,
            copied_at: -100.0,
        };
        if persist {
            s.reload();
            s.load_list();
            if let Ok(t) = std::fs::read_to_string(log_file()) {
                let lines: Vec<&str> = t.lines().collect();
                s.log = lines[lines.len().saturating_sub(300)..].iter().map(|l| l.to_string()).collect();
            }
            // an internal error last time: into the log, and say so once
            let crashed = crate::crash::take();
            if !crashed.is_empty() {
                for l in &crashed {
                    s.log_line(&trf!("Interner Fehler beim letzten Mal: {l}", "Internal error last time: {l}"));
                }
                s.crash_note = true;
            }
            if let Some(m) = std::fs::read_to_string(mode_file()).ok().and_then(|t| UpdateMode::from_key(&t)) {
                s.mode = m;
            }
        }
        s
    }

    /// Change the mode; "Alle automatisch" queues everything still waiting
    /// for a choice.
    pub fn set_mode(&mut self, m: UpdateMode) {
        self.mode = m;
        if m == UpdateMode::All {
            let found: Vec<String> = self.entries.iter().filter(|e| e.status == Status::Found).map(|e| e.mac.clone()).collect();
            for mac in found {
                self.enqueue(&mac);
            }
        }
        if self.save_list {
            let _ = std::fs::create_dir_all(data_dir());
            let _ = std::fs::write(mode_file(), m.key());
        }
    }

    /// Put a detector in the queue (at the end); returns false if it is
    /// already queued or running.
    pub fn enqueue(&mut self, mac: &str) -> bool {
        let Some(k) = self.entries.iter().position(|e| e.mac.eq_ignore_ascii_case(mac)) else { return false };
        if matches!(self.entries[k].status, Status::Running(..)) || self.queue.iter().any(|q| q.eq_ignore_ascii_case(mac)) {
            return false;
        }
        self.entries[k].status = Status::Waiting;
        self.queue.push(self.entries[k].mac.clone());
        self.dirty_list = true;
        true
    }

    /// Take a detector out of the queue again (unticked).
    pub fn dequeue(&mut self, mac: &str) {
        self.queue.retain(|q| !q.eq_ignore_ascii_case(mac));
        if let Some(e) = self.entries.iter_mut().find(|e| e.mac.eq_ignore_ascii_case(mac)) {
            if e.status == Status::Waiting {
                e.status = Status::Found;
            }
        }
    }

    /// A real firmware transfer runs or the next one waits in the queue: the
    /// screen must stay on (a sleeping phone breaks the transfer off).
    pub fn transferring(&self) -> bool {
        let real_running = self.entries.iter().any(|e| !e.demo && matches!(e.status, Status::Running(..)));
        let real_waiting = self.queue.iter().any(|m| self.entries.iter().any(|e| !e.demo && e.mac.eq_ignore_ascii_case(m)));
        real_running || real_waiting
    }

    /// Place of a detector in the queue (1 = next).
    pub fn queue_pos(&self, mac: &str) -> Option<usize> {
        self.queue.iter().position(|q| q.eq_ignore_ascii_case(mac)).map(|p| p + 1)
    }

    fn reload(&mut self) {
        let mut v: Vec<Bundle> = std::fs::read_dir(firmware_dir())
            .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.extension().map(|x| x.eq_ignore_ascii_case("zip")).unwrap_or(false)).map(Bundle::load).collect())
            .unwrap_or_default();
        v.sort_by(|a, b| a.name.cmp(&b.name));
        self.bundles = v;
        self.images = None;
        // newest package (highest versions in the name) first choice
        self.active = (0..self.bundles.len()).filter(|&k| self.bundles[k].versions.is_some()).max_by(|&a, &b| self.bundles[a].name[6..].cmp(&self.bundles[b].name[6..]));
    }

    /// Keep a package (zip) in the app's folder so it stays available offline.
    pub fn import(&mut self, src: &std::path::Path) {
        let name = src.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if !name.to_ascii_lowercase().ends_with(".zip") {
            self.msg = Some((tr("Bitte das Firmware-Paket (.zip) wählen.", "Please choose the firmware package (.zip).").into(), false));
            return;
        }
        let _ = std::fs::create_dir_all(firmware_dir());
        match std::fs::copy(src, firmware_dir().join(&name)) {
            Ok(_) => {
                self.reload();
                let ok = BundleVersions::parse(&name).is_some();
                self.msg = Some(if ok { (trf!("{name} gespeichert – auch ohne Internet verfügbar.", "{name} saved – also available without internet."), true) } else { (trf!("{name} gespeichert, aber der Name enthält keine Versionsangaben.", "{name} saved, but the name contains no version information."), false) });
            }
            Err(e) => self.msg = Some((trf!("Kopieren fehlgeschlagen: {e}", "Copy failed: {e}"), false)),
        }
    }

    fn versions(&self) -> Option<&BundleVersions> {
        self.active.and_then(|a| self.bundles.get(a)).and_then(|b| b.versions.as_ref())
    }

    /// Version that gets installed on this kind. Demo detectors get a
    /// built-in demo version when no package is stored.
    fn target(&self, kind: Option<Kind>, demo: bool) -> Option<String> {
        match (self.versions(), kind) {
            (Some(v), Some(k)) => Some(v.app_for(k)),
            _ if demo => Some(DEMO_FW_VERSION.to_string()),
            _ => None,
        }
    }

    /// Start the automatic mode right away (used by the `--page` option).
    pub fn start_demo(&mut self, mode: UpdateMode) {
        self.demo = true;
        self.auto = true;
        self.mode = mode;
    }

    /// New name after the update: the pattern with {name}, {version} and
    /// {mac}; the name part is shortened so the result fits the detector's
    /// 13 characters and the version stays readable.
    pub fn new_name(pattern: &str, name: &str, version: &str, mac: &str) -> String {
        let short_mac: String = mac.replace(':', "").chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
        let fixed = pattern.replace("{name}", "").replace("{version}", version).replace("{mac}", &short_mac);
        let room = NAME_MAX.saturating_sub(fixed.chars().count());
        let name_part: String = name.chars().take(room).collect();
        let out = pattern.replace("{name}", &name_part).replace("{version}", version).replace("{mac}", &short_mac);
        out.chars().take(NAME_MAX).collect()
    }

    fn now_text() -> String {
        chrono::Local::now().format("%d.%m.%Y %H:%M").to_string()
    }

    fn add(&mut self, mut e: Entry) {
        let same = |x: &Entry| x.mac.eq_ignore_ascii_case(&e.mac) || (!e.address.is_empty() && x.address.eq_ignore_ascii_case(&e.address));
        if let Some(k) = self.entries.iter().position(same) {
            if matches!(self.entries[k].status, Status::Running(..)) {
                // the update itself switches between application and bootloader
                return;
            }
            if e.id.is_some() {
                self.entries[k].id = e.id;
            }
            if !e.address.is_empty() {
                self.entries[k].address = e.address.clone();
            }
            if self.entries[k].boot != e.boot {
                self.entries[k].boot = e.boot;
                self.dirty_list = true;
            }
            if self.entries[k].kind.is_none() && e.kind.is_some() {
                self.entries[k].kind = e.kind;
                self.entries[k].short_id = e.short_id;
                self.entries[k].locked = e.locked;
                if self.entries[k].model.is_empty() || self.entries[k].model == BOOT_MODEL {
                    self.entries[k].model = e.model.clone();
                }
            }
            // a failed detector that shows up again gets another try (only "Alle automatisch")
            if matches!(self.entries[k].status, Status::Failed(_)) && self.auto && self.mode == UpdateMode::All {
                let mac = self.entries[k].mac.clone();
                self.enqueue(&mac);
            }
            return;
        }
        // listed first; only "Alle automatisch" queues it right away
        e.status = Status::Found;
        let mac = e.mac.clone();
        let known = e.demo || e.kind.is_some();
        self.entries.push(e);
        self.dirty_list = true;
        if self.mode == UpdateMode::All && known {
            self.enqueue(&mac);
        }
    }

    /// Called every frame: finds new detectors while the automatic mode runs
    /// and moves the running updates on.
    pub fn tick(&mut self, now: f64, det: &mut DetectorTool) {
        if let Some(r) = self.download.as_ref().and_then(|t| t.poll()) {
            self.download = None;
            match r {
                Ok(dir) => {
                    self.reload();
                    self.msg = Some((trf!("Firmware-Paket geladen: {}", "Firmware package downloaded: {}", dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()), true));
                }
                Err(e) => self.msg = Some((e, false)),
            }
        }
        if self.auto && self.demo && now >= self.next_demo_at {
            self.next_demo_at = now + 1.6;
            // the next demo detector "comes into range"; first one whose
            // earlier update broke off and that waits in the bootloader
            if !self.entries.iter().any(|e| e.demo && e.mac == DEMO_BOOT_MAC) {
                self.add(Entry {
                    mac: DEMO_BOOT_MAC.into(),
                    name: "Niko Boot".into(),
                    model: Kind::Master230.label().into(),
                    fw_before: String::new(),
                    fw_after: String::new(),
                    status: Status::Waiting,
                    time: Self::now_text(),
                    renamed: String::new(),
                    demo: true,
                    kind: Some(Kind::Master230),
                    short_id: 0,
                    locked: false,
                    id: None,
                    started_at: 0.0,
                    boot: true,
                    address: DEMO_BOOT_MAC.into(),
                });
            } else if let Some(d) = det.devices.iter().find(|d| d.real.is_none() && !self.entries.iter().any(|e| e.mac == d.mac)) {
                let e = Entry {
                    mac: d.mac.clone(),
                    name: d.saved.name.clone(),
                    model: d.model.list_label(),
                    fw_before: d.fw_app.clone(),
                    fw_after: String::new(),
                    status: Status::Waiting,
                    time: Self::now_text(),
                    renamed: String::new(),
                    demo: true,
                    kind: Some(d.model.kind),
                    short_id: d.model.short_id,
                    locked: false,
                    id: None,
                    started_at: 0.0,
                    boot: false,
                    address: String::new(),
                };
                self.add(e);
            }
        }
        if self.auto && !self.demo {
            let remembered = if self.real_found.iter().any(|f| f.name == "Niko Boot") { remembered_kinds() } else { Vec::new() };
            let found: Vec<Entry> = self
                .real_found
                .iter()
                .filter_map(|f| {
                    let a = niko::advert_of(&f.name, &f.manufacturer)?;
                    if a.boot {
                        // interrupted update: list it so it can be updated again;
                        // the kind comes from the list or from the last update start
                        let known = self.entries.iter().find(|e| e.address.eq_ignore_ascii_case(&f.address) || e.mac.eq_ignore_ascii_case(&f.address));
                        let kind = known.and_then(|e| e.kind).or_else(|| remembered.iter().find(|(ad, _)| ad.eq_ignore_ascii_case(&f.address)).map(|(_, k)| *k));
                        return Some(Entry {
                            mac: f.address.clone(),
                            name: "Niko Boot".into(),
                            model: kind.map(|k| k.label().to_string()).unwrap_or_else(|| BOOT_MODEL.into()),
                            fw_before: String::new(),
                            fw_after: String::new(),
                            status: Status::Waiting,
                            time: Self::now_text(),
                            renamed: String::new(),
                            demo: false,
                            kind,
                            short_id: 0,
                            locked: false,
                            id: Some(f.id.clone()),
                            started_at: 0.0,
                            boot: true,
                            address: f.address.clone(),
                        });
                    }
                    let m = crate::detector::model_of(&a)?;
                    Some(Entry {
                        mac: if a.mac.is_empty() { f.address.clone() } else { a.mac.clone() },
                        name: if a.name.is_empty() { m.article.to_string() } else { a.name.clone() },
                        model: m.list_label(),
                        fw_before: String::new(),
                        fw_after: String::new(),
                        status: Status::Waiting,
                        time: Self::now_text(),
                        renamed: String::new(),
                        demo: false,
                        kind: Some(m.kind),
                        short_id: m.short_id,
                        locked: a.locked,
                        id: Some(f.id.clone()),
                        started_at: 0.0,
                        boot: false,
                        address: f.address.clone(),
                    })
                })
                .collect();
            for e in found {
                self.add(e);
            }
        }
        // one update at a time, like the original, in the order of the queue
        let running = self.entries.iter().position(|e| matches!(e.status, Status::Running(..)));
        if running.is_none() && !self.queue.is_empty() {
            let mac = self.queue.remove(0);
            if let Some(k) = self.entries.iter().position(|e| e.mac.eq_ignore_ascii_case(&mac) && e.status == Status::Waiting) {
                self.start(k, now);
                self.dirty_list = true;
            }
        }
        if let Some(k) = self.entries.iter().position(|e| matches!(e.status, Status::Running(..))) {
            if self.entries[k].demo {
                let t = ((now - self.entries[k].started_at) / DEMO_UPDATE_S) as f32;
                let step = if t < 0.08 { tr("Bootloader starten", "Starting bootloader") } else if t < 0.9 { tr("Anwendung übertragen", "Transferring application") } else { tr("Einstellungen wiederherstellen", "Restoring settings") };
                if t >= 1.0 {
                    let v = self.target(self.entries[k].kind, true).unwrap_or_default();
                    let rename = self.rename;
                    let pattern = self.pattern.clone();
                    let e = &mut self.entries[k];
                    e.fw_after = v.clone();
                    e.status = Status::Done;
                    e.boot = false;
                    e.time = Self::now_text();
                    if let Some(d) = det.devices.iter_mut().find(|d| d.mac == e.mac) {
                        d.fw_app = v.clone();
                        if rename {
                            let n = Self::new_name(&pattern, &d.saved.name, &niko::show_version(&v), &d.mac);
                            d.saved.name = n.clone();
                            d.edit.name = n.clone();
                            e.renamed = n;
                        }
                    }
                    let line = trf!("{} {}: Demo-Update fertig, Anwendung jetzt {}", "{} {}: Demo update done, application now {}", e.mac, e.name, niko::show_version(&v));
                    self.dirty_list = true;
                    self.log_line(&line);
                } else {
                    self.entries[k].status = Status::Running(t, step.into());
                }
            }
        }
        if self.dirty_list && self.save_list {
            self.dirty_list = false;
            let _ = std::fs::create_dir_all(data_dir());
            let _ = std::fs::write(list_file(), self.csv());
        }
    }

    fn start(&mut self, k: usize, now: f64) {
        let demo = self.entries[k].demo;
        if !demo && self.entries[k].kind.is_none() {
            self.entries[k].status = Status::Failed(if self.entries[k].boot { tr("Melder-Typ wählen", "Choose detector type").into() } else { tr("Melder-Typ unbekannt", "Detector type unknown").into() });
            return;
        }
        let Some(target) = self.target(self.entries[k].kind, demo) else {
            self.entries[k].status = Status::Failed(tr("kein Firmware-Paket gewählt", "no firmware package chosen").into());
            return;
        };
        if demo {
            if !self.entries[k].fw_before.is_empty() && !niko::is_newer(&target, &self.entries[k].fw_before) {
                self.entries[k].status = Status::UpToDate;
                self.entries[k].fw_after = self.entries[k].fw_before.clone();
            } else {
                self.entries[k].status = Status::Running(0.0, tr("Bootloader starten", "Starting bootloader").into());
                self.entries[k].started_at = now;
                let line = trf!("{} {}: Demo-Update gestartet", "{} {}: Demo update started", self.entries[k].mac, self.entries[k].name);
                self.log_line(&line);
            }
            return;
        }
        let pin = if self.entries[k].locked {
            match crate::detble::pin_number(&self.pin) {
                Some(p) => Some(p),
                None => {
                    self.entries[k].status = Status::Failed(tr("PIN-geschützt – PIN eintragen", "PIN protected – enter the PIN").into());
                    return;
                }
            }
        } else {
            None
        };
        let images = match &self.images {
            Some((a, img)) if Some(*a) == self.active => img.clone(),
            _ => match self.active.and_then(|a| self.bundles.get(a)).map(|b| b.load_images()) {
                Some(Ok(img)) => {
                    let img = Arc::new(img);
                    self.images = Some((self.active.unwrap(), img.clone()));
                    img
                }
                Some(Err(e)) => {
                    self.entries[k].status = Status::Failed(e);
                    return;
                }
                None => {
                    self.entries[k].status = Status::Failed(tr("kein Firmware-Paket gewählt", "no firmware package chosen").into());
                    return;
                }
            },
        };
        let (Some(id), Some(kind)) = (self.entries[k].id.clone(), self.entries[k].kind) else {
            self.entries[k].status = Status::Failed(tr("Melder nicht in Reichweite", "Detector out of range").into());
            return;
        };
        let e = &self.entries[k];
        // remembered so the detector is recognised if the update breaks off in the bootloader
        if self.save_list {
            remember_kind(&e.address, kind);
            if !e.mac.eq_ignore_ascii_case(&e.address) {
                remember_kind(&e.mac, kind);
            }
        }
        // a detector found only in the bootloader has no name of its own to build on
        let rename = (self.rename && e.name != "Niko Boot").then(|| Self::new_name(&self.pattern, &e.name, &niko::show_version(&target), &e.mac));
        let line = trf!("{} {}: Update gestartet ({}, Paket {})", "{} {}: Update started ({}, package {})", e.mac, e.name, kind.label(), self.active.and_then(|a| self.bundles.get(a)).map(|b| b.name.as_str()).unwrap_or("?"));
        self.requests.push(crate::ble::Cmd::FwUpdate(FwJob { id, mac: e.mac.clone(), kind, short_id: e.short_id, pin, images, rename }));
        self.log_line(&line);
        self.entries[k].status = Status::Running(0.0, tr("Verbinden", "Connecting").into());
        self.entries[k].started_at = now;
    }

    /// Progress and results of real updates from the Bluetooth thread.
    pub fn on_event(&mut self, ev: &FwEvent) {
        let find = |s: &mut Self, mac: &str| s.entries.iter().position(|e| e.mac.eq_ignore_ascii_case(mac));
        match ev {
            FwEvent::Versions { mac, app } => {
                if let Some(k) = find(self, mac) {
                    self.entries[k].fw_before = app.clone();
                    self.dirty_list = true;
                }
            }
            FwEvent::Log { mac, line } => {
                let name = self.entries.iter().find(|e| e.mac.eq_ignore_ascii_case(mac)).map(|e| e.name.clone()).unwrap_or_default();
                self.log_line(&format!("{mac} {name}: {line}"));
            }
            FwEvent::Progress { mac, step, frac } => {
                if let Some(k) = find(self, mac) {
                    self.entries[k].status = Status::Running(frac.clamp(0.0, 1.0), step.clone());
                }
            }
            FwEvent::Done { mac, ok, msg, app_after, renamed } => {
                if let Some(k) = find(self, mac) {
                    let e = &mut self.entries[k];
                    e.time = Self::now_text();
                    if *ok {
                        e.status = Status::Done;
                        e.boot = false;
                        e.fw_after = app_after.clone();
                        if let Some(n) = renamed {
                            e.renamed = n.clone();
                        }
                    } else if msg == "BEREITS_AKTUELL" {
                        e.status = Status::UpToDate;
                        e.fw_after = e.fw_before.clone();
                    } else {
                        e.status = Status::Failed(msg.clone());
                    }
                    self.dirty_list = true;
                }
                // keep searching for the next detector
                if self.auto && !self.demo {
                    self.requests.push(crate::ble::Cmd::StartScan);
                }
            }
        }
    }

    /// One line in the update log (shown under the list, kept in
    /// `update_protokoll.txt`).
    pub fn log_line(&mut self, text: &str) {
        let line = format!("{} {text}", chrono::Local::now().format("%d.%m.%Y %H:%M:%S"));
        if self.save_list {
            use std::io::Write;
            let _ = std::fs::create_dir_all(data_dir());
            // the file is started over when it gets large
            let path = log_file();
            if std::fs::metadata(&path).map(|m| m.len() > 1_000_000).unwrap_or(false) {
                let _ = std::fs::remove_file(&path);
            }
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
                let _ = writeln!(f, "{line}");
            }
        }
        self.log.push(line);
        if self.log.len() > 300 {
            self.log.remove(0);
        }
    }

    /// The list as CSV (semicolons and a BOM so spreadsheet programs open it
    /// with umlauts intact).
    pub fn csv(&self) -> String {
        let q = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
        let mut out = String::from("\u{feff}MAC;Name;Typ;Firmware vorher;Firmware nachher;Status;Meldung;Zeit;Neuer Name;Demo\r\n");
        for e in &self.entries {
            let msg = if let Status::Failed(m) = &e.status { m.clone() } else { String::new() };
            out += &[q(&e.mac), q(&e.name), q(&e.model), q(&niko::show_version(&e.fw_before)), q(&niko::show_version(&e.fw_after)), q(e.status.key()), q(&msg), q(&e.time), q(&e.renamed), q(if e.demo { "ja" } else { "nein" })].join(";");
            out += "\r\n";
        }
        out
    }

    fn load_list(&mut self) {
        let Ok(text) = std::fs::read_to_string(list_file()) else { return };
        for line in text.lines().skip(1) {
            let f: Vec<String> = split_csv(line);
            if f.len() < 10 {
                continue;
            }
            let status = match f[5].as_str() {
                "aktualisiert" => Status::Done,
                "bereits aktuell" => Status::UpToDate,
                "fehler" => Status::Failed(f[6].clone()),
                _ => Status::Failed(tr("unterbrochen", "interrupted").into()),
            };
            let unshow = |s: &str| s.replace('.', "");
            self.entries.push(Entry {
                mac: f[0].clone(),
                name: f[1].clone(),
                model: f[2].clone(),
                fw_before: unshow(&f[3]),
                fw_after: unshow(&f[4]),
                status,
                time: f[7].clone(),
                renamed: f[8].clone(),
                demo: f[9] == "ja",
                kind: None,
                short_id: 0,
                locked: false,
                id: None,
                started_at: 0.0,
                boot: false,
                address: String::new(),
            });
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, det: &mut DetectorTool) {
        let now = ui.input(|i| i.time);
        // packages dropped on the window go into the store
        let dropped: Vec<PathBuf> = ui.ctx().input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        for p in dropped {
            self.import(&p);
        }
        self.tick(now, det);
        if self.auto || self.download.is_some() {
            ui.ctx().request_repaint();
        }
        ui.label(title(tr("Firmware-Update", "Firmware update"), title_size(ui, 30.0)));
        ui.add_space(4.0);
        ui.label(RichText::new(tr("Firmware einmal online laden und danach ohne Internet auf beliebig viele Melder übertragen.", "Download the firmware once online, then transfer it to any number of detectors without internet.")).size(if compact(ui) { 15.0 } else { 18.0 }));
        ui.add_space(12.0);
        if self.crash_note {
            egui::Frame::new().fill(CORAL.gamma_multiply(0.12)).stroke(egui::Stroke::new(1.0_f32, CORAL)).corner_radius(12.0).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(tr("Detector+ wurde beim letzten Mal durch einen internen Fehler unterbrochen.", "Detector+ was interrupted by an internal error last time.")).strong().color(CORAL));
                ui.label(tr("Was passiert ist, steht im Update-Protokoll unter der Melder-Liste – bitte mit „Kopieren“ weitergeben.", "What happened is in the update log below the detector list – please pass it on using “Copy”."));
                ui.horizontal_wrapped(|ui| {
                    if ui.button(tr("Protokoll kopieren", "Copy log")).clicked() {
                        crate::clip::copy(ui.ctx(), self.log.join("\n"));
                        self.copied_at = ui.input(|i| i.time);
                    }
                    self.copied_mark(ui);
                    if ui.button(tr("Ausblenden", "Hide")).clicked() {
                        self.crash_note = false;
                    }
                });
            });
            ui.add_space(10.0);
        }
        if ui.available_width() >= 1100.0 {
            // tablet landscape: settings on the left, the detector list on the right
            let lw = (ui.available_width() * 0.44).max(480.0);
            let h = ui.available_height();
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(vec2(lw, h), egui::Layout::top_down(egui::Align::Min), |ui| {
                    egui::ScrollArea::vertical().id_salt("fw_left").auto_shrink([false, false]).show(ui, |ui| {
                        self.auto_card(ui, now);
                        ui.add_space(10.0);
                        self.files_card(ui);
                    });
                });
                ui.add_space(14.0);
                let rw = ui.available_width();
                ui.allocate_ui_with_layout(vec2(rw, h), egui::Layout::top_down(egui::Align::Min), |ui| {
                    egui::ScrollArea::vertical().id_salt("fw_right").auto_shrink([false, false]).show(ui, |ui| self.list_card(ui, true));
                });
            });
            return;
        }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            self.auto_card(ui, now);
            ui.add_space(10.0);
            self.list_card(ui, compact(ui));
            ui.add_space(10.0);
            self.files_card(ui);
        });
    }

    fn files_card(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(tr("Gespeicherte Firmware", "Stored firmware")).size(18.0).strong());
            ui.horizontal_wrapped(|ui| {
                let busy = self.download.is_some();
                if ui.add_enabled(!busy, pill(if busy { tr("Lädt…", "Loading…") } else { tr("Neueste Firmware laden", "Download latest firmware") }).min_size(vec2(200.0, 36.0))).clicked() {
                    self.download = Some(crate::cloud::Task::spawn(&ctx, || crate::cloud::download_firmware(&firmware_dir())));
                    self.msg = Some((tr("Firmware wird vom Niko-Portal geladen…", "Downloading firmware from the Niko portal…").into(), true));
                }
                if busy {
                    ui.spinner();
                }
                if ui.button(tr("Paket hinzufügen…", "Add package…")).clicked() {
                    if let Some(p) = crate::files::pick(None, tr("Firmware-Paket", "Firmware package"), &["zip"]) {
                        self.import(&p);
                    }
                }
                if ui.button(tr("Ordner öffnen", "Open folder")).clicked() {
                    let _ = std::fs::create_dir_all(firmware_dir());
                    crate::cloud::open_url(&firmware_dir().to_string_lossy());
                }
            });
            ui.label(RichText::new(tr("Das Paket enthält die Firmware für alle Bluetooth®-Melder. Es bleibt im Programmordner gespeichert und ist danach ohne Internet nutzbar.", "The package contains the firmware for all Bluetooth® detectors. It stays stored in the program folder and can then be used without internet.")).color(MUTED()));
            if let Some((m, ok)) = &self.msg {
                ui.label(RichText::new(m).color(if *ok { GREEN } else { CORAL }));
            }
            ui.add_space(4.0);
            if self.bundles.is_empty() {
                ui.label(RichText::new(tr("Noch kein Firmware-Paket gespeichert.", "No firmware package stored yet.")).color(MUTED()));
            }
            let mut remove = None;
            for (k, b) in self.bundles.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(b.versions.is_some(), |ui| {
                        if ui.radio(self.active == Some(k), "").clicked() {
                            self.active = Some(k);
                        }
                    });
                    ui.label(RichText::new(&b.name).strong());
                    let ok = b.images.iter().filter(|i| i.1.is_ok()).count();
                    ui.label(RichText::new(trf!("{ok} von {} Dateien in Ordnung", "{ok} of {} files OK", b.images.len())).color(if ok == b.images.len() && ok > 0 { MUTED() } else { CORAL }));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button(tr("Entfernen", "Remove")).clicked() {
                            remove = Some(k);
                        }
                    });
                });
                if let Some(v) = &b.versions {
                    let s = niko::show_version;
                    ui.label(
                        RichText::new(trf!(
                            "230 V {} · Nebenmelder/GLT {} · DALI-2 Standard {} (Aktor {}) · DALI-2 Komfort {} (Aktor {}) · Bootloader {}",
                            "230 V {} · Secondary detector/BMS {} · DALI-2 Standard {} (actor {}) · DALI-2 Comfort {} (actor {}) · Bootloader {}",
                            s(&v.s230),
                            s(&v.slave_bms),
                            s(&v.dali_std),
                            s(&v.std_actor),
                            s(&v.dali_comf),
                            s(&v.comf_actor),
                            s(&v.bldr)
                        ))
                        .color(MUTED()),
                    );
                }
            }
            if let Some(k) = remove {
                let b = &self.bundles[k];
                let _ = std::fs::remove_file(firmware_dir().join(&b.name));
                let _ = std::fs::remove_dir_all(&b.dir);
                self.reload();
            }
        });
    }

    fn auto_card(&mut self, ui: &mut egui::Ui, now: f64) {
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(tr("Alle Melder in der Umgebung aktualisieren", "Update all detectors nearby")).size(18.0).strong());
            ui.label(RichText::new(tr("Während der Suche kommt jeder gefundene Melder in die Liste. Aktualisiert wird immer nur einer zur Zeit; seine Einstellungen werden danach wiederhergestellt.", "While searching, every detector found is added to the list. Only one is updated at a time; its settings are restored afterwards.")).color(MUTED()));
            ui.add_space(6.0);
            ui.label(RichText::new(tr("Update-Modus", "Update mode")).strong());
            let mut m = self.mode;
            ui.horizontal_wrapped(|ui| {
                for o in [UpdateMode::All, UpdateMode::Selected, UpdateMode::Manual] {
                    ui.radio_value(&mut m, o, o.label());
                    ui.add_space(12.0);
                }
            });
            if m != self.mode {
                self.set_mode(m);
            }
            ui.label(RichText::new(self.mode.hint()).color(MUTED()));
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Melder:", "Detectors:"));
                ui.add_enabled_ui(!self.auto, |ui| {
                    ui.selectable_value(&mut self.demo, true, tr("Demo-Melder", "Demo detectors"));
                    ui.selectable_value(&mut self.demo, false, tr("Echte Melder", "Real detectors"));
                });
                if !self.demo {
                    ui.add_space(20.0);
                    ui.label(tr("PIN für geschützte Melder:", "PIN for protected detectors:"));
                    ui.add(egui::TextEdit::singleline(&mut self.pin).password(true).desired_width(70.0));
                    self.pin.retain(|c| c.is_ascii_digit());
                    self.pin.truncate(4);
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut self.rename, tr("Nach dem Update umbenennen", "Rename after the update"));
                ui.add_enabled(self.rename, egui::TextEdit::singleline(&mut self.pattern).desired_width(180.0));
            });
            let v = self.target(Some(Kind::Master230), true).unwrap_or_default();
            ui.label(RichText::new(trf!("z. B. „{}“ · {{name}}, {{version}}, {{mac}} · höchstens {} Zeichen", "e.g. “{}” · {{name}}, {{version}}, {{mac}} · at most {} characters", Self::new_name(&self.pattern, "353-601221", &niko::show_version(&v), "10:B9:F7:33:6F:22"), NAME_MAX)).color(MUTED()));
            ui.add_space(6.0);
            let label = match (self.auto, self.mode) {
                (true, UpdateMode::All) => tr("Automatisches Update beenden", "Stop automatic update"),
                (false, UpdateMode::All) => tr("Automatisches Update starten", "Start automatic update"),
                (true, _) => tr("Suche beenden", "Stop search"),
                (false, _) => tr("Melder suchen", "Search detectors"),
            };
            let can = self.auto || self.demo || self.versions().is_some();
            if self.demo && self.versions().is_none() {
                ui.label(RichText::new(trf!("Demo: ohne Firmware-Paket wird eine eingebaute Demo-Version {} verwendet.", "Demo: without a firmware package, a built-in demo version {} is used.", niko::show_version(DEMO_FW_VERSION))).color(MUTED()));
            }
            if ui.add_enabled(can, pill(label).min_size(vec2(ui.available_width().min(320.0), 46.0))).clicked() {
                self.auto = !self.auto;
                self.next_demo_at = now;
                if !self.demo {
                    self.requests.push(if self.auto { crate::ble::Cmd::StartScan } else { crate::ble::Cmd::StopScan });
                }
            }
            if !can {
                ui.label(RichText::new(tr("Lade zuerst ein Firmware-Paket.", "Load a firmware package first.")).color(MUTED()));
            }
            if self.auto {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(if self.demo { tr("Suche Demo-Melder…", "Searching for demo detectors…") } else { tr("Suche Melder in der Umgebung…", "Searching for detectors nearby…") });
                });
            }
            if self.transferring() {
                ui.label(RichText::new(tr("☀ Der Bildschirm bleibt an, bis die Übertragung fertig ist.", "☀ The screen stays on until the transfer is finished.")).color(AMBER_TEXT()));
            }
        });
    }

    fn list_card(&mut self, ui: &mut egui::Ui, narrow: bool) {
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            let done = self.entries.iter().filter(|e| e.status == Status::Done).count();
            let failed = self.entries.iter().filter(|e| matches!(e.status, Status::Failed(_))).count();
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(tr("Melder-Liste", "Detector list")).size(18.0).strong());
                let boot = self.entries.iter().filter(|e| e.boot).count();
                let extra = if boot > 0 { trf!(" · {boot} im Bootloader", " · {boot} in bootloader") } else { String::new() };
                ui.label(RichText::new(trf!("{} Melder · {} aktualisiert · {} Fehler{extra}", "{} detectors · {} updated · {} errors{extra}", self.entries.len(), done, failed)).color(MUTED()));
            });
            if self.mode != UpdateMode::All && self.entries.iter().any(|e| e.status == Status::Found) {
                ui.label(RichText::new(if self.mode == UpdateMode::Selected { tr("Kästchen markieren = Melder aktualisieren.", "Tick the box = update the detector.") } else { tr("„Update“ drücken = Melder einreihen; die Reihenfolge der Klicks gilt.", "Press “Update” = queue the detector; the order of clicks applies.") }).color(AMBER_TEXT()));
            }
            ui.horizontal_wrapped(|ui| {
                {
                    let running = self.entries.iter().any(|e| matches!(e.status, Status::Running(..)));
                    if ui.add_enabled(!self.auto && !running, egui::Button::new(tr("Liste leeren", "Clear list"))).clicked() {
                        self.entries.clear();
                        self.queue.clear();
                        self.dirty_list = true;
                    }
                    if ui.button(tr("Exportieren (CSV)…", "Export (CSV)…")).clicked() {
                        if let Some(p) = crate::files::save("melder-firmware.csv", "CSV", &["csv"]) {
                            self.msg = Some(match std::fs::write(&p, self.csv()) {
                                Ok(()) => (trf!("Liste exportiert: {}", "List exported: {}", p.display()), true),
                                Err(e) => (trf!("Export fehlgeschlagen: {e}", "Export failed: {e}"), false),
                            });
                        }
                    }
                    if failed > 0 && ui.button(tr("Fehler erneut versuchen", "Retry errors")).clicked() {
                        let macs: Vec<String> = self.entries.iter().filter(|e| matches!(e.status, Status::Failed(_))).map(|e| e.mac.clone()).collect();
                        for m in macs {
                            self.enqueue(&m);
                        }
                    }
                    let open = self.entries.iter().filter(|e| e.status == Status::Found).count();
                    if self.mode != UpdateMode::All && open > 0 && ui.button(if self.mode == UpdateMode::Selected { tr("Alle markieren", "Tick all") } else { tr("Alle einreihen", "Queue all") }).clicked() {
                        let macs: Vec<String> = self.entries.iter().filter(|e| e.status == Status::Found).map(|e| e.mac.clone()).collect();
                        for m in macs {
                            self.enqueue(&m);
                        }
                    }
                }
            });
            ui.add_space(4.0);
            if self.entries.is_empty() {
                ui.label(RichText::new(tr("Noch keine Melder in der Liste.", "No detectors in the list yet.")).color(MUTED()));
                self.log_ui(ui);
                return;
            }
            let mut add: Vec<String> = Vec::new();
            let mut remove: Vec<String> = Vec::new();
            let mut set_kind: Vec<(String, Kind)> = Vec::new();
            if narrow {
                // phone: one small block per detector
                for e in &self.entries {
                    ui.separator();
                    ui.horizontal(|ui| {
                        self.pick_cell(ui, e, &mut add, &mut remove);
                        ui.vertical(|ui| {
                            ui.label(RichText::new(if e.renamed.is_empty() { e.name.clone() } else { format!("{} → {}", e.name, e.renamed) }).strong());
                            ui.label(RichText::new(format!("{} · {}", model_text(&e.model), e.mac)).small().color(MUTED()));
                            if !e.fw_before.is_empty() || !e.fw_after.is_empty() {
                                ui.label(RichText::new(format!("Firmware {} → {}", niko::show_version(&e.fw_before), niko::show_version(&e.fw_after))).small().color(MUTED()));
                            }
                            let w = ui.available_width().clamp(200.0, 380.0);
                            Self::status_cell(ui, e, w, &mut set_kind);
                        });
                    });
                }
            } else {
                egui::Grid::new("fwlist").striped(true).num_columns(8).spacing([18.0, 6.0]).min_col_width(40.0).show(ui, |ui| {
                    for h in [self.mode_column(), tr("MAC-Adresse", "MAC address"), "Name", tr("Typ", "Type"), tr("Firmware vorher", "Firmware before"), tr("Firmware nachher", "Firmware after"), "Status", tr("Zeit", "Time")] {
                        ui.label(RichText::new(h).strong());
                    }
                    ui.end_row();
                    for e in &self.entries {
                        self.pick_cell(ui, e, &mut add, &mut remove);
                        ui.label(RichText::new(&e.mac).monospace());
                        if e.renamed.is_empty() {
                            ui.label(&e.name);
                        } else {
                            ui.label(format!("{} → {}", e.name, e.renamed));
                        }
                        ui.label(model_text(&e.model));
                        ui.label(niko::show_version(&e.fw_before));
                        ui.label(niko::show_version(&e.fw_after));
                        Self::status_cell(ui, e, 220.0, &mut set_kind);
                        ui.label(RichText::new(&e.time).color(MUTED()));
                        ui.end_row();
                    }
                });
            }
            for (m, k) in set_kind {
                if let Some(e) = self.entries.iter_mut().find(|e| e.mac == m) {
                    e.kind = Some(k);
                    e.model = k.label().to_string();
                    if matches!(e.status, Status::Failed(_)) {
                        e.status = Status::Found;
                    }
                    self.dirty_list = true;
                }
            }
            for m in add {
                self.enqueue(&m);
            }
            for m in remove {
                self.dequeue(&m);
            }
            self.log_ui(ui);
        });
    }

    /// "✔ Kopiert" for a few seconds after copying.
    fn copied_mark(&self, ui: &mut egui::Ui) {
        let since = ui.input(|i| i.time) - self.copied_at;
        if (0.0..3.0).contains(&since) {
            ui.label(RichText::new(tr("✔ Kopiert", "✔ Copied")).color(GREEN).strong());
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
        }
    }

    /// "Update-Protokoll": the last steps, repeats and errors, to copy and
    /// send along when an update breaks off.
    fn log_ui(&mut self, ui: &mut egui::Ui) {
        if self.log.is_empty() {
            return;
        }
        ui.add_space(6.0);
        egui::CollapsingHeader::new(RichText::new(match (self.log.len(), crate::i18n::en()) {
            (1, false) => "Update-Protokoll (1 Eintrag)".to_string(),
            (1, true) => "Update log (1 entry)".to_string(),
            (n, _) => trf!("Update-Protokoll ({} Einträge)", "Update log ({} entries)", n),
        }).strong()).id_salt("fw_log").default_open(self.crash_note).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr("Kopieren", "Copy")).clicked() {
                    crate::clip::copy(ui.ctx(), self.log.join("\n"));
                    self.copied_at = ui.input(|i| i.time);
                }
                self.copied_mark(ui);
                if !cfg!(target_os = "android") && self.save_list && ui.button(tr("Datei öffnen", "Open file")).clicked() {
                    crate::cloud::open_url(&log_file().to_string_lossy());
                }
                if ui.button(tr("Leeren", "Clear")).clicked() {
                    self.log.clear();
                    if self.save_list {
                        let _ = std::fs::write(log_file(), "");
                    }
                }
            });
            egui::ScrollArea::vertical().id_salt("fw_log_scroll").max_height(220.0).stick_to_bottom(true).show(ui, |ui| {
                for l in self.log.iter().rev().take(60).collect::<Vec<_>>().into_iter().rev() {
                    let low = l.to_lowercase();
                    let bad = ["fehler", "abgebrochen", "fehlgeschlagen", "error", "aborted", "failed"].iter().any(|w| low.contains(w));
                    ui.label(RichText::new(l).small().monospace().color(if bad { CORAL } else { MUTED() }));
                }
            });
        });
    }

    fn mode_column(&self) -> &'static str {
        match self.mode {
            UpdateMode::All => tr("Nr.", "No."),
            UpdateMode::Selected => tr("Auswahl", "Select"),
            UpdateMode::Manual => "Update",
        }
    }

    fn status_cell(ui: &mut egui::Ui, e: &Entry, w: f32, set_kind: &mut Vec<(String, Kind)>) {
        if let Status::Running(p, _) = &e.status {
            ui.add(egui::ProgressBar::new(*p).desired_width(w).text(e.status.text()).fill(AMBER_BAR()));
            return;
        }
        if !e.boot {
            ui.label(RichText::new(e.status.text()).color(e.status.color()));
            return;
        }
        ui.vertical(|ui| {
            ui.label(RichText::new(tr("⚠ Hängt im Bootloader – Update war abgebrochen", "⚠ Stuck in the bootloader – update was aborted")).color(CORAL).strong());
            if matches!(e.status, Status::Failed(_)) {
                ui.label(RichText::new(e.status.text()).color(e.status.color()));
            }
            // the bootloader does not tell the kind: the person picks it
            let mut k = e.kind;
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(tr("Typ:", "Type:")).color(MUTED()));
                egui::ComboBox::from_id_salt(("bootkind", &e.mac)).selected_text(k.map(|k| k.label()).unwrap_or(tr("bitte wählen", "please choose"))).show_ui(ui, |ui| {
                    for o in BOOT_KINDS {
                        ui.selectable_value(&mut k, Some(o), o.label());
                    }
                });
            });
            if k != e.kind {
                if let Some(k) = k {
                    set_kind.push((e.mac.clone(), k));
                }
            }
            ui.label(RichText::new(if e.kind.is_some() { tr("Erneut aktualisieren, dann startet der Melder wieder normal.", "Update again, then the detector starts normally again.") } else { tr("Typ wie auf dem Melder angegeben wählen, dann aktualisieren.", "Choose the type as printed on the detector, then update.") }).small().color(MUTED()));
        });
    }

    /// First column: tick box ("Nur nach Auswahl"), Update button ("Alle
    /// manuell") or only the place in the queue.
    fn pick_cell(&self, ui: &mut egui::Ui, e: &Entry, add: &mut Vec<String>, remove: &mut Vec<String>) {
        let pos = self.queue_pos(&e.mac);
        let running = matches!(e.status, Status::Running(..));
        let can_pick = !running && !matches!(e.status, Status::Done | Status::UpToDate) && (e.demo || e.kind.is_some());
        ui.horizontal(|ui| {
            match self.mode {
                UpdateMode::Selected => {
                    // square tick box (amber with a tick when marked)
                    let on = pos.is_some() || running || matches!(e.status, Status::Done | Status::UpToDate);
                    let enabled = can_pick || pos.is_some();
                    let (r, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), if enabled { egui::Sense::click() } else { egui::Sense::hover() });
                    let b = egui::Rect::from_center_size(r.center(), vec2(22.0, 22.0));
                    let p = ui.painter();
                    let edge = if enabled { TEXT() } else { DISABLED() };
                    if on {
                        p.rect_filled(b, 4.0, if enabled { AMBER } else { CARD_HI() });
                        let s = egui::Stroke::new(2.2_f32, if enabled { ON_AMBER } else { TEXT() });
                        p.line_segment([b.left_center() + vec2(5.0, 0.0), b.center_bottom() + vec2(-2.0, -6.0)], s);
                        p.line_segment([b.center_bottom() + vec2(-2.0, -6.0), b.right_top() + vec2(-5.0, 6.0)], s);
                    } else {
                        p.rect_stroke(b, 4.0, egui::Stroke::new(1.6_f32, edge), egui::StrokeKind::Inside);
                    }
                    if resp.on_hover_text(tr("Markieren = aktualisieren", "Tick = update")).clicked() {
                        if pos.is_some() { remove.push(e.mac.clone()) } else { add.push(e.mac.clone()) }
                    }
                }
                UpdateMode::Manual => {
                    if pos.is_some() {
                        if ui.small_button(tr("Abbrechen", "Cancel")).clicked() {
                            remove.push(e.mac.clone());
                        }
                    } else if ui.add_enabled(can_pick, egui::Button::new(RichText::new("Update").strong().color(ON_AMBER)).fill(AMBER).corner_radius(12.0)).clicked() {
                        add.push(e.mac.clone());
                    }
                }
                UpdateMode::All => {}
            }
            if let Some(p) = pos {
                ui.label(RichText::new(format!("#{p}")).color(AMBER_TEXT()).strong());
            }
        });
    }
}

/// The type column of a detector that is only known as "Niko Boot".
fn model_text(m: &str) -> &str {
    if m == BOOT_MODEL { tr("Im Bootloader", "In bootloader") } else { m }
}

/// Seconds a simulated demo update takes.
pub const DEMO_UPDATE_S: f64 = 6.0;
/// Version of the built-in demo firmware.
pub const DEMO_FW_VERSION: &str = "0219";
/// Address of the demo detector that hangs in the bootloader.
pub const DEMO_BOOT_MAC: &str = "10:B9:F7:00:B0:07";

fn split_csv(line: &str) -> Vec<String> {
    let line = line.trim_start_matches('\u{feff}');
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cur.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            ';' if !quoted => out.push(std::mem::take(&mut cur)),
            c => cur.push(c),
        }
    }
    out.push(cur);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_versions() {
        let n = FwUpdate::new_name("{name}_{version}", "353-601221", "02.19", "10:B9:F7:33:6F:22");
        assert_eq!(n, "353-601_02.19");
        assert!(n.chars().count() <= NAME_MAX);
        assert_eq!(FwUpdate::new_name("FW{version}-{mac}", "x", "1.2", "10:B9:F7:33:6F:22"), "FW1.2-6F22");
        let v = BundleVersions::parse("NIKOFW0219010502190602021902180218.zip").unwrap();
        assert_eq!(v.s230, "0219");
        assert_eq!(v.slave_bms, "0105");
        assert_eq!(v.bldr, "0602");
        assert_eq!(v.app_for(Kind::DaliStandard), "0218");
        assert_eq!(v.actor_for(Kind::DaliStandard).as_deref(), Some("0218"));
        assert!(BundleVersions::parse("short.zip").is_none());
    }

    #[test]
    fn phases() {
        let v = BundleVersions { s230: "0219".into(), slave_bms: "0219".into(), dali_comf: "0219".into(), bldr: "0602".into(), comf_actor: "0105".into(), dali_std: "0219".into(), std_actor: "0105".into() };
        let p = crate::detble::plan(Kind::Master230, &v, "0218", "602", "", false);
        assert_eq!(p.iter().map(|x| x.0).collect::<Vec<_>>(), vec!["AP1"]);
        let p = crate::detble::plan(Kind::DaliComfort, &v, "0218", "601", "0104", false);
        assert_eq!(p.iter().map(|x| x.0).collect::<Vec<_>>(), vec!["BL1", "AP4", "AP2"]);
        assert!(crate::detble::plan(Kind::Slave230, &v, "0219", "602", "", false).is_empty());
    }

    fn demo_entry(mac: &str) -> Entry {
        Entry { mac: mac.into(), name: mac.into(), model: String::new(), fw_before: "0218".into(), fw_after: String::new(), status: Status::Waiting, time: String::new(), renamed: String::new(), demo: true, kind: Some(Kind::Master230), short_id: 1, locked: false, id: None, started_at: 0.0, boot: false, address: String::new() }
    }

    #[test]
    fn only_whole_bootloader_frames_count_as_answer() {
        use crate::detble::is_boot_frame;
        assert!(is_boot_frame(&[0x01, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0x17]));
        assert!(is_boot_frame(&[0x01, 0x00, 0x01, 0x00, 0x05, 0xFA, 0xFF, 0x17]));
        // a detector telegram, a cut-off frame, a frame with a wrong length
        assert!(!is_boot_frame(&crate::niko::telegram(17, &[1])));
        assert!(!is_boot_frame(&[0x01, 0x00, 0x04, 0x00, 0x05]));
        assert!(!is_boot_frame(&[0x01, 0x00, 0x02, 0x00, 0x05, 0xFA, 0xFF, 0x17]));
    }

    #[test]
    fn log_keeps_the_last_lines() {
        let mut f = FwUpdate::new(false);
        for k in 0..320 {
            f.log_line(&format!("Zeile {k}"));
        }
        assert_eq!(f.log.len(), 300);
        assert!(f.log.last().unwrap().ends_with("Zeile 319"));
    }

    #[test]
    fn screen_stays_on_while_transferring() {
        let mut f = FwUpdate::new(false);
        f.set_mode(UpdateMode::Manual);
        f.add(demo_entry("D"));
        let mut e = demo_entry("R");
        e.demo = false;
        f.add(e);
        assert!(!f.transferring());
        f.enqueue("D");
        assert!(!f.transferring(), "demo detectors do not keep the screen on");
        f.enqueue("R");
        assert!(f.transferring());
        f.dequeue("R");
        f.entries[1].status = Status::Running(0.3, "Anwendung übertragen".into());
        assert!(f.transferring());
        f.entries[1].status = Status::Done;
        assert!(!f.transferring());
    }

    #[test]
    fn stuck_in_bootloader() {
        let mut f = FwUpdate::new(false);
        f.set_mode(UpdateMode::All);
        // a real detector whose update failed ...
        let mut e = demo_entry("10:B9:F7:00:00:01");
        e.demo = false;
        e.address = "10:B9:F7:00:00:01".into();
        e.kind = Some(Kind::DaliComfort);
        f.add(e);
        f.queue.clear();
        f.entries[0].status = Status::Failed("Verbindung verloren".into());
        // ... shows up as "Niko Boot": same row, kind kept, marked
        let mut b = demo_entry("10:b9:f7:00:00:01");
        b.demo = false;
        b.address = "10:b9:f7:00:00:01".into();
        b.kind = None;
        b.boot = true;
        f.add(b);
        assert_eq!(f.entries.len(), 1);
        assert!(f.entries[0].boot);
        assert_eq!(f.entries[0].kind, Some(Kind::DaliComfort));
        // an unknown one in the bootloader waits for its kind instead of starting
        let mut u = demo_entry("10:B9:F7:00:00:02");
        u.demo = false;
        u.address = "10:B9:F7:00:00:02".into();
        u.kind = None;
        u.boot = true;
        f.add(u);
        assert_eq!(f.entries[1].status, Status::Found);
        assert!(f.queue_pos("10:B9:F7:00:00:02").is_none());
        // in the bootloader the plan rewrites bootloader and application
        let v = BundleVersions::parse("NIKOFW0219010502190602021902180218.zip").unwrap();
        let p = crate::detble::plan(Kind::Master230, &v, "", "", "", true);
        assert_eq!(p.iter().map(|x| x.0).collect::<Vec<_>>(), vec!["BL1", "AP1"]);
    }

    #[test]
    fn update_modes() {
        let mut det = crate::detector::DetectorTool::new();
        // "Nur nach Auswahl": listed, nothing starts until ticked
        let mut f = FwUpdate::new(false);
        f.set_mode(UpdateMode::Selected);
        for m in ["A", "B", "C"] {
            f.add(demo_entry(m));
        }
        assert!(f.entries.iter().all(|e| e.status == Status::Found));
        f.tick(0.0, &mut det);
        assert!(!f.entries.iter().any(|e| matches!(e.status, Status::Running(..))));
        // "Alle manuell": clicked C then A -> C first, then A
        f.set_mode(UpdateMode::Manual);
        assert!(f.enqueue("C") && f.enqueue("A"));
        assert!(!f.enqueue("A"));
        assert_eq!(f.queue_pos("A"), Some(2));
        f.tick(0.0, &mut det);
        assert!(matches!(f.entries[2].status, Status::Running(..)));
        assert_eq!(f.queue, vec!["A".to_string()]);
        // "Alle automatisch": everything left is queued
        f.set_mode(UpdateMode::All);
        assert_eq!(f.queue, vec!["A".to_string(), "B".to_string()]);
        // unticking takes it out again
        f.dequeue("B");
        assert_eq!(f.entries[1].status, Status::Found);
    }

    #[test]
    fn csv_roundtrip() {
        let line = "\"a;b\";\"x \"\"y\"\"\";\"\"";
        assert_eq!(split_csv(line), vec!["a;b", "x \"y\"", ""]);
    }
}
