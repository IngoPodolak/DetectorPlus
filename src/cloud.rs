// Cloud functions of the original (Niko detector tool portal), see
// MECHANICS.md "Cloud": account login, then projects, saved detector settings,
// templates, settings by MAC address and the maintenance log - read only, so
// the account's real data cannot be damaged. Also the firmware download.
// Network calls run on a worker thread; the window never waits for them.

use crate::i18n::tr;
use crate::theme::*;
use eframe::egui::{self, RichText};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

pub const PORTAL: &str = "https://detectortoolportal.niko.eu";
/// RestClientBase: 20 s per call.
const TIMEOUT_S: u64 = 20;
/// Firmware bundle names have exactly 38 characters (FirmwareService).
pub const BUNDLE_NAME_LEN: usize = 38;

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(TIMEOUT_S)).user_agent("detector-tool-desktop").build()
}

/// Field by name, ignoring upper/lower case (the server's casing is not known).
pub fn field<'a>(v: &'a Value, name: &str) -> Option<&'a Value> {
    v.as_object()?.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v)
}

pub fn text(v: &Value, name: &str) -> String {
    match field(v, name) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(x) => x.to_string(),
    }
}

fn err_text(e: ureq::Error) -> String {
    match e {
        ureq::Error::Status(401, _) | ureq::Error::Status(403, _) => tr("Anmeldung abgelehnt (E-Mail oder Passwort falsch).", "Login rejected (wrong e-mail or password).").into(),
        ureq::Error::Status(404, _) => tr("Nicht gefunden.", "Not found.").into(),
        ureq::Error::Status(c, _) => trf!("Server antwortet mit Fehler {c}.", "The server responded with error {c}."),
        ureq::Error::Transport(t) => trf!("Keine Verbindung zum Portal: {t}", "No connection to the portal: {t}"),
    }
}

/// HTTP Basic credentials, as the original sends them after login.
#[derive(Clone)]
pub struct Account {
    pub email: String,
    pub password: String,
    pub name: String,
}

fn basic(a: &Account) -> String {
    let raw = format!("{}:{}", a.email, a.password);
    format!("Basic {}", base64(raw.as_bytes()))
}

fn base64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            if k <= c.len() {
                s.push(T[(n >> (18 - 6 * k) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

/// POST /api/Account/Login {email,password}; success needs an e-mail back.
pub fn login(email: &str, password: &str) -> Result<Account, String> {
    let r = agent().post(&format!("{PORTAL}/api/Account/Login")).send_json(serde_json::json!({"email": email, "password": password})).map_err(err_text)?;
    let v: Value = r.into_json().map_err(|e| e.to_string())?;
    if text(&v, "Email").is_empty() {
        return Err(tr("Anmeldung fehlgeschlagen.", "Login failed.").into());
    }
    let name = format!("{} {}", text(&v, "FirstName"), text(&v, "LastName")).trim().to_string();
    Ok(Account { email: email.into(), password: password.into(), name })
}

pub fn get(path: &str, auth: Option<&Account>) -> Result<Value, String> {
    let mut req = agent().get(&format!("{PORTAL}{path}"));
    if let Some(a) = auth {
        req = req.set("Authorization", &basic(a));
    }
    req.call().map_err(err_text)?.into_json().map_err(|e| e.to_string())
}

/// GET api/firmware/download?version=5 -> {url, fileName}
pub fn firmware_info() -> Result<(String, String), String> {
    let v = get("/api/firmware/download?version=5", None)?;
    let (url, name) = (text(&v, "Url"), text(&v, "FileName"));
    if name.chars().count() != BUNDLE_NAME_LEN || url.is_empty() {
        return Err(tr("Das Portal hat keine gültige Firmware gemeldet.", "The portal did not report a valid firmware.").into());
    }
    Ok((url, name))
}

/// Download the current firmware bundle into `dir` (kept for offline use) and
/// unpack it into `dir/<name without .zip>/`. Returns the bundle folder.
pub fn download_firmware(dir: &Path) -> Result<PathBuf, String> {
    let (url, name) = firmware_info()?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let zip_path = dir.join(&name);
    if !zip_path.exists() {
        let r = agent().get(&url).call().map_err(err_text)?;
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut r.into_reader(), &mut bytes).map_err(|e| e.to_string())?;
        std::fs::write(&zip_path, &bytes).map_err(|e| e.to_string())?;
    }
    unzip_bundle(&zip_path)
}

/// Unpack a bundle zip next to it (existing files are kept, like the original).
pub fn unzip_bundle(zip_path: &Path) -> Result<PathBuf, String> {
    let stem = zip_path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let out = zip_path.with_file_name(&stem);
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let f = std::fs::File::open(zip_path).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| trf!("Firmware-Paket beschädigt: {e}", "Firmware package is damaged: {e}"))?;
    for i in 0..z.len() {
        let mut e = z.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = e.enclosed_name() else { continue };
        let Some(fname) = rel.file_name() else { continue };
        if e.is_dir() {
            continue;
        }
        let target = out.join(fname);
        if !target.exists() {
            let mut buf = Vec::new();
            std::io::Read::read_to_end(&mut e, &mut buf).map_err(|e| e.to_string())?;
            std::fs::write(&target, buf).map_err(|e| e.to_string())?;
        }
    }
    Ok(out)
}

/// A call running on a worker thread.
pub struct Task<T>(mpsc::Receiver<T>);

impl<T: Send + 'static> Task<T> {
    pub fn spawn(ctx: &egui::Context, f: impl FnOnce() -> T + Send + 'static) -> Self {
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(f());
            ctx.request_repaint();
        });
        Task(rx)
    }
    pub fn poll(&self) -> Option<T> {
        self.0.try_recv().ok()
    }
}

/// Android: opens a link or a saved file through the Android shell (set by
/// `set_opener` in lib.rs); the desktop uses the system's open command.
pub static OPENER: std::sync::OnceLock<fn(&str)> = std::sync::OnceLock::new();

pub fn open_url(url: &str) {
    if let Some(f) = OPENER.get() {
        f(url);
        return;
    }
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer").arg(url).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
}

fn date(ms: &Value) -> String {
    match ms.as_i64() {
        Some(t) if t > 0 => chrono::DateTime::from_timestamp_millis(t).map(|d| d.with_timezone(&chrono::Local).format("%d.%m.%Y %H:%M").to_string()).unwrap_or_default(),
        _ => String::new(),
    }
}

#[derive(Default)]
struct Data {
    projects: Vec<Value>,
    settings: Vec<Value>,
    templates: Vec<Value>,
    received: Vec<Value>,
}

pub struct Cloud {
    email: String,
    password: String,
    account: Option<Account>,
    busy: Option<Task<Result<Account, String>>>,
    loading: Option<Task<Result<Data, String>>>,
    data: Data,
    msg: Option<(String, bool)>,
    mac: String,
    mac_task: Option<Task<(Result<Value, String>, Result<Value, String>)>>,
    by_mac: Vec<Value>,
    log: Vec<Value>,
}

fn email_file() -> PathBuf {
    crate::fwupdate::data_dir().join("cloud_email.txt")
}

impl Cloud {
    pub fn logged_in(&self) -> bool {
        self.account.is_some()
    }

    pub fn new() -> Self {
        Cloud {
            email: std::fs::read_to_string(email_file()).unwrap_or_default().trim().to_string(),
            password: String::new(),
            account: None,
            busy: None,
            loading: None,
            data: Data::default(),
            msg: None,
            mac: String::new(),
            mac_task: None,
            by_mac: Vec::new(),
            log: Vec::new(),
        }
    }

    fn load(&mut self, ctx: &egui::Context) {
        let Some(a) = self.account.clone() else { return };
        self.loading = Some(Task::spawn(ctx, move || {
            let list = |v: Value| v.as_array().cloned().unwrap_or_default();
            Ok(Data {
                projects: list(get("/api/Project/GetAll?uploadedAfter=0&includeSettings=False&includeDeleted=False", Some(&a))?),
                settings: list(get("/api/SensorSetting?updatedAfter=0&includeDeleted=False", Some(&a))?),
                templates: list(get("/api/Template?uploadedAfter=0&includeDeleted=False", Some(&a))?),
                received: list(get("/api/Template/Received?uploadedAfter=0&includeDeleted=False", Some(&a))?),
            })
        }));
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if let Some(r) = self.busy.as_ref().and_then(|t| t.poll()) {
            self.busy = None;
            match r {
                Ok(a) => {
                    let _ = std::fs::create_dir_all(crate::fwupdate::data_dir());
                    let _ = std::fs::write(email_file(), &a.email);
                    self.msg = None;
                    self.account = Some(a);
                    self.load(&ctx);
                }
                Err(e) => self.msg = Some((e, false)),
            }
        }
        if let Some(r) = self.loading.as_ref().and_then(|t| t.poll()) {
            self.loading = None;
            match r {
                Ok(d) => self.data = d,
                Err(e) => self.msg = Some((e, false)),
            }
        }
        if let Some((a, b)) = self.mac_task.as_ref().and_then(|t| t.poll()) {
            self.mac_task = None;
            let mut by: Vec<Value> = a.ok().and_then(|v| v.as_array().cloned()).unwrap_or_default();
            by.sort_by_key(|v| -field(v, "UpdatedAt").and_then(|x| x.as_i64()).unwrap_or(0));
            self.by_mac = by;
            self.log = b.ok().and_then(|v| v.as_array().cloned()).unwrap_or_default();
        }
        let phone = compact(ui);
        ui.label(title("Cloud", title_size(ui, 30.0)));
        ui.add_space(4.0);
        ui.label(RichText::new(tr("Projekte, gespeicherte Melder-Einstellungen und Vorlagen aus deinem Niko-Konto ansehen.", "View projects, saved detector settings and templates from your Niko account.")).size(if phone { 15.5 } else { 18.0 }));
        ui.add_space(if phone { 8.0 } else { 12.0 });
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            if self.account.is_none() {
                self.login_card(ui, &ctx);
            } else {
                self.account_ui(ui, &ctx);
            }
        });
    }

    fn login_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(tr("Anmelden", "Log in")).size(18.0).strong());
            ui.add_space(4.0);
            if compact(ui) {
                // smartphone: labels above full-width fields
                let w = ui.available_width();
                ui.label(tr("E-Mail", "E-mail"));
                ui.add(egui::TextEdit::singleline(&mut self.email).hint_text(tr("name@beispiel.de", "name@example.com")).background_color(CARD_HI()).margin(egui::vec2(10.0, 8.0)).desired_width(w));
                ui.label(tr("Passwort", "Password"));
                let r = ui.add(egui::TextEdit::singleline(&mut self.password).password(true).hint_text(tr("Passwort", "Password")).background_color(CARD_HI()).margin(egui::vec2(10.0, 8.0)).desired_width(w));
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    self.start_login(ctx);
                }
            } else {
                egui::Grid::new("login").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
                    ui.label(tr("E-Mail", "E-mail"));
                    ui.add(egui::TextEdit::singleline(&mut self.email).hint_text(tr("name@beispiel.de", "name@example.com")).background_color(CARD_HI()).margin(egui::vec2(10.0, 8.0)).desired_width(320.0));
                    ui.end_row();
                    ui.label(tr("Passwort", "Password"));
                    let r = ui.add(egui::TextEdit::singleline(&mut self.password).password(true).hint_text(tr("Passwort", "Password")).background_color(CARD_HI()).margin(egui::vec2(10.0, 8.0)).desired_width(320.0));
                    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        self.start_login(ctx);
                    }
                    ui.end_row();
                });
            }
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                let busy = self.busy.is_some();
                if ui.add_enabled(!busy && !self.email.is_empty() && !self.password.is_empty(), pill(if busy { tr("Anmelden…", "Logging in…") } else { tr("Anmelden", "Log in") })).clicked() {
                    self.start_login(ctx);
                }
                if busy {
                    ui.spinner();
                }
                if ui.link(tr("Konto anlegen", "Create account")).clicked() {
                    open_url(&format!("{PORTAL}/de/register"));
                }
                if ui.link(tr("Passwort vergessen", "Forgot password")).clicked() {
                    open_url(&format!("{PORTAL}/de/login/forgotPassword"));
                }
            });
            if let Some((m, ok)) = &self.msg {
                ui.label(RichText::new(m).color(if *ok { GREEN } else { CORAL }));
            }
            ui.label(RichText::new(tr("Das Passwort wird nicht gespeichert. Die Daten werden nur gelesen, nichts im Konto wird verändert.", "The password is not saved. Data is only read; nothing in the account is changed.")).color(MUTED()));
        });
    }

    fn start_login(&mut self, ctx: &egui::Context) {
        let (e, p) = (self.email.trim().to_string(), self.password.clone());
        self.busy = Some(Task::spawn(ctx, move || login(&e, &p)));
    }

    fn account_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let a = self.account.clone().unwrap();
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            let phone = compact(ui);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(trf!("Angemeldet als {}", "Logged in as {}", if a.name.is_empty() { &a.email } else { &a.name })).size(18.0).strong());
                ui.label(RichText::new(&a.email).color(MUTED()));
                let layout = if phone { egui::Layout::left_to_right(egui::Align::Center) } else { egui::Layout::right_to_left(egui::Align::Center) };
                ui.with_layout(layout, |ui| {
                    if ui.button(tr("Abmelden", "Log out")).clicked() {
                        self.account = None;
                        self.password.clear();
                        self.data = Data::default();
                    }
                    if ui.add_enabled(self.loading.is_none(), egui::Button::new(tr("Aktualisieren", "Refresh"))).clicked() {
                        self.load(ctx);
                    }
                    if self.loading.is_some() {
                        ui.spinner();
                    }
                });
            });
            if let Some((m, ok)) = &self.msg {
                ui.label(RichText::new(m).color(if *ok { GREEN } else { CORAL }));
            }
        });
        ui.add_space(10.0);
        list_card(ui, tr("Projekte", "Projects"), &self.data.projects, |v| (text(v, "Name"), date(field(v, "UpdatedAt").unwrap_or(&Value::Null))));
        ui.add_space(10.0);
        list_card(ui, tr("Gespeicherte Melder-Einstellungen", "Saved detector settings"), &self.data.settings, setting_line);
        ui.add_space(10.0);
        list_card(ui, tr("Meine Vorlagen", "My templates"), &self.data.templates, setting_line);
        ui.add_space(10.0);
        list_card(ui, tr("Erhaltene Vorlagen", "Received templates"), &self.data.received, |v| {
            let info = field(v, "SensorInformation").cloned().unwrap_or(Value::Null);
            (text(v, "Name"), trf!("{} · von {} · {}", "{} · from {} · {}", text(&info, "Name"), text(v, "ReceivedFrom"), date(field(v, "ReceivedOn").unwrap_or(&Value::Null))))
        });
        ui.add_space(10.0);
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(tr("Melder nach MAC-Adresse suchen", "Search detector by MAC address")).size(18.0).strong());
            ui.label(RichText::new(tr("Zeigt die in der Cloud gespeicherten Einstellungen und das Wartungsprotokoll eines Melders.", "Shows the settings stored in the cloud and the maintenance log of a detector.")).color(MUTED()));
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 110.0).clamp(120.0, 240.0);
                ui.add(egui::TextEdit::singleline(&mut self.mac).hint_text(tr("z. B. 10:B9:F7:33:6F:22", "e.g. 10:B9:F7:33:6F:22")).background_color(CARD_HI()).margin(egui::vec2(10.0, 8.0)).desired_width(w));
                if ui.add_enabled(self.mac_task.is_none() && !self.mac.trim().is_empty(), egui::Button::new(tr("Suchen", "Search"))).clicked() {
                    let mac = self.mac.trim().to_uppercase();
                    let acc = a.clone();
                    self.mac_task = Some(Task::spawn(ctx, move || (get(&format!("/api/Detector/GetByMacAddress/{mac}"), Some(&acc)), get(&format!("/api/EventLog/{mac}"), None))));
                }
                if self.mac_task.is_some() {
                    ui.spinner();
                }
            });
            if !self.by_mac.is_empty() {
                ui.label(RichText::new(tr("Gespeicherte Einstellungen (neueste zuerst)", "Saved settings (newest first)")).strong());
                for v in &self.by_mac {
                    let (t, s) = setting_line(v);
                    ui.label(format!("{t} – {s}"));
                }
            }
            if !self.log.is_empty() {
                ui.label(RichText::new(tr("Wartungsprotokoll", "Maintenance log")).strong());
                for v in &self.log {
                    ui.label(format!("{}  {}", date(field(v, "CreatedAt").unwrap_or(&Value::Null)), text(v, "Description")));
                }
            }
        });
        ui.add_space(10.0);
    }
}

fn setting_line(v: &Value) -> (String, String) {
    let info = field(v, "SensorInformation").cloned().unwrap_or(Value::Null);
    let name = [text(v, "FavoriteName"), text(&info, "Name")].into_iter().find(|s| !s.is_empty()).unwrap_or_else(|| tr("Einstellung", "Setting").into());
    let parts: Vec<String> = [text(&info, "DetectorShortDescription"), text(v, "ProjectName"), text(v, "MacAddress"), date(field(v, "UpdatedAt").unwrap_or(&Value::Null))].into_iter().filter(|s| !s.is_empty()).collect();
    (name, parts.join(" · "))
}

fn list_card(ui: &mut egui::Ui, heading: &str, items: &[Value], line: impl Fn(&Value) -> (String, String)) {
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(RichText::new(heading).size(18.0).strong());
            ui.label(RichText::new(items.len().to_string()).color(MUTED()));
        });
        if items.is_empty() {
            ui.label(RichText::new(tr("Keine Einträge.", "No entries.")).color(MUTED()));
        }
        for v in items.iter().filter(|v| field(v, "Deleted").and_then(|d| d.as_bool()) != Some(true)) {
            let (t, s) = line(v);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(t).strong());
                ui.label(RichText::new(s).color(MUTED()));
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b64() {
        assert_eq!(base64(b"a@b.c:pw"), "YUBiLmM6cHc=");
        assert_eq!(base64(b"ab"), "YWI=");
    }

    #[test]
    fn fields_ignore_case() {
        let v = serde_json::json!({"fileName": "x", "URL": "u"});
        assert_eq!(text(&v, "FileName"), "x");
        assert_eq!(text(&v, "url"), "u");
    }
}
