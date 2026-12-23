// Real Bluetooth LE access (Windows WinRT / macOS / Linux via btleplug).
// A background thread owns a tokio runtime; the UI sends commands and polls
// events every frame, so the window never blocks on the radio.

#![allow(dead_code)] // the full command/event set is kept for diagnostics

use crate::i18n::tr;
use btleplug::api::{Central, CentralEvent, CharPropFlags, Manager as _, Peripheral as _, ScanFilter, WriteType};
use btleplug::platform::{Adapter, Manager, Peripheral, PeripheralId};
use futures::StreamExt;
use std::sync::mpsc;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub enum Cmd {
    StartScan,
    StopScan,
    Connect(PeripheralId),
    Disconnect,
    /// Write to the write characteristic chosen after connecting.
    Write(Vec<u8>),
    /// Write to one characteristic.
    WriteTo(Uuid, Vec<u8>),
    /// Read one characteristic.
    Read(Uuid),
    /// Run writes and pauses in order (IR telegram sequences).
    Sequence(String, Vec<crate::protocol::Step>),
    /// Real detector: connect, log in (PIN), read versions and settings.
    DetConnect { id: PeripheralId, pin: Option<u16> },
    /// Write the whole 160-byte user configuration.
    DetSetConfig(Vec<u8>),
    DetRename { short_id: u8, name: String },
    DetLed(bool),
    DetFactoryReset,
    /// Some = set this PIN, None = remove the PIN.
    DetSetPin(Option<u16>),
    DetClose,
    /// A job on the connected detector (flows.rs); answered with DetEvent::Flow.
    DetFlow { op: String, flow: crate::flows::Flow, data: crate::sensor::SensorData },
    /// Full firmware update of one detector (runs as its own task).
    FwUpdate(crate::detble::FwJob),
}

#[derive(Debug, Clone)]
pub struct Found {
    pub id: PeripheralId,
    pub name: String,
    pub address: String,
    pub rssi: Option<i16>,
    pub services: Vec<Uuid>,
    pub manufacturer: Vec<(u16, Vec<u8>)>,
}

/// A newer report of a device already in the list. Reports without advert
/// data (e.g. while or right after a connection, the system keeps the device
/// but forgets its advert) keep the last known name, services and
/// manufacturer data, so a detector does not vanish from the list.
pub fn merge_found(old: &Found, new: &Found) -> Found {
    Found {
        id: new.id.clone(),
        name: if new.name.is_empty() { old.name.clone() } else { new.name.clone() },
        address: new.address.clone(),
        rssi: new.rssi.or(old.rssi),
        services: if new.services.is_empty() { old.services.clone() } else { new.services.clone() },
        manufacturer: if new.manufacturer.is_empty() { old.manufacturer.clone() } else { new.manufacturer.clone() },
    }
}

#[derive(Debug, Clone)]
pub struct CharInfo {
    pub service: Uuid,
    pub uuid: Uuid,
    pub props: String,
}

#[derive(Debug, Clone)]
pub enum Event {
    /// No Bluetooth adapter could be opened on this PC.
    NoAdapter(String),
    AdapterReady(String),
    Scanning(bool),
    Device(Found),
    Connected { name: String, chars: Vec<CharInfo>, write: Option<Uuid>, notify: Vec<Uuid> },
    Disconnected,
    Notification { uuid: Uuid, data: Vec<u8> },
    Written(usize),
    ReadValue { uuid: Uuid, data: Vec<u8> },
    SeqProgress { label: String, done: usize, total: usize, sent: Vec<u8> },
    SeqDone { label: String, ok: bool, msg: String },
    Error(String),
    Det(crate::detble::DetEvent),
    Fw(crate::detble::FwEvent),
}

pub struct Ble {
    tx: tokio::sync::mpsc::UnboundedSender<Cmd>,
    rx: mpsc::Receiver<Event>,
}

/// Run on every Bluetooth thread before it is used (Android: makes the thread
/// known to Java, which the Bluetooth bridge needs).
pub static THREAD_START: std::sync::OnceLock<fn()> = std::sync::OnceLock::new();

fn thread_start() {
    if let Some(f) = THREAD_START.get() {
        f();
    }
}

impl Ble {
    pub fn start(repaint: eframe::egui::Context, preferred_service: Option<Uuid>) -> Self {
        let (tx, mut crx) = tokio::sync::mpsc::unbounded_channel::<Cmd>();
        let (etx, rx) = mpsc::channel::<Event>();
        std::thread::Builder::new()
            .name("ble".into())
            .spawn(move || {
                thread_start();
                let rt = match tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().on_thread_start(thread_start).build() {
                    Ok(rt) => rt,
                    Err(e) => {
                        let _ = etx.send(Event::NoAdapter(e.to_string()));
                        return;
                    }
                };
                rt.block_on(async move {
                    let send = |e: Event| {
                        let _ = etx.send(e);
                        repaint.request_repaint();
                    };
                    let central = match open_adapter().await {
                        Ok((a, info)) => {
                            send(Event::AdapterReady(info));
                            a
                        }
                        Err(e) => {
                            send(Event::NoAdapter(e));
                            return;
                        }
                    };
                    let mut events = match central.events().await {
                        Ok(ev) => ev,
                        Err(e) => {
                            send(Event::NoAdapter(e.to_string()));
                            return;
                        }
                    };
                    let mut connected: Option<Peripheral> = None;
                    let mut write_char: Option<btleplug::api::Characteristic> = None;
                    let mut all_chars: Vec<btleplug::api::Characteristic> = Vec::new();
                    let etx2 = etx.clone();
                    let repaint2 = repaint.clone();
                    let mut notif: Option<std::pin::Pin<Box<dyn futures::Stream<Item = btleplug::api::ValueNotification> + Send>>> = None;
                    let mut det: Option<crate::detble::Session> = None;
                    let det_send = |e: crate::detble::DetEvent| send(Event::Det(e));
                    loop {
                        tokio::select! {
                            cmd = crx.recv() => {
                                let Some(cmd) = cmd else { break };
                                match cmd {
                                    Cmd::DetConnect { id, pin } => {
                                        use crate::detble::DetEvent;
                                        if let Some(mut s) = det.take() {
                                            s.close().await;
                                        }
                                        // searching while talking to a detector disturbs the
                                        // connection (Android in particular): stop it first
                                        let _ = central.stop_scan().await;
                                        send(Event::Scanning(false));
                                        det_send(DetEvent::Status(tr("Verbinde…", "Connecting…").into()));
                                        let r = async {
                                            let mut s = crate::detble::open(&central, &id).await?;
                                            if s.boot {
                                                s.close().await;
                                                return Err(tr("Der Melder ist im Bootloader. Bitte zuerst ein Firmware-Update ausführen.", "The detector is in the bootloader. Please run a firmware update first.").to_string());
                                            }
                                            det_send(DetEvent::Status(tr("Anmelden…", "Logging in…").into()));
                                            if let Err(e) = s.login(pin).await {
                                                // no answer: start the connection once more from scratch
                                                s.close().await;
                                                if e.contains("Falscher PIN") || e.contains("lehnt") || e.contains("Wrong PIN") || e.contains("rejects") {
                                                    return Err(e);
                                                }
                                                tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
                                                det_send(DetEvent::Status(tr("Neu verbinden…", "Reconnecting…").into()));
                                                s = crate::detble::open(&central, &id).await?;
                                                det_send(DetEvent::Status(tr("Anmelden…", "Logging in…").into()));
                                                if let Err(e) = s.login(pin).await {
                                                    s.close().await;
                                                    return Err(e);
                                                }
                                            }
                                            det_send(DetEvent::Status(tr("Einstellungen lesen…", "Reading settings…").into()));
                                            match s.read_all().await {
                                                Ok(info) => Ok((s, info)),
                                                Err(e) => {
                                                    s.close().await;
                                                    Err(e)
                                                }
                                            }
                                        }
                                        .await;
                                        match r {
                                            Ok((s, info)) => {
                                                det = Some(s);
                                                det_send(DetEvent::Ready(info));
                                            }
                                            Err(e) => {
                                                det_send(DetEvent::Result { op: "connect".into(), ok: false, msg: e, data: Vec::new() });
                                                // back to the list: keep searching (quietly, the
                                                // error message stays on screen)
                                                let _ = central.start_scan(ScanFilter::default()).await;
                                            }
                                        }
                                    }
                                    Cmd::DetSetConfig(_) | Cmd::DetRename { .. } | Cmd::DetLed(_) | Cmd::DetFactoryReset | Cmd::DetSetPin(_) => {
                                        use crate::detble::DetEvent;
                                        use crate::niko::*;
                                        let Some(s) = det.as_mut() else {
                                            det_send(DetEvent::Result { op: "write".into(), ok: false, msg: tr("Kein Melder verbunden.", "No detector connected.").into(), data: Vec::new() });
                                            continue;
                                        };
                                        let (op, r) = match cmd {
                                            Cmd::DetSetConfig(b) => ("config", s.set(T_SET_USER_CONFIG, &b).await),
                                            Cmd::DetRename { short_id, name } => ("rename", s.set(T_SET_NAME, &name_payload(short_id, &name)).await),
                                            Cmd::DetLed(on) => ("led", s.request(T_LED_PING, &[2, on as u8], Some(T_LED_PING + 1)).await.map(|_| ())),
                                            Cmd::DetFactoryReset => ("reset", s.set(T_FACTORY_RESET, &[0]).await),
                                            Cmd::DetSetPin(Some(p)) => ("pin", { let mut v = vec![1]; v.extend_from_slice(&p.to_le_bytes()); s.set(T_SET_PIN, &v).await }),
                                            Cmd::DetSetPin(None) => ("pin", s.request(T_CLEAR_PIN, &[], Some(T_CLEAR_PIN + 1)).await.and_then(|r| if r.first() == Some(&0) { Ok(()) } else { Err(tr("PIN konnte nicht entfernt werden.", "Could not remove the PIN.").into()) })),
                                            _ => unreachable!(),
                                        };
                                        let refreshed = if op == "reset" || op == "config" {
                                            s.request(T_GET_USER_CONFIG, &[], Some(T_GET_USER_CONFIG + 1)).await.ok()
                                        } else {
                                            None
                                        };
                                        match r {
                                            Ok(()) => det_send(DetEvent::Result { op: op.into(), ok: true, msg: String::new(), data: refreshed.unwrap_or_default() }),
                                            Err(e) => det_send(DetEvent::Result { op: op.into(), ok: false, msg: e, data: Vec::new() }),
                                        }
                                    }
                                    Cmd::DetClose => {
                                        if let Some(mut s) = det.take() {
                                            s.close().await;
                                        }
                                        det_send(crate::detble::DetEvent::Closed);
                                        // the search was stopped for the connection: start it
                                        // again, so the detector shows up again at once (it
                                        // advertises again after the disconnect)
                                        if central.start_scan(ScanFilter::default()).await.is_ok() {
                                            send(Event::Scanning(true));
                                        }
                                    }
                                    Cmd::DetFlow { op, flow, data } => {
                                        use crate::detble::DetEvent;
                                        use crate::flows::FlowMsg;
                                        let result = match det.as_mut() {
                                            Some(s) => {
                                                let op2 = op.clone();
                                                let prog = |t: &str, f: f32| det_send(DetEvent::Flow(FlowMsg::Progress { op: op2.clone(), text: t.to_string(), frac: f }));
                                                crate::flows::run(s, flow, data, &prog).await
                                            }
                                            None => Err(tr("Kein Melder verbunden.", "No detector connected.").to_string()),
                                        };
                                        det_send(DetEvent::Flow(FlowMsg::Done { op, result }));
                                    }
                                    Cmd::FwUpdate(job) => {
                                        let c = central.clone();
                                        let etx = etx2.clone();
                                        let rp = repaint2.clone();
                                        tokio::spawn(async move {
                                            use futures::FutureExt;
                                            let mac = job.mac.clone();
                                            let etx2 = etx.clone();
                                            let rp2 = rp.clone();
                                            let run = crate::detble::run_update(c, job, move |e| {
                                                let _ = etx.send(Event::Fw(e));
                                                rp.request_repaint();
                                            });
                                            // an unexpected error inside the update ends only this
                                            // update (reported in the list), not the app
                                            if let Err(p) = std::panic::AssertUnwindSafe(run).catch_unwind().await {
                                                let why = p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
                                                let msg = trf!("Interner Fehler im Update: {why}", "Internal error in the update: {why}");
                                                let _ = etx2.send(Event::Fw(crate::detble::FwEvent::Log { mac: mac.clone(), line: msg.clone() }));
                                                let _ = etx2.send(Event::Fw(crate::detble::FwEvent::Done { mac, ok: false, msg, app_after: String::new(), renamed: None }));
                                                rp2.request_repaint();
                                            }
                                        });
                                    }
                                    Cmd::StartScan => match central.start_scan(ScanFilter::default()).await {
                                        Ok(()) => send(Event::Scanning(true)),
                                        Err(e) => send(Event::Error(trf!("Suche konnte nicht starten: {e}", "Search could not start: {e}"))),
                                    },
                                    Cmd::StopScan => {
                                        let _ = central.stop_scan().await;
                                        send(Event::Scanning(false));
                                    }
                                    Cmd::Connect(id) => {
                                        let _ = central.stop_scan().await;
                                        send(Event::Scanning(false));
                                        match connect(&central, &id, preferred_service).await {
                                            Ok((p, name, chars, w, notify, stream)) => {
                                                send(Event::Connected {
                                                    name,
                                                    chars,
                                                    write: w.as_ref().map(|c| c.uuid),
                                                    notify,
                                                });
                                                all_chars = p.characteristics().into_iter().collect();
                                                connected = Some(p);
                                                write_char = w;
                                                notif = stream;
                                            }
                                            Err(e) => send(Event::Error(trf!("Verbindung fehlgeschlagen: {e}", "Connection failed: {e}"))),
                                        }
                                    }
                                    Cmd::Disconnect => {
                                        if let Some(p) = connected.take() {
                                            let _ = p.disconnect().await;
                                        }
                                        write_char = None;
                                        notif = None;
                                        send(Event::Disconnected);
                                    }
                                    Cmd::Write(bytes) => match (&connected, &write_char) {
                                        (Some(p), Some(c)) => {
                                            let wt = if c.properties.contains(CharPropFlags::WRITE) { WriteType::WithResponse } else { WriteType::WithoutResponse };
                                            match p.write(c, &bytes, wt).await {
                                                Ok(()) => send(Event::Written(bytes.len())),
                                                Err(e) => send(Event::Error(trf!("Senden fehlgeschlagen: {e}", "Sending failed: {e}"))),
                                            }
                                        }
                                        _ => send(Event::Error(tr("Kein Adapter verbunden.", "No adapter connected.").into())),
                                    },
                                    Cmd::WriteTo(u, bytes) => match (&connected, all_chars.iter().find(|c| c.uuid == u)) {
                                        (Some(p), Some(c)) => match p.write(c, &bytes, write_type(c)).await {
                                            Ok(()) => send(Event::Written(bytes.len())),
                                            Err(e) => send(Event::Error(trf!("Senden fehlgeschlagen: {e}", "Sending failed: {e}"))),
                                        },
                                        (None, _) => send(Event::Error(tr("Kein Adapter verbunden.", "No adapter connected.").into())),
                                        (_, None) => send(Event::Error(trf!("Kanal {u} fehlt am Gerät.", "Channel {u} is missing on the device."))),
                                    },
                                    Cmd::Read(u) => {
                                        if let (Some(p), Some(c)) = (&connected, all_chars.iter().find(|c| c.uuid == u)) {
                                            match p.read(c).await {
                                                Ok(data) => send(Event::ReadValue { uuid: u, data }),
                                                Err(e) => send(Event::Error(trf!("Lesen fehlgeschlagen: {e}", "Read failed: {e}"))),
                                            }
                                        }
                                    }
                                    Cmd::Sequence(label, steps) => match &connected {
                                        Some(p) => {
                                            let p = p.clone();
                                            let chars = all_chars.clone();
                                            let etx = etx2.clone();
                                            let rp = repaint2.clone();
                                            tokio::spawn(async move { run_sequence(p, chars, label, steps, etx, rp).await });
                                        }
                                        None => send(Event::SeqDone { label, ok: false, msg: tr("Kein Adapter verbunden.", "No adapter connected.").into() }),
                                    },
                                }
                            }
                            ev = events.next() => {
                                let Some(ev) = ev else { break };
                                match ev {
                                    CentralEvent::DeviceDiscovered(id) | CentralEvent::DeviceUpdated(id) => {
                                        if let Ok(p) = central.peripheral(&id).await {
                                            if let Ok(Some(pr)) = p.properties().await {
                                                send(Event::Device(Found {
                                                    id,
                                                    name: pr.local_name.unwrap_or_default(),
                                                    address: pr.address.to_string(),
                                                    rssi: pr.rssi,
                                                    services: pr.services,
                                                    manufacturer: pr.manufacturer_data.into_iter().collect(),
                                                }));
                                            }
                                        }
                                    }
                                    CentralEvent::DeviceDisconnected(id) => {
                                        if connected.as_ref().map(|p| p.id() == id).unwrap_or(false) {
                                            connected = None;
                                            all_chars.clear();
                                            write_char = None;
                                            notif = None;
                                            send(Event::Disconnected);
                                        }
                                    }
                                    _ => {}
                                }
                            }
                            n = async {
                                match notif.as_mut() {
                                    Some(s) => s.next().await,
                                    None => futures::future::pending().await,
                                }
                            } => {
                                if let Some(n) = n {
                                    send(Event::Notification { uuid: n.uuid, data: n.value });
                                }
                            }
                        }
                    }
                });
            })
            .expect("ble thread");
        Ble { tx, rx }
    }

    pub fn send(&self, c: Cmd) {
        let _ = self.tx.send(c);
    }

    pub fn poll(&self) -> Vec<Event> {
        self.rx.try_iter().collect()
    }
}

fn write_type(c: &btleplug::api::Characteristic) -> WriteType {
    // The original writes with WriteType.Default; follow what the characteristic offers.
    if c.properties.contains(CharPropFlags::WRITE) { WriteType::WithResponse } else { WriteType::WithoutResponse }
}

async fn run_sequence(
    p: Peripheral,
    chars: Vec<btleplug::api::Characteristic>,
    label: String,
    steps: Vec<crate::protocol::Step>,
    etx: mpsc::Sender<Event>,
    repaint: eframe::egui::Context,
) {
    use crate::protocol::Step;
    let total = steps.iter().filter(|s| matches!(s, Step::Write(..))).count();
    let mut done = 0;
    let fail = |label: String, msg: String| {
        let _ = etx.send(Event::SeqDone { label, ok: false, msg });
        repaint.request_repaint();
    };
    for s in steps {
        match s {
            Step::Wait(ms) => tokio::time::sleep(std::time::Duration::from_millis(ms)).await,
            Step::Write(u, data) => {
                let Some(c) = chars.iter().find(|c| c.uuid == u) else {
                    return fail(label, trf!("Kanal {u} fehlt am Adapter.", "Channel {u} is missing on the adapter."));
                };
                // Each write has a 4 s timeout like Gateway.WriteDataAsync.
                match tokio::time::timeout(std::time::Duration::from_millis(4000), p.write(c, &data, write_type(c))).await {
                    Ok(Ok(())) => {
                        done += 1;
                        let _ = etx.send(Event::SeqProgress { label: label.clone(), done, total, sent: data });
                        repaint.request_repaint();
                    }
                    Ok(Err(e)) => return fail(label, trf!("Senden fehlgeschlagen: {e}", "Sending failed: {e}")),
                    Err(_) => return fail(label, tr("Zeitüberschreitung beim Senden (4 s)", "Timeout while sending (4 s)").into()),
                }
            }
        }
    }
    let _ = etx.send(Event::SeqDone { label, ok: true, msg: trf!("{done} Telegramme gesendet", "{done} telegrams sent") });
    repaint.request_repaint();
}

async fn open_adapter() -> Result<(Adapter, String), String> {
    let manager = Manager::new().await.map_err(|e| trf!("Bluetooth nicht verfügbar: {e}", "Bluetooth not available: {e}"))?;
    let adapters = manager.adapters().await.map_err(|e| trf!("Bluetooth nicht verfügbar: {e}", "Bluetooth not available: {e}"))?;
    let a = adapters.into_iter().next().ok_or_else(|| tr("Kein Bluetooth-Adapter in diesem PC gefunden.", "No Bluetooth adapter found in this PC.").to_string())?;
    let info = a.adapter_info().await.unwrap_or_else(|_| "Bluetooth".into());
    Ok((a, info))
}

type Conn = (
    Peripheral,
    String,
    Vec<CharInfo>,
    Option<btleplug::api::Characteristic>,
    Vec<Uuid>,
    Option<std::pin::Pin<Box<dyn futures::Stream<Item = btleplug::api::ValueNotification> + Send>>>,
);

async fn connect(central: &Adapter, id: &PeripheralId, preferred_service: Option<Uuid>) -> Result<Conn, String> {
    let p = central.peripheral(id).await.map_err(|e| e.to_string())?;
    let name = p.properties().await.ok().flatten().and_then(|pr| pr.local_name).unwrap_or_else(|| tr("Gerät", "Device").into());
    tokio::time::timeout(std::time::Duration::from_secs(15), p.connect())
        .await
        .map_err(|_| tr("Zeitüberschreitung beim Verbinden", "Timeout while connecting").to_string())?
        .map_err(|e| e.to_string())?;
    p.discover_services().await.map_err(|e| e.to_string())?;
    let chars: Vec<btleplug::api::Characteristic> = p.characteristics().into_iter().collect();
    let infos = chars
        .iter()
        .map(|c| CharInfo { service: c.service_uuid, uuid: c.uuid, props: format!("{:?}", c.properties) })
        .collect();
    // Like the original (NikoBleDevice.ConnectToService): take the characteristic
    // that can be written as the send channel and every one that can notify as
    // the receive channel, preferring the known service when it is present.
    let in_pref = |c: &&btleplug::api::Characteristic| preferred_service.map(|s| c.service_uuid == s).unwrap_or(true);
    let writable = |c: &&btleplug::api::Characteristic| c.properties.intersects(CharPropFlags::WRITE | CharPropFlags::WRITE_WITHOUT_RESPONSE);
    let w = chars.iter().filter(in_pref).find(writable).or_else(|| chars.iter().find(writable)).cloned();
    let mut notify = Vec::new();
    for c in chars.iter().filter(|c| c.properties.intersects(CharPropFlags::NOTIFY | CharPropFlags::INDICATE)) {
        if p.subscribe(c).await.is_ok() {
            notify.push(c.uuid);
        }
    }
    let stream = p.notifications().await.ok();
    Ok((p, name, infos, w, notify, stream))
}
