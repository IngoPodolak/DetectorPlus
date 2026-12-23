// Talking to real Niko Bluetooth detectors (runs on the Bluetooth thread):
// connect, log in, PIN, read versions/profile/settings, write settings, rename,
// LED, factory reset, and the firmware update with its phases (bootloader,
// application, actor) as the original runs them. Rules: MECHANICS.md.

use crate::bootloader::{self, Link};
use crate::detector::Kind;
use crate::i18n::tr;
use crate::fwupdate::FwImages;
use crate::niko::*;
use btleplug::api::{Central, CharPropFlags, Characteristic, Peripheral as _, ValueNotification, WriteType};
use btleplug::platform::{Adapter, Peripheral, PeripheralId};
use futures::StreamExt;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;
use uuid::Uuid;

/// Cypress bootloader service of a detector in boot mode (NikoBleDevice).
pub const BOOT_SERVICE: Uuid = Uuid::from_u128(0x00060000_f8ce_11e4_abf4_0002a5d5c51b);

type Notes = Pin<Box<dyn futures::Stream<Item = ValueNotification> + Send>>;

pub struct Session {
    pub p: Peripheral,
    w: Characteristic,
    notes: Notes,
    pub boot: bool,
    /// Unsolicited telegrams that arrived while waiting for something else.
    pending: Vec<(u16, Vec<u8>)>,
}

/// SetResult byte of a reply (0 = ACK).
pub fn check_set(r: &[u8]) -> Result<(), String> {
    match r.first() {
        Some(0) => Ok(()),
        Some(1) => Err(tr("Der Melder lehnt einen Wert ab (NACK_RANGE_CHECK).", "The detector rejects a value (NACK_RANGE_CHECK).").into()),
        Some(2) => Err(tr("Speicherfehler im Melder (NACK_NVM).", "Memory error in the detector (NACK_NVM).").into()),
        Some(3) => Err(tr("Falsche Telegrammlänge (NACK_FRAME_SIZE_ERROR).", "Wrong telegram length (NACK_FRAME_SIZE_ERROR).").into()),
        Some(4) => Err(tr("Nur in der Einschaltphase erlaubt (NACK_OPENPERIOD).", "Only allowed during the power-on phase (NACK_OPENPERIOD).").into()),
        _ => Err(tr("Unbekannte Antwort des Melders.", "Unknown reply from the detector.").into()),
    }
}

impl crate::flows::Port for Session {
    async fn request(&mut self, ty: u16, payload: &[u8], reply: Option<u16>, ms: u64, tries: u32) -> Result<Vec<u8>, String> {
        self.request_t(ty, payload, reply, ms, tries).await
    }
    async fn note(&mut self, types: &[u16], ms: u64) -> Option<(u16, Vec<u8>)> {
        if let Some(k) = self.pending.iter().position(|(t, _)| types.contains(t)) {
            return Some(self.pending.remove(k));
        }
        let types = types.to_vec();
        self.wait(ms, move |d| parse_any(d).filter(|(t, _)| types.contains(t))).await
    }
}

#[derive(Debug, Clone)]
pub struct DetInfo {
    pub sw_text: String,
    pub app: String,
    pub boot: String,
    pub actor: String,
    pub config: Vec<u8>,
}

#[derive(Debug, Clone)]
pub enum DetEvent {
    Status(String),
    Ready(DetInfo),
    /// `data`: the settings read back after writing or resetting.
    Result { op: String, ok: bool, msg: String, data: Vec<u8> },
    Closed,
    /// Progress / result of a job (flows.rs).
    Flow(crate::flows::FlowMsg),
}

#[derive(Debug, Clone)]
pub enum FwEvent {
    Versions { mac: String, app: String },
    Progress { mac: String, step: String, frac: f32 },
    Done { mac: String, ok: bool, msg: String, app_after: String, renamed: Option<String> },
    /// A line for the update log (steps, repeats, errors).
    Log { mac: String, line: String },
}

/// Whole attempts per bootloader phase: after a break the detector is
/// connected again and the phase starts over (it waits in its bootloader).
pub const PHASE_ATTEMPTS: u32 = 3;

#[derive(Clone)]
pub struct FwJob {
    pub id: PeripheralId,
    pub mac: String,
    pub kind: Kind,
    pub short_id: u8,
    pub pin: Option<u16>,
    pub images: Arc<FwImages>,
    pub rename: Option<String>,
}

impl std::fmt::Debug for FwJob {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "FwJob({})", self.mac)
    }
}

fn wt(c: &Characteristic) -> WriteType {
    if c.properties.contains(CharPropFlags::WRITE) { WriteType::WithResponse } else { WriteType::WithoutResponse }
}

/// Connect (10 s, 3 tries, 500 ms apart), find the app service or the boot
/// service, take the first writable and the first notifying characteristic.
pub async fn open(central: &Adapter, id: &PeripheralId) -> Result<Session, String> {
    let p = central.peripheral(id).await.map_err(|e| trf!("Melder nicht gefunden: {e}", "Detector not found: {e}"))?;
    let mut last = String::new();
    let mut ok = p.is_connected().await.unwrap_or(false);
    // Android: a connection left over from before may no longer deliver
    // answers; close it and start clean
    if ok && cfg!(target_os = "android") {
        let _ = tokio::time::timeout(Duration::from_millis(3000), p.disconnect()).await;
        tokio::time::sleep(Duration::from_millis(500)).await;
        ok = false;
    }
    for _ in 0..3 {
        if ok {
            break;
        }
        match tokio::time::timeout(Duration::from_millis(CONNECT_TIMEOUT_MS), p.connect()).await {
            Ok(Ok(())) => ok = true,
            Ok(Err(e)) => last = e.to_string(),
            Err(_) => last = tr("Zeitüberschreitung", "Timeout").into(),
        }
        if !ok {
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    }
    if !ok {
        return Err(trf!("Verbinden fehlgeschlagen: {last}", "Connecting failed: {last}"));
    }
    // with time limits: a step the system never answers must not hang the update
    tokio::time::timeout(Duration::from_secs(15), p.discover_services())
        .await
        .map_err(|_| tr("Dienste des Melders nicht gefunden (Zeitüberschreitung)", "Detector services not found (timeout)").to_string())?
        .map_err(|e| e.to_string())?;
    let chars: Vec<Characteristic> = p.characteristics().into_iter().collect();
    let app: Vec<&Characteristic> = chars.iter().filter(|c| c.service_uuid == crate::protocol::DETECTOR_SERVICE).collect();
    let (set, boot) = if !app.is_empty() { (app, false) } else { (chars.iter().filter(|c| c.service_uuid == BOOT_SERVICE).collect(), true) };
    if set.is_empty() {
        let _ = tokio::time::timeout(Duration::from_secs(5), p.disconnect()).await;
        return Err(tr("Das Gerät hat keinen Melder-Dienst.", "The device has no detector service.").into());
    }
    let w = set.iter().find(|c| c.properties.intersects(CharPropFlags::WRITE | CharPropFlags::WRITE_WITHOUT_RESPONSE)).map(|c| (*c).clone()).ok_or(tr("Kein Schreibkanal am Melder.", "No write channel on the detector."))?;
    let n = set.iter().find(|c| c.properties.intersects(CharPropFlags::NOTIFY | CharPropFlags::INDICATE)).map(|c| (*c).clone()).ok_or(tr("Kein Antwortkanal am Melder.", "No reply channel on the detector."))?;
    let notes = p.notifications().await.map_err(|e| e.to_string())?;
    tokio::time::timeout(Duration::from_secs(10), p.subscribe(&n))
        .await
        .map_err(|_| tr("Antwortkanal des Melders nicht bereit (Zeitüberschreitung)", "Detector reply channel not ready (timeout)").to_string())?
        .map_err(|e| e.to_string())?;
    Ok(Session { p, w, notes, boot, pending: Vec::new() })
}

impl Session {
    async fn send(&mut self, bytes: &[u8]) -> Result<(), String> {
        tokio::time::timeout(Duration::from_millis(4000), self.p.write(&self.w, bytes, wt(&self.w))).await.map_err(|_| tr("Zeitüberschreitung beim Senden", "Timeout while sending").to_string())?.map_err(|e| e.to_string())
    }

    /// Throw away notifications already waiting (late answers to an earlier
    /// packet), so the next answer belongs to the next packet.
    fn drain(&mut self) {
        use futures::FutureExt;
        while let Some(Some(_)) = self.notes.next().now_or_never() {}
    }

    /// Next notification that `accept` takes, within `ms`.
    async fn wait<T>(&mut self, ms: u64, mut accept: impl FnMut(&[u8]) -> Option<T>) -> Option<T> {
        let deadline = tokio::time::Instant::now() + Duration::from_millis(ms);
        loop {
            match tokio::time::timeout_at(deadline, self.notes.next()).await {
                Ok(Some(n)) => {
                    if let Some(t) = accept(&n.value) {
                        return Some(t);
                    }
                    // keep DALI status / loop-back events for whoever waits for them
                    if let Some((ty, p)) = parse_any(&n.value) {
                        if UNSOLICITED.contains(&ty) && self.pending.len() < 32 {
                            self.pending.push((ty, p));
                        }
                    }
                }
                _ => return None,
            }
        }
    }

    /// One telegram; with a reply type, wait for it (2000 ms, 3 tries, 150 ms apart).
    pub async fn request(&mut self, ty: u16, payload: &[u8], reply: Option<u16>) -> Result<Vec<u8>, String> {
        self.request_t(ty, payload, reply, TIMEOUT_MS, RETRIES).await
    }

    pub async fn request_t(&mut self, ty: u16, payload: &[u8], reply: Option<u16>, ms: u64, tries: u32) -> Result<Vec<u8>, String> {
        let t = telegram(ty, payload);
        let mut err = String::from(tr("keine Antwort", "no reply"));
        for _ in 0..tries.max(1) {
            match self.send(&t).await {
                Ok(()) => {
                    let Some(r) = reply else { return Ok(Vec::new()) };
                    if let Some(p) = self.wait(ms, |d| reply_payload(d, r)).await {
                        return Ok(p);
                    }
                }
                Err(e) => err = e,
            }
            tokio::time::sleep(Duration::from_millis(RETRY_DELAY_MS)).await;
        }
        Err(trf!("Melder antwortet nicht auf Telegramm {ty} ({err})", "Detector does not answer telegram {ty} ({err})"))
    }

    /// Login (16 -> 17), then the PIN check (305 -> 306) when one is given.
    pub async fn login(&mut self, pin: Option<u16>) -> Result<(), String> {
        let r = self.request(T_LOGIN, &LOGIN_VALUE.to_le_bytes(), Some(T_LOGIN + 1)).await?;
        match r.first() {
            Some(1) | Some(2) | Some(3) => {}
            _ => return Err(tr("Der Melder lehnt die Anmeldung ab.", "The detector rejects the login.").into()),
        }
        if let Some(pin) = pin {
            let r = self.request(T_CHECK_PIN, &pin.to_le_bytes(), Some(T_CHECK_PIN + 1)).await?;
            if r.first() != Some(&0) {
                return Err(tr("Falscher PIN-Code.", "Wrong PIN code.").into());
            }
        }
        Ok(())
    }

    pub async fn versions(&mut self) -> (String, String, String, String) {
        let sw = self.request(T_SW_VERSION, &[], Some(T_SW_VERSION + 1)).await.unwrap_or_default();
        let text: String = sw.iter().map(|&b| b as char).collect::<String>().trim_matches(char::from(0)).to_string();
        let (app, boot) = parse_versions(&text);
        let act = self.request_t(T_ACTOR_VERSION, &[], Some(T_ACTOR_VERSION + 1), TIMEOUT_MS, 1).await.unwrap_or_default();
        let actor = parse_actor_version(&act.iter().map(|&b| b as char).collect::<String>());
        (text, app, boot, actor)
    }

    pub async fn read_all(&mut self) -> Result<DetInfo, String> {
        let (sw_text, app, boot, actor) = self.versions().await;
        // the original also reads the profile (265); it is not needed here
        let _ = self.request(T_GET_PROFILE, &[], Some(T_GET_PROFILE + 1)).await;
        let config = self.request(T_GET_USER_CONFIG, &[], Some(T_GET_USER_CONFIG + 1)).await?;
        if config.len() < USER_CONFIG_LEN {
            return Err(trf!("Einstellungen unvollständig empfangen ({} Bytes)", "Settings received incompletely ({} bytes)", config.len()));
        }
        Ok(DetInfo { sw_text, app, boot, actor, config })
    }

    /// Telegrams answered by a SetResult byte (0 = ACK).
    pub async fn set(&mut self, ty: u16, payload: &[u8]) -> Result<(), String> {
        let r = self.request(ty, payload, Some(ty + 1)).await?;
        match r.first() {
            Some(0) => Ok(()),
            Some(1) => Err(tr("Der Melder lehnt einen Wert ab (NACK_RANGE_CHECK).", "The detector rejects a value (NACK_RANGE_CHECK).").into()),
            Some(2) => Err(tr("Speicherfehler im Melder (NACK_NVM).", "Memory error in the detector (NACK_NVM).").into()),
            Some(3) => Err(tr("Falsche Telegrammlänge (NACK_FRAME_SIZE_ERROR).", "Wrong telegram length (NACK_FRAME_SIZE_ERROR).").into()),
            Some(4) => Err(tr("Nur in der Einschaltphase erlaubt (NACK_OPENPERIOD).", "Only allowed during the power-on phase (NACK_OPENPERIOD).").into()),
            _ => Err(tr("Unbekannte Antwort des Melders.", "Unknown reply from the detector.").into()),
        }
    }

    pub async fn close(&mut self) {
        let _ = tokio::time::timeout(Duration::from_secs(5), self.p.disconnect()).await;
    }
}

// ------------------------------------------------------- bootloader links ----

/// A complete Cypress bootloader frame: `01 status len(LE) … checksum(LE) 17`.
pub fn is_boot_frame(d: &[u8]) -> bool {
    d.len() >= 7 && d[0] == 0x01 && d[d.len() - 1] == 0x17 && u16::from_le_bytes([d[2], d[3]]) as usize + 7 == d.len()
}

/// Cypress packets straight on the boot service: 1000 ms per reply, 3 tries,
/// 500 ms pause (NikoBleDevice::SendFirmwareRequest). Unlike the original,
/// answers that arrive late (after a retry) are thrown away before the next
/// packet, only complete bootloader frames count as an answer, and a failed
/// write is retried too.
struct BootLink<'a>(&'a mut Session);

impl Link for BootLink<'_> {
    async fn xfer(&mut self, packet: Vec<u8>, reply: bool) -> Result<Vec<u8>, String> {
        let cmd = packet.get(1).copied().unwrap_or(0);
        let mut why = String::from(tr("keine Antwort", "no reply"));
        for _ in 0..3 {
            self.0.drain();
            match self.0.send(&packet).await {
                Ok(()) => {
                    if !reply {
                        return Ok(Vec::new());
                    }
                    if let Some(r) = self.0.wait(1000, |d| is_boot_frame(d).then(|| d.to_vec())).await {
                        return Ok(r);
                    }
                    why = tr("keine Antwort", "no reply").into();
                }
                Err(e) => why = trf!("Senden fehlgeschlagen: {e}", "Sending failed: {e}"),
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        Err(trf!("Bootloader antwortet nicht (Befehl {cmd:02X}, {why})", "Bootloader does not answer (command {cmd:02X}, {why})"))
    }
}

/// Actor packets tunnelled in telegram 20 -> 21 (2000 ms, 3 tries); a missing
/// answer to "exit bootloader" (0x3B) is fine because the actor restarts.
struct ActorLink<'a>(&'a mut Session);

impl Link for ActorLink<'_> {
    async fn xfer(&mut self, packet: Vec<u8>, reply: bool) -> Result<Vec<u8>, String> {
        let exit = packet.get(1) == Some(&bootloader::CMD_EXIT);
        match self.0.request(T_ACTOR_BOOT_PACKET, &packet, Some(T_ACTOR_BOOT_PACKET + 1)).await {
            Ok(r) => Ok(r),
            Err(_) if exit || !reply => Ok(Vec::new()),
            Err(e) => Err(e),
        }
    }
}

// --------------------------------------------------------- firmware update ----


/// The phases a detector needs, in the original's order
/// (ToolsMaintenanceFirmwareViewModel, FirmwareVersionService).
pub fn plan(kind: Kind, v: &crate::fwupdate::BundleVersions, app: &str, boot: &str, actor: &str, in_boot: bool) -> Vec<(&'static str, String)> {
    let need_bl = in_boot || is_newer(&v.bldr, boot);
    let app_v = v.app_for(kind);
    let need_app = need_bl || is_newer(&app_v, app);
    let actor_v = v.actor_for(kind);
    let need_actor = actor_v.as_ref().map(|a| in_boot || is_newer(a, actor)).unwrap_or(false);
    let mut out = Vec::new();
    let new_order = app_v.trim_start_matches(|c: char| c.is_ascii_alphabetic()).parse::<u32>().map(|n| n >= 218).unwrap_or(true);
    let actor_entry = || (crate::fwupdate::BundleVersions::actor_tag(kind).unwrap_or(""), tr("Aktor", "Actor").to_string());
    if need_actor && !new_order {
        out.push(actor_entry());
    }
    if need_bl {
        out.push(("BL1", "Bootloader".to_string()));
    }
    if need_app {
        out.push((crate::fwupdate::BundleVersions::app_tag(kind), tr("Anwendung", "Application").to_string()));
    }
    if need_actor && new_order {
        out.push(actor_entry());
    }
    out
}

pub async fn run_update(central: Adapter, job: FwJob, send: impl Fn(FwEvent) + Send + Sync) {
    let mac = job.mac.clone();
    let progress = |step: &str, frac: f32| send(FwEvent::Progress { mac: mac.clone(), step: step.into(), frac });
    let result = update_inner(&central, &job, &progress, &send).await;
    let line = match &result {
        Ok((app, _)) => trf!("Update fertig, Anwendung jetzt {app}", "Update done, application now {app}"),
        Err(e) if e == "BEREITS_AKTUELL" => tr("Bereits aktuell", "Already up to date").to_string(),
        Err(e) => trf!("Fehler: {e}", "Error: {e}"),
    };
    send(FwEvent::Log { mac: job.mac.clone(), line });
    match result {
        Ok((app_after, renamed)) => send(FwEvent::Done { mac: job.mac.clone(), ok: true, msg: String::new(), app_after, renamed }),
        Err(e) => send(FwEvent::Done { mac: job.mac.clone(), ok: false, msg: e, app_after: String::new(), renamed: None }),
    }
}

/// Connect again after a restart of the detector: a few rounds, because a
/// detector that has just written its bootloader may need longer.
async fn reopen(central: &Adapter, id: &PeripheralId, log: &(dyn Fn(String) + Sync)) -> Result<Session, String> {
    let mut last = String::new();
    for round in 0..3 {
        match open(central, id).await {
            Ok(s) => return Ok(s),
            Err(e) => {
                log(trf!("Verbinden (Runde {}) fehlgeschlagen: {e}", "Connecting (round {}) failed: {e}", round + 1));
                last = e;
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
        }
    }
    Err(last)
}

async fn update_inner(central: &Adapter, job: &FwJob, progress: &(dyn Fn(&str, f32) + Sync), send: &(dyn Fn(FwEvent) + Sync)) -> Result<(String, Option<String>), String> {
    let log = |line: String| send(FwEvent::Log { mac: job.mac.clone(), line });
    progress(tr("Verbinden", "Connecting"), 0.0);
    let mut s = reopen(central, &job.id, &log).await?;
    log(format!("{}{}", tr("Verbunden", "Connected"), if s.boot { tr(" (Melder im Bootloader)", " (detector in bootloader)") } else { "" }));
    let in_boot = s.boot;
    let (mut app, mut boot, mut actor, mut saved) = (String::new(), String::new(), String::new(), None);
    if !in_boot {
        s.login(job.pin).await?;
        let (_, a, b, c) = s.versions().await;
        (app, boot, actor) = (a, b, c);
        send(FwEvent::Versions { mac: job.mac.clone(), app: app.clone() });
        // keep the settings to restore them afterwards (SaveLocalCopyOfSensorDataBeforeFwUpgrade)
        saved = s.request(T_GET_USER_CONFIG, &[], Some(T_GET_USER_CONFIG + 1)).await.ok().filter(|c| c.len() >= USER_CONFIG_LEN);
    }
    let phases = plan(job.kind, &job.images.versions, &app, &boot, &actor, in_boot);
    log(trf!(
        "Melder: Anwendung {} · Bootloader {} · Aktor {} → Schritte: {}",
        "Detector: application {} · bootloader {} · actor {} → steps: {}",
        if app.is_empty() { "?" } else { &app },
        if boot.is_empty() { "?" } else { &boot },
        if actor.is_empty() { "-" } else { &actor },
        if phases.is_empty() { tr("keine", "none").to_string() } else { phases.iter().map(|p| format!("{} ({})", p.1, p.0)).collect::<Vec<_>>().join(", ") }
    ));
    if phases.is_empty() {
        s.close().await;
        return Err("BEREITS_AKTUELL".into());
    }
    let n = phases.len() as f32;
    for (k, (tag, label)) in phases.iter().enumerate() {
        let (name, text) = job.images.image(tag).ok_or_else(|| trf!("Datei {tag} fehlt im Firmware-Paket", "File {tag} is missing in the firmware package"))?;
        let base = k as f32 / n;
        let is_actor = Some(*tag) == crate::fwupdate::BundleVersions::actor_tag(job.kind);
        if is_actor {
            // actor: tunnel through the running detector application
            if s.boot {
                s.close().await;
                tokio::time::sleep(Duration::from_secs(10)).await;
                s = reopen(central, &job.id, &log).await?;
            }
            log(trf!("{label}: über den Melder übertragen", "{label}: transfer through the detector"));
            s.login(job.pin).await?;
            let mut in_actor_boot = false;
            for _ in 0..3 {
                let _ = s.request(T_JUMP_TO_BOOT, &[2], None).await;
                tokio::time::sleep(Duration::from_secs(3)).await;
                if let Ok(r) = s.request(T_ACTOR_BOOT_STATE, &[], Some(T_ACTOR_BOOT_STATE + 1)).await {
                    if r.first() == Some(&1) {
                        in_actor_boot = true;
                        break;
                    }
                }
            }
            if !in_actor_boot {
                return Err(tr("Der Aktor wechselt nicht in den Bootloader.", "The actor does not switch to the bootloader.").into());
            }
            progress(&trf!("{label} übertragen", "{label}: transferring"), base);
            bootloader::program(name, text, None, bootloader::ACTOR_MAX_TRANSFER, &mut ActorLink(&mut s), |f| progress(&trf!("{label} übertragen", "{label}: transferring"), base + f / n)).await.map_err(|e| format!("{label}: {e}"))?;
        } else {
            let mut attempt = 1;
            loop {
                if !s.boot {
                    progress(&trf!("{label}: Bootloader starten", "{label}: starting bootloader"), base);
                    log(trf!("{label}: Melder in den Bootloader schalten", "{label}: switching the detector to the bootloader"));
                    let _ = s.request(T_JUMP_TO_BOOT, &[1], None).await;
                    s.close().await;
                    tokio::time::sleep(Duration::from_secs(10)).await;
                    s = reopen(central, &job.id, &log).await?;
                    if !s.boot {
                        log(trf!("{label}: Melder meldet sich nicht im Bootloader", "{label}: detector does not appear in the bootloader"));
                        if attempt < PHASE_ATTEMPTS {
                            attempt += 1;
                            continue;
                        }
                        return Err(tr("Der Melder ist nicht in den Bootloader gewechselt.", "The detector did not switch to the bootloader.").into());
                    }
                }
                let step = if attempt > 1 { trf!("{label} übertragen (Versuch {attempt})", "{label}: transferring (attempt {attempt})") } else { trf!("{label} übertragen", "{label}: transferring") };
                progress(&step, base);
                log(format!("{step}: {name}"));
                let r = bootloader::program(name, text, Some(bootloader::SENSOR_KEY), bootloader::SENSOR_MAX_TRANSFER, &mut BootLink(&mut s), |f| progress(&step, base + f / n)).await;
                match r {
                    Ok(()) => {
                        log(trf!("{label}: fertig", "{label}: done"));
                        break;
                    }
                    Err(e) => {
                        log(trf!("{label}: abgebrochen – {e}", "{label}: aborted – {e}"));
                        // a broken transfer leaves the detector in its bootloader:
                        // connect again and start the phase over
                        s.close().await;
                        if attempt >= PHASE_ATTEMPTS {
                            return Err(trf!("{label}: {e} (nach {PHASE_ATTEMPTS} Versuchen)", "{label}: {e} (after {PHASE_ATTEMPTS} attempts)"));
                        }
                        attempt += 1;
                        progress(&trf!("{label}: neuer Versuch {attempt}", "{label}: new attempt {attempt}"), base);
                        tokio::time::sleep(Duration::from_secs(3)).await;
                        s = reopen(central, &job.id, &log).await?;
                    }
                }
            }
        }
        // the detector restarts; 10 s like the original between phases
        s.close().await;
        tokio::time::sleep(Duration::from_secs(10)).await;
        if k + 1 < phases.len() {
            s = reopen(central, &job.id, &log).await?;
        }
    }
    progress(tr("Einstellungen wiederherstellen", "Restoring settings"), 0.99);
    let mut s = reopen(central, &job.id, &log).await?;
    if s.boot {
        return Err(tr("Der Melder startet nach dem Update im Bootloader – bitte erneut versuchen.", "The detector starts in the bootloader after the update – please try again.").into());
    }
    s.login(job.pin).await?;
    if let Some(cfg) = saved {
        s.set(T_SET_USER_CONFIG, &cfg[..USER_CONFIG_LEN]).await.map_err(|e| trf!("Update fertig, Einstellungen nicht wiederhergestellt: {e}", "Update done, settings not restored: {e}"))?;
    }
    let mut renamed = None;
    if let Some(name) = &job.rename {
        if s.set(T_SET_NAME, &name_payload(job.short_id, name)).await.is_ok() {
            renamed = Some(name.clone());
        }
    }
    let (_, app_after, _, _) = s.versions().await;
    s.close().await;
    Ok((app_after, renamed))
}

pub fn pin_number(pin: &str) -> Option<u16> {
    pin.trim().parse::<u16>().ok()
}
