// Updating Detector+ itself: asks the project's GitHub releases for a newer
// version, downloads the file for this system and puts it in place, so the
// app does not have to be installed again by hand.
//
// - Windows / Linux (.tar.gz): the program file is swapped (the running one
//   is renamed first, which both systems allow) and the new one started.
// - macOS: the Detector+.app bundle is swapped and opened again.
// - Linux .deb: `pkexec dpkg -i` (asks for the password), otherwise the
//   system's software installer opens the file.
// - Flatpak: `flatpak install --reinstall` on the host (needs the
//   org.freedesktop.Flatpak permission from 1.1.3 on).
// - Android: the APK is handed to the system installer (Java shell, see
//   MainActivity.installApk); the person confirms there.

use crate::cloud::Task;
use crate::i18n::tr;
use crate::theme::*;
use eframe::egui::{self, RichText, vec2};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// Releases of the app (public GitHub repository).
pub const REPO: &str = "IngoPodolak/DetectorPlus";
pub const RELEASES_PAGE: &str = "https://github.com/IngoPodolak/DetectorPlus/releases/latest";
/// Same name for every user, nothing personal in the request.
const AGENT: &str = "DetectorPlus-Updater";

/// Android: hands a downloaded APK to the system installer. Ok(true) = the
/// installer opened, Ok(false) = the person must first allow installing
/// from this app (the settings page was opened).
pub static APK_INSTALLER: std::sync::OnceLock<fn(&str) -> Result<bool, String>> = std::sync::OnceLock::new();

#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    pub notes: String,
    /// download file for this system (name, address)
    pub asset: Option<(String, String)>,
    pub demo: bool,
}

/// What happens after a successful download.
pub enum Next {
    /// start the new version and close this one
    Restart(std::process::Command),
    /// nothing to restart (Android installer, software centre …)
    Message(String),
}

pub struct AppUpdate {
    persist: bool,
    /// look for a new version at every start
    pub auto: bool,
    check: Option<Task<Result<Release, String>>>,
    install: Option<Task<Result<Next, String>>>,
    /// download progress in 1/1000
    progress: Arc<AtomicU32>,
    pub latest: Option<Release>,
    pub msg: Option<(String, bool)>,
    /// the start page banner was closed
    pub hidden: bool,
    /// Ok after a check: no newer version
    checked: bool,
}

fn settings_file() -> PathBuf {
    crate::fwupdate::data_dir().join("app_update.txt")
}

pub fn current() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// "v1.2.10" -> [1, 2, 10]
pub fn parse_version(s: &str) -> Vec<u32> {
    s.trim().trim_start_matches(['v', 'V']).split(['.', '-', '+']).map_while(|p| p.parse::<u32>().ok()).collect()
}

pub fn is_newer(candidate: &str, installed: &str) -> bool {
    let (mut a, mut b) = (parse_version(candidate), parse_version(installed));
    let n = a.len().max(b.len());
    a.resize(n, 0);
    b.resize(n, 0);
    !a.is_empty() && a > b
}

/// How this copy was installed (decides how it is updated).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Install {
    Windows,
    MacApp,
    LinuxDeb,
    Flatpak,
    LinuxPlain,
    Android,
}

pub fn install_kind() -> Install {
    if cfg!(target_os = "android") {
        Install::Android
    } else if cfg!(windows) {
        Install::Windows
    } else if cfg!(target_os = "macos") {
        Install::MacApp
    } else if std::env::var_os("FLATPAK_ID").is_some() || Path::new("/.flatpak-info").exists() {
        Install::Flatpak
    } else if std::env::current_exe().map(|p| p.starts_with("/usr")).unwrap_or(false) {
        Install::LinuxDeb
    } else {
        Install::LinuxPlain
    }
}

/// Name of the release file for this system.
pub fn asset_name(kind: Install) -> &'static str {
    match kind {
        Install::Windows => "DetectorPlus-windows-x64.zip",
        Install::MacApp if cfg!(target_arch = "aarch64") => "DetectorPlus-macos-apple-silicon.zip",
        Install::MacApp => "DetectorPlus-macos-intel.zip",
        Install::LinuxDeb => "DetectorPlus-linux-x64.deb",
        Install::Flatpak => "DetectorPlus-linux-x64.flatpak",
        Install::LinuxPlain => "DetectorPlus-linux-x64.tar.gz",
        Install::Android => "DetectorPlus-android.apk",
    }
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(20))
        .timeout_read(std::time::Duration::from_secs(60))
        .user_agent(AGENT)
        .build()
}

fn net_err(e: ureq::Error) -> String {
    match e {
        ureq::Error::Status(404, _) => tr("Noch keine Version veröffentlicht.", "No version published yet.").into(),
        ureq::Error::Status(403, _) | ureq::Error::Status(429, _) => tr("GitHub lässt gerade keine Abfrage zu – bitte später erneut versuchen.", "GitHub does not allow a request right now – please try again later.").into(),
        ureq::Error::Status(c, _) => trf!("Server antwortet mit Fehler {c}.", "The server responded with error {c}."),
        ureq::Error::Transport(t) => trf!("Keine Verbindung: {t}", "No connection: {t}"),
    }
}

/// Newest published version (GitHub "latest release").
pub fn fetch_latest() -> Result<Release, String> {
    let v: serde_json::Value = agent()
        .get(&format!("https://api.github.com/repos/{REPO}/releases/latest"))
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(net_err)?
        .into_json()
        .map_err(|e| e.to_string())?;
    let version = v["tag_name"].as_str().unwrap_or_default().trim_start_matches(['v', 'V']).to_string();
    if version.is_empty() {
        return Err(tr("Antwort ohne Versionsnummer.", "Response without a version number.").into());
    }
    let want = asset_name(install_kind());
    let asset = v["assets"].as_array().and_then(|a| {
        a.iter().find(|x| x["name"].as_str() == Some(want)).map(|x| (want.to_string(), x["browser_download_url"].as_str().unwrap_or_default().to_string()))
    });
    let notes = v["body"].as_str().unwrap_or_default().to_string();
    Ok(Release { version, notes, asset, demo: false })
}

/// Download `url` to `to`, reporting progress in 1/1000.
fn download(url: &str, to: &Path, progress: &AtomicU32) -> Result<(), String> {
    use std::io::{Read, Write};
    let r = agent().get(url).call().map_err(net_err)?;
    let total: u64 = r.header("Content-Length").and_then(|s| s.parse().ok()).unwrap_or(0);
    if let Some(d) = to.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let part = to.with_extension("teil");
    let mut f = std::fs::File::create(&part).map_err(|e| trf!("Datei kann nicht angelegt werden: {e}", "Cannot create file: {e}"))?;
    let mut rd = r.into_reader();
    let mut buf = vec![0u8; 64 * 1024];
    let mut got: u64 = 0;
    loop {
        let n = rd.read(&mut buf).map_err(|e| trf!("Download abgebrochen: {e}", "Download aborted: {e}"))?;
        if n == 0 {
            break;
        }
        f.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        got += n as u64;
        if total > 0 {
            progress.store((got * 1000 / total).min(1000) as u32, Relaxed);
        }
    }
    drop(f);
    if total > 0 && got < total {
        let _ = std::fs::remove_file(&part);
        return Err(tr("Download unvollständig.", "Download incomplete.").into());
    }
    let _ = std::fs::remove_file(to);
    std::fs::rename(&part, to).map_err(|e| e.to_string())
}

/// Leftovers of the last update (the old program file) are removed at start.
pub fn cleanup() {
    #[cfg(not(target_os = "android"))]
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(old_path(&exe));
        if let Some(app) = mac_bundle(&exe) {
            let _ = std::fs::remove_dir_all(app.with_file_name(".Detector+.app.alt"));
            let _ = std::fs::remove_dir_all(app.with_file_name(".Detector+.update"));
        }
    }
    let _ = std::fs::remove_dir_all(crate::fwupdate::data_dir().join("update"));
}

fn old_path(exe: &Path) -> PathBuf {
    let mut s = exe.as_os_str().to_owned();
    s.push(".alt");
    PathBuf::from(s)
}

/// …/Detector+.app when running from a macOS app bundle.
fn mac_bundle(exe: &Path) -> Option<PathBuf> {
    let app = exe.parent()?.parent()?.parent()?;
    (app.extension()? == "app").then(|| app.to_path_buf())
}

/// Swap the running program file for `new_file` (Windows, Linux).
fn swap_exe(new_file: &Path) -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let old = old_path(&exe);
    let _ = std::fs::remove_file(&old);
    let staged = exe.with_extension("neu");
    std::fs::copy(new_file, &staged).map_err(|e| trf!("Programmordner ist schreibgeschützt ({e}). Bitte die neue Version von der Download-Seite installieren.", "The program folder is read-only ({e}). Please install the new version from the download page."))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755));
    }
    std::fs::rename(&exe, &old).map_err(|e| trf!("Programm kann nicht ersetzt werden: {e}", "Cannot replace the program: {e}"))?;
    if let Err(e) = std::fs::rename(&staged, &exe) {
        // put the old one back
        let _ = std::fs::rename(&old, &exe);
        return Err(trf!("Programm kann nicht ersetzt werden: {e}", "Cannot replace the program: {e}"));
    }
    Ok(exe)
}

/// Unpack one file from a zip archive (the entry whose name ends with `suffix`).
fn unzip_one(zip_path: &Path, suffix: &str, to: &Path) -> Result<(), String> {
    let f = std::fs::File::open(zip_path).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| trf!("Download beschädigt: {e}", "Download is damaged: {e}"))?;
    for i in 0..z.len() {
        let mut e = z.by_index(i).map_err(|e| e.to_string())?;
        if !e.is_dir() && e.name().ends_with(suffix) {
            let mut out = std::fs::File::create(to).map_err(|e| e.to_string())?;
            std::io::copy(&mut e, &mut out).map_err(|e| e.to_string())?;
            return Ok(());
        }
    }
    Err(trf!("{suffix} fehlt im Download.", "{suffix} is missing from the download."))
}

/// Unpack a whole zip archive (keeps the program's execute permission).
#[allow(dead_code)]
fn unzip_all(zip_path: &Path, to: &Path) -> Result<(), String> {
    let f = std::fs::File::open(zip_path).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| trf!("Download beschädigt: {e}", "Download is damaged: {e}"))?;
    for i in 0..z.len() {
        let mut e = z.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = e.enclosed_name() else { continue };
        let target = to.join(rel);
        if e.is_dir() {
            std::fs::create_dir_all(&target).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(d) = target.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        let mut out = std::fs::File::create(&target).map_err(|e| e.to_string())?;
        std::io::copy(&mut e, &mut out).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        if let Some(mode) = e.unix_mode() {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&target, std::fs::Permissions::from_mode(mode | if mode & 0o100 != 0 { 0o755 } else { 0 }));
        }
    }
    Ok(())
}

/// Download and put the new version in place (worker thread).
pub fn install(release: &Release, progress: &AtomicU32) -> Result<Next, String> {
    let (name, url) = release.asset.clone().ok_or(tr("Für dieses System gibt es in dieser Version keine Datei.", "This version has no file for this system."))?;
    let dir = crate::fwupdate::data_dir().join("update");
    let file = dir.join(&name);
    download(&url, &file, progress)?;
    match install_kind() {
        Install::Android => {
            let f = APK_INSTALLER.get().ok_or(tr("Installation wird auf diesem Gerät nicht unterstützt.", "Installation is not supported on this device."))?;
            if f(&file.to_string_lossy())? {
                Ok(Next::Message(tr("Bitte im Android-Fenster „Installieren“ bzw. „Aktualisieren“ tippen. Danach Detector+ neu öffnen.", "In the Android window, tap \"Install\" or \"Update\". Then reopen Detector+.").into()))
            } else {
                Ok(Next::Message(tr("Bitte in den Einstellungen „Apps aus dieser Quelle zulassen“ einschalten, zurückkehren und erneut „Jetzt aktualisieren“ tippen.", "In the settings, turn on \"Allow apps from this source\", go back and tap \"Update now\" again.").into()))
            }
        }
        Install::Windows => {
            let exe = dir.join("Detector+.exe");
            unzip_one(&file, ".exe", &exe)?;
            let path = swap_exe(&exe)?;
            Ok(Next::Restart(std::process::Command::new(path)))
        }
        Install::LinuxPlain => {
            let bin = dir.join("detector-plus");
            // .tar.gz: unpacked with the system's tar
            let ok = std::process::Command::new("tar").arg("-xzf").arg(&file).arg("-C").arg(&dir).arg("./detector-plus").status().map(|s| s.success()).unwrap_or(false)
                || std::process::Command::new("tar").arg("-xzf").arg(&file).arg("-C").arg(&dir).arg("detector-plus").status().map(|s| s.success()).unwrap_or(false);
            if !ok || !bin.exists() {
                return Err(tr("Download konnte nicht entpackt werden.", "The download could not be unpacked.").into());
            }
            let path = swap_exe(&bin)?;
            Ok(Next::Restart(std::process::Command::new(path)))
        }
        Install::LinuxDeb => {
            let ok = std::process::Command::new("pkexec").arg("dpkg").arg("-i").arg(&file).status().map(|s| s.success()).unwrap_or(false);
            if ok {
                Ok(Next::Restart(std::process::Command::new("/usr/bin/detector-plus")))
            } else {
                // no password dialog: let the software installer do it
                crate::cloud::open_url(&file.to_string_lossy());
                Ok(Next::Message(tr("Das Installationsprogramm des Systems wurde mit der neuen Version geöffnet – dort „Installieren“ wählen und Detector+ neu starten.", "The system installer was opened with the new version – choose \"Install\" there and restart Detector+.").into()))
            }
        }
        Install::Flatpak => {
            // the file must be reachable from outside the sandbox: home folder
            let home = std::env::var_os("HOME").map(PathBuf::from).ok_or(tr("Kein Benutzerordner gefunden.", "No user folder found."))?;
            let host_file = home.join("Downloads").join(&name);
            let _ = std::fs::create_dir_all(host_file.parent().unwrap_or(&home));
            std::fs::copy(&file, &host_file).map_err(|e| e.to_string())?;
            let ok = std::process::Command::new("flatpak-spawn")
                .args(["--host", "flatpak", "install", "--user", "-y", "--reinstall"])
                .arg(&host_file)
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if ok {
                let mut c = std::process::Command::new("flatpak-spawn");
                c.args(["--host", "flatpak", "run", "io.github.ingopodolak.DetectorPlus"]);
                Ok(Next::Restart(c))
            } else {
                Ok(Next::Message(trf!("Die neue Version liegt in {}. Einmal im Terminal installieren: flatpak install --user --reinstall {}", "The new version is in {}. Install it once in a terminal: flatpak install --user --reinstall {}", host_file.display(), host_file.display())))
            }
        }
        Install::MacApp => {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let app = mac_bundle(&exe).ok_or(tr("Detector+ läuft nicht aus einer .app – bitte von der Download-Seite installieren.", "Detector+ is not running from an .app – please install it from the download page."))?;
            let unpack = app.with_file_name(".Detector+.update");
            let _ = std::fs::remove_dir_all(&unpack);
            unzip_all(&file, &unpack).map_err(|e| trf!("{e} (Programmordner schreibgeschützt?)", "{e} (program folder read-only?)"))?;
            let new_app = unpack.join("Detector+.app");
            if !new_app.exists() {
                return Err(tr("Detector+.app fehlt im Download.", "Detector+.app is missing from the download.").into());
            }
            let old = app.with_file_name(".Detector+.app.alt");
            let _ = std::fs::remove_dir_all(&old);
            std::fs::rename(&app, &old).map_err(|e| trf!("Programm kann nicht ersetzt werden: {e}", "Cannot replace the program: {e}"))?;
            if let Err(e) = std::fs::rename(&new_app, &app) {
                let _ = std::fs::rename(&old, &app);
                return Err(trf!("Programm kann nicht ersetzt werden: {e}", "Cannot replace the program: {e}"));
            }
            let _ = std::fs::remove_dir_all(&unpack);
            let mut c = std::process::Command::new("open");
            c.arg("-n").arg(&app);
            Ok(Next::Restart(c))
        }
    }
}

impl AppUpdate {
    pub fn new(persist: bool) -> Self {
        let auto = !persist || std::fs::read_to_string(settings_file()).map(|s| !s.contains("auto=0")).unwrap_or(true);
        AppUpdate { persist, auto, check: None, install: None, progress: Arc::new(AtomicU32::new(0)), latest: None, msg: None, hidden: false, checked: false }
    }

    /// Shown in the screenshot check: as if a newer version were published.
    pub fn demo_available(&mut self) {
        self.latest = Some(Release {
            version: "1.2.0".into(),
            notes: tr("**Neu in 1.2.0**\n- Beispiel: Verbesserungen und Fehlerbehebungen", "**New in 1.2.0**\n- Example: improvements and bug fixes").into(),
            asset: Some((asset_name(install_kind()).into(), String::new())),
            demo: true,
        });
    }

    pub fn start_check(&mut self, ctx: &egui::Context) {
        if self.check.is_none() {
            self.msg = None;
            self.checked = false;
            self.check = Some(Task::spawn(ctx, fetch_latest));
        }
    }

    /// The check at start (when wanted).
    pub fn check_at_start(&mut self, ctx: &egui::Context) {
        if self.persist && self.auto {
            self.start_check(ctx);
        }
    }

    pub fn available(&self) -> Option<&Release> {
        self.latest.as_ref().filter(|r| is_newer(&r.version, current()))
    }

    pub fn busy(&self) -> bool {
        self.install.is_some()
    }

    fn start_install(&mut self, ctx: &egui::Context) {
        let Some(r) = self.available().cloned() else { return };
        if r.demo {
            self.msg = Some((tr("Demo: hier würde jetzt die neue Version geladen.", "Demo: the new version would be downloaded here.").into(), true));
            return;
        }
        if r.asset.is_none() {
            crate::cloud::open_url(RELEASES_PAGE);
            return;
        }
        self.progress.store(0, Relaxed);
        self.msg = None;
        let p = self.progress.clone();
        self.install = Some(Task::spawn(ctx, move || install(&r, &p)));
    }

    /// Results of the worker threads (every frame).
    pub fn poll(&mut self, ctx: &egui::Context) {
        if let Some(r) = self.check.as_ref().and_then(|t| t.poll()) {
            self.check = None;
            match r {
                Ok(rel) => {
                    self.checked = true;
                    self.latest = Some(rel);
                }
                Err(e) => self.msg = Some((e, false)),
            }
        }
        if self.check.is_some() || self.install.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        if let Some(r) = self.install.as_ref().and_then(|t| t.poll()) {
            self.install = None;
            match r {
                Ok(Next::Restart(mut c)) => match c.spawn() {
                    Ok(_) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                    Err(e) => self.msg = Some((trf!("Neue Version installiert – bitte Detector+ neu starten ({e}).", "New version installed – please restart Detector+ ({e})."), true)),
                },
                Ok(Next::Message(m)) => self.msg = Some((m, true)),
                Err(e) => self.msg = Some((e, false)),
            }
        }
    }

    fn set_auto(&mut self, on: bool) {
        self.auto = on;
        if self.persist {
            let _ = std::fs::create_dir_all(crate::fwupdate::data_dir());
            let _ = std::fs::write(settings_file(), if on { "auto=1" } else { "auto=0" });
        }
    }

    fn progress_bar(&self, ui: &mut egui::Ui) {
        let p = self.progress.load(Relaxed) as f32 / 1000.0;
        let w = ui.available_width().min(360.0);
        ui.add(egui::ProgressBar::new(p).desired_width(w).text(trf!("Lade neue Version … {:.0} %", "Downloading new version … {:.0}%", p * 100.0)).fill(AMBER_BAR()));
    }

    /// Small card on the start page when a newer version is out.
    pub fn banner(&mut self, ui: &mut egui::Ui) {
        if self.hidden && !self.busy() {
            return;
        }
        let Some(r) = self.available().cloned() else { return };
        let ctx = ui.ctx().clone();
        egui::Frame::new().fill(AMBER.gamma_multiply(0.22)).stroke(egui::Stroke::new(1.0_f32, AMBER)).corner_radius(16.0).inner_margin(egui::Margin::same(14)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(trf!("Neue Version {} verfügbar", "New version {} available", r.version)).size(17.0).family(bold()));
            ui.label(RichText::new(trf!("Installiert ist {}. Das Update ersetzt die App – Einstellungen und Listen bleiben erhalten.", "Installed: {}. The update replaces the app – settings and lists are kept.", current())).color(MUTED()));
            ui.add_space(6.0);
            if self.busy() {
                self.progress_bar(ui);
            } else {
                ui.horizontal_wrapped(|ui| {
                    if ui.add(pill(tr("Jetzt aktualisieren", "Update now")).min_size(vec2(190.0, 38.0))).clicked() {
                        self.start_install(&ctx);
                    }
                    if ui.button(tr("Später", "Later")).clicked() {
                        self.hidden = true;
                    }
                });
            }
            if let Some((m, ok)) = &self.msg {
                ui.label(RichText::new(m).color(if *ok { GREEN } else { CORAL }));
            }
        });
        ui.add_space(12.0);
    }

    /// "App-Update" card on the info page.
    pub fn card(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(trf!("Installiert: Version {}", "Installed: version {}", current())).size(16.0).family(bold()));
            match self.available().cloned() {
                Some(r) => {
                    ui.label(RichText::new(trf!("Neue Version {} verfügbar.", "New version {} available.", r.version)).color(AMBER_TEXT()).strong());
                    if !r.notes.trim().is_empty() {
                        egui::CollapsingHeader::new(tr("Was ist neu?", "What's new?")).id_salt("update_notes").show(ui, |ui| {
                            // only the part about the new version, without the download table
                            for l in r.notes.lines().take_while(|l| !l.starts_with('|')).filter(|l| !l.trim().is_empty()).take(14) {
                                ui.label(RichText::new(l.replace("**", "")).color(MUTED()));
                            }
                        });
                    }
                    ui.add_space(4.0);
                    if self.busy() {
                        self.progress_bar(ui);
                    } else if ui.add(pill(tr("Jetzt aktualisieren", "Update now")).min_size(vec2(ui.available_width().min(300.0), 42.0))).clicked() {
                        self.start_install(&ctx);
                    }
                }
                None if self.check.is_some() => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(tr("Suche nach neuer Version …", "Looking for a new version …"));
                    });
                }
                None if self.checked => {
                    ui.label(RichText::new(tr("Detector+ ist auf dem neuesten Stand.", "Detector+ is up to date.")).color(GREEN));
                }
                None => {}
            }
            if let Some((m, ok)) = &self.msg {
                ui.label(RichText::new(m).color(if *ok { GREEN } else { CORAL }));
            }
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(self.check.is_none() && !self.busy(), egui::Button::new(tr("Nach Updates suchen", "Check for updates"))).clicked() {
                    self.start_check(&ctx);
                }
                if ui.button(tr("Download-Seite", "Download page")).clicked() {
                    crate::cloud::open_url(RELEASES_PAGE);
                }
            });
            let mut auto = self.auto;
            if ui.checkbox(&mut auto, tr("Beim Start automatisch nach Updates suchen", "Check for updates automatically at start")).changed() {
                self.set_auto(auto);
            }
            let how = match install_kind() {
                Install::Android => tr("Android fragt beim ersten Update, ob Detector+ Apps installieren darf.", "At the first update, Android asks whether Detector+ may install apps."),
                Install::LinuxDeb => tr("Das Update fragt nach dem Passwort (Installation als .deb).", "The update asks for the password (installed as .deb)."),
                Install::Flatpak => tr("Das Update wird über Flatpak installiert.", "The update is installed via Flatpak."),
                _ => tr("Die App ersetzt sich selbst und startet neu.", "The app replaces itself and restarts."),
            };
            ui.label(RichText::new(how).small().color(MUTED()));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert_eq!(parse_version("v1.1.2"), vec![1, 1, 2]);
        assert!(is_newer("v1.1.3", "1.1.2"));
        assert!(is_newer("1.2", "1.1.9"));
        assert!(is_newer("1.10.0", "1.9.0"));
        assert!(!is_newer("1.1.2", "1.1.2"));
        assert!(!is_newer("1.1", "1.1.0"));
        assert!(!is_newer("", "1.0.0"));
    }

    /// Asks GitHub for real (network): `cargo test live_release -- --ignored`
    #[test]
    #[ignore]
    fn live_release() {
        let r = fetch_latest().unwrap();
        println!("{} {:?}", r.version, r.asset);
        assert!(r.asset.is_some());
        let p = AtomicU32::new(0);
        let f = std::env::temp_dir().join("detectorplus-update-test.zip");
        download(&r.asset.unwrap().1, &f, &p).unwrap();
        assert_eq!(p.load(Relaxed), 1000);
        let exe = std::env::temp_dir().join("detectorplus-update-test.bin");
        unzip_one(&f, if cfg!(windows) { ".exe" } else { "README.md" }, &exe).unwrap();
        assert!(std::fs::metadata(&exe).unwrap().len() > 1000);
    }

    #[test]
    fn asset_for_this_system() {
        let n = asset_name(install_kind());
        assert!(n.starts_with("DetectorPlus-"));
    }
}
