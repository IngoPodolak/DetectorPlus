// The original's multi-step detector jobs (SensorCommunicationService and the
// commissioning view models), written once and run against a real detector
// (Bluetooth session) or the demo detector. Every job takes the current
// SensorData and returns the updated one. Rules and sources: MECHANICS.md.

use crate::i18n::tr;
use crate::sensor::*;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Something that answers telegrams: the Bluetooth session or the demo detector.
#[allow(async_fn_in_trait)]
pub trait Port {
    /// One telegram; with a reply type, wait for that reply.
    async fn request(&mut self, ty: u16, payload: &[u8], reply: Option<u16>, ms: u64, tries: u32) -> Result<Vec<u8>, String>;
    /// Wait up to `ms` for an unsolicited telegram of one of `types`.
    async fn note(&mut self, types: &[u16], ms: u64) -> Option<(u16, Vec<u8>)>;
}

async fn sleep(ms: u64) {
    tokio::time::sleep(Duration::from_millis(ms)).await
}

/// Blocks of SensorData that can be uploaded (UploadDataToDevice order).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Block {
    Wired,
    Ble,
    Profile,
    UserConfig,
    DaliPb,
    TwList,
    TwPreset,
    WirelessLink,
}

#[derive(Clone, Debug)]
pub enum Flow {
    /// Read everything (LoadSensorDataFromDevice).
    Load,
    /// Write these blocks, in the original's order.
    Upload(Vec<Block>),
    /// One telegram; with a reply type the first reply byte must be 0 (ACK).
    Send { ty: u16, payload: Vec<u8>, reply: Option<u16> },
    /// Several telegrams in a row (e.g. switching luminaires), same rule.
    SendAll(Vec<(u16, Vec<u8>, Option<u16>)>),
    /// DALI-102 search (0 all into zone 1, 1 totally new, 2 only new) or
    /// DALI-103 search (3 new, 4 only new); then the devices are queried.
    Commission { search: u8 },
    /// Query every control gear (type, groups, scenes) - "Abfrage des DALI-Busses".
    BusScan,
    /// Assign luminaires: (short address, zone 1..4, multizone).
    Assign(Vec<(u8, u8, bool)>),
    /// External relay for HVAC (true) or cut-off (false); 255 = none.
    ExtRelay { hvac: bool, sa: u8 },
    /// Write the common DALI parameters that differ from the detector.
    DaliCommon(DaliCommon),
    /// "Reset in Werkseinstellungen" (type 5), then the name is sent again.
    FactoryReset { name: Option<(u8, String)> },
    /// "DALI-Eingänge zurücksetzen" (Comfort).
    ResetDaliInputs,
    /// Zones -> broadcast (SCS::DaliChangeToBroadcast).
    ChangeToBroadcast { llm: bool },
    /// Daylight one-time calibration request.
    Calibrate,
    /// Lux at the desk with lights off / on for one zone.
    DeskLux { zone: u8, off: u16, on: u16 },
    /// Store a light scene: (short address, DALI level; 255 = not in scene).
    SetScene { scene: u8, levels: Vec<(u8, u8)> },
    /// Wait for a button press with the loop-back on (BLE or DALI-2).
    Learn { dali: bool, secs: u64 },
    /// DALI-2 rotary: index, short address (255 = free), zones.
    Rotary { idx: u8, sa: u8, cfg: u8 },
    /// Read the 8-hour HVAC test progress.
    Hvac8Progress,
    /// Set the detector clock (local time).
    SetTime,
}

#[derive(Clone, Debug)]
pub enum FlowMsg {
    Progress { op: String, text: String, frac: f32 },
    Done { op: String, result: Result<SensorData, String> },
}

fn ack(r: &[u8], what: &str) -> Result<(), String> {
    match r.first() {
        Some(0) => Ok(()),
        Some(&s) => Err(format!("{what}: {}", dali_status_text(s))),
        None => Err(trf!("{what}: keine Antwort", "{what}: no reply")),
    }
}

async fn get<P: Port>(p: &mut P, ty: u16, reply: u16) -> Result<Vec<u8>, String> {
    p.request(ty, &[], Some(reply), 2000, 3).await
}

/// Run a job. `progress(text, 0..1)` reports what is happening.
pub async fn run<P: Port>(p: &mut P, flow: Flow, mut d: SensorData, progress: &dyn Fn(&str, f32)) -> Result<SensorData, String> {
    match flow {
        Flow::Load => {
            progress(tr("Melderdaten lesen…", "Reading detector data…"), 0.05);
            if let Ok(r) = p.request(538, &[], Some(539), 1000, 3).await {
                d.hw = r;
            }
            if let Ok(r) = get(p, 315, 316).await {
                d.parse_error(&r);
            }
            if let Ok(r) = get(p, 265, 266).await {
                if r.len() >= PROFILE_LEN {
                    d.profile = r;
                }
            }
            progress(tr("Einstellungen lesen…", "Reading settings…"), 0.25);
            let uc = get(p, 267, 268).await?;
            if uc.len() >= UC_LEN {
                d.uc = uc[..UC_LEN].to_vec();
            }
            let master = matches!(d.sensor_type(), 1 | 3 | 6);
            if master {
                if let Ok(r) = get(p, 275, 276).await {
                    d.wired = r;
                }
            }
            if d.bit(UC_FUNC1, F1_BLE_PB) {
                if let Ok(r) = get(p, 289, 290).await {
                    d.ble = r;
                }
            }
            if d.is_dali_master() {
                progress(tr("DALI-Daten lesen…", "Reading DALI data…"), 0.45);
                if d.zones_mode() {
                    if let Ok(r) = get(p, 1039, 1055).await {
                        d.count_102 = *r.get(2).unwrap_or(&0);
                    }
                }
                if let Ok(r) = p.request(1088, &[], Some(1089), 3000, 3).await {
                    d.parse_zone_counts(&r);
                }
                if let Ok(r) = get(p, 1040, 1056).await {
                    d.parse_common(&r);
                }
                if d.kind == crate::detector::Kind::DaliComfort {
                    if let Ok(r) = get(p, 1078, 1080).await {
                        d.cutoff_sa = *r.get(1).unwrap_or(&255);
                    }
                    if let Ok(r) = get(p, 1079, 1081).await {
                        d.hvac_sa = *r.get(1).unwrap_or(&255);
                    }
                    if let Ok(r) = p.request(1047, &[], Some(1076), 3000, 3).await {
                        d.count_103 = (*r.get(2).unwrap_or(&0), *r.get(3).unwrap_or(&0), *r.get(4).unwrap_or(&0));
                    }
                    if let Ok(r) = get(p, 319, 320).await {
                        d.dali_pb = r;
                    }
                    if d.fw_at_least(234) {
                        for k in 0..4u8 {
                            if let Ok(r) = p.request(1349, &[k], Some(1350), 2000, 3).await {
                                d.rotaries[k as usize] = (*r.get(1).unwrap_or(&255), *r.get(2).unwrap_or(&0));
                            }
                        }
                    }
                    progress(tr("Tunable White lesen…", "Reading Tunable White…"), 0.7);
                    if let Ok(r) = p.request(341, &[0], Some(342), 2000, 3).await {
                        d.parse_tw_list(&r);
                    }
                    let mut q = vec![0u8, 1];
                    q.extend_from_slice(&[0; 16]);
                    if let Ok(r) = p.request(343, &q, Some(344), 2000, 3).await {
                        d.parse_tw_presets(&r);
                    }
                    let mut w = d.wl_payload();
                    w[0] = 0;
                    if let Ok(r) = p.request(552, &w, Some(553), 2000, 3).await {
                        d.parse_wl(&r);
                    }
                }
                progress(tr("Leuchten abfragen…", "Querying luminaires…"), 0.8);
                d = bus_scan(p, d, progress).await;
            }
            progress(tr("Fertig", "Done"), 1.0);
            Ok(d)
        }
        Flow::Upload(blocks) => {
            upload(p, &mut d, &blocks).await?;
            Ok(d)
        }
        Flow::Send { ty, payload, reply } => {
            let r = p.request(ty, &payload, reply, 2000, 3).await?;
            if reply.is_some() {
                ack(&r, &trf!("Telegramm {ty}", "Telegram {ty}"))?;
            }
            Ok(d)
        }
        Flow::SendAll(list) => {
            for (ty, payload, reply) in list {
                let r = p.request(ty, &payload, reply, 2000, 3).await?;
                if reply.is_some() {
                    ack(&r, &trf!("Telegramm {ty}", "Telegram {ty}"))?;
                }
            }
            Ok(d)
        }
        Flow::Commission { search } => {
            if search <= 2 {
                // SaveZonesInfoAndDisableDaylightControl: fixed level while assigning
                if d.backup.is_empty() {
                    let zones: Vec<usize> = if d.zones_mode() { d.used_zones() } else { vec![1] };
                    for z in zones.iter().copied().chain(std::iter::once(1)).collect::<std::collections::BTreeSet<_>>() {
                        d.backup.push((z, d.z16(z, Z_SETPOINT), d.z8(z, Z_TURNON_LVL)));
                        d.set_z16(z, Z_SETPOINT, NO_LUX);
                        d.set_z8(z, Z_TURNON_LVL, 10);
                    }
                    progress(tr("Tageslichtsteuerung während der Zuweisung aus…", "Daylight control off during assignment…"), 0.05);
                    upload(p, &mut d, &[Block::UserConfig]).await?;
                    sleep(5000).await;
                }
            }
            progress(if search <= 2 { tr("Leuchten am DALI-Bus suchen…", "Searching for luminaires on the DALI bus…") } else { tr("DALI-2-Eingabegeräte suchen…", "Searching for DALI-2 input devices…") }, 0.15);
            loop {
                let r = p.request(1024, &[search], Some(1058), 2000, 3).await?;
                match r.first() {
                    Some(0) | Some(3) => break,
                    Some(11) => sleep(2000).await,
                    Some(&s) => return Err(trf!("Suche nicht gestartet: {}", "Search not started: {}", dali_status_text(s))),
                    None => return Err(tr("Suche nicht gestartet.", "Search not started.").into()),
                }
            }
            // wait for the end of the search (up to 300 s)
            let start = std::time::Instant::now();
            let found = loop {
                let el = start.elapsed().as_secs_f32();
                progress(&trf!("Suche läuft… {} s", "Searching… {} s", el as u32), 0.15 + 0.6 * (el / 60.0).min(1.0));
                match p.note(&[1057], 2000).await {
                    Some((_, r)) => match r.first() {
                        Some(3) | Some(5) | Some(6) | Some(7) | Some(8) => break *r.get(1).unwrap_or(&0),
                        Some(4) => return Err(tr("Die Inbetriebnahme ist fehlgeschlagen. Bitte die Verdrahtung prüfen und erneut versuchen.", "Commissioning failed. Check the wiring and try again.").into()),
                        _ => {}
                    },
                    None if el > 300.0 => return Err(tr("Zeitüberschreitung bei der Suche.", "Timeout during the search.").into()),
                    None => {}
                }
            };
            if search <= 2 {
                d.count_102 = found;
                progress(&trf!("{found} Leuchten gefunden, Geräte abfragen…", "{found} luminaires found, querying devices…"), 0.8);
                d = bus_scan(p, d, progress).await;
            } else {
                if let Ok(r) = p.request(1047, &[], Some(1076), 3000, 3).await {
                    d.count_103 = (*r.get(2).unwrap_or(&0), *r.get(3).unwrap_or(&0), *r.get(4).unwrap_or(&0));
                }
                d.inputs.clear();
                for sa in 0..64u8 {
                    if d.inputs.len() >= d.count_103.0 as usize {
                        break;
                    }
                    if let Ok(r) = get_sa(p, 1048, 1077, sa).await {
                        if r.first() == Some(&0) && r.iter().skip(1).any(|&x| x != 255) {
                            d.inputs.push((sa, r[1..].iter().copied().filter(|&x| x != 255).collect()));
                        }
                    }
                }
                if let Ok(r) = get(p, 319, 320).await {
                    d.dali_pb = r;
                }
            }
            progress(tr("Fertig", "Done"), 1.0);
            Ok(d)
        }
        Flow::BusScan => Ok(bus_scan(p, d, progress).await),
        Flow::Assign(list) => {
            let n = list.len().max(1);
            for (k, (sa, zone, muz)) in list.into_iter().enumerate() {
                progress(&trf!("Leuchte A{sa} → Zone {zone}", "Luminaire A{sa} → zone {zone}"), k as f32 / n as f32);
                let r = p.request(1026, &[sa, zone.saturating_sub(1), muz as u8], Some(1060), 2000, 3).await?;
                ack(&r, &trf!("Zuweisung A{sa}", "Assignment A{sa}"))?;
                // wait for ZONE_ASSIGN_OK (10)
                let mut ok = false;
                for _ in 0..10 {
                    match p.note(&[1057], 1000).await {
                        Some((_, r)) if r.first() == Some(&10) => {
                            ok = true;
                            break;
                        }
                        Some((_, r)) if r.first() == Some(&9) => return Err(trf!("Zuweisung von A{sa} fehlgeschlagen.", "Assignment of A{sa} failed.")),
                        _ => {}
                    }
                }
                if !ok {
                    return Err(trf!("Keine Bestätigung für A{sa}.", "No confirmation for A{sa}."));
                }
                if let Some(dev) = d.devices.iter_mut().find(|x| x.sa == sa) {
                    dev.zone = Some(zone);
                    dev.muz = muz;
                }
            }
            if let Ok(r) = p.request(1088, &[], Some(1089), 3000, 3).await {
                d.parse_zone_counts(&r);
            } else {
                d.recount_zones();
            }
            progress(tr("Fertig", "Done"), 1.0);
            Ok(d)
        }
        Flow::ExtRelay { hvac, sa } => {
            let r = p.request(if hvac { 1028 } else { 1027 }, &[sa], Some(if hvac { 1062 } else { 1061 }), 2000, 3).await?;
            ack(&r, tr("Relais", "Relay"))?;
            if hvac {
                d.hvac_sa = sa;
                d.zones.ext_hvac = sa;
            } else {
                d.cutoff_sa = sa;
                d.zones.ext_standby = sa;
            }
            Ok(d)
        }
        Flow::DaliCommon(c) => {
            let o = d.common;
            let sets: [(bool, u16, Vec<u8>, &str); 6] = [
                (c.max != o.max, 1041, vec![c.max], tr("Maximale Lichtstärke", "Maximum light level")),
                (c.min != o.min, 1042, vec![c.min], tr("Minimale Lichtstärke", "Minimum light level")),
                (c.power_on != o.power_on, 1043, vec![c.power_on], tr("Einschaltlichtstärke", "Power-on light level")),
                (c.sys_fail != o.sys_fail, 1044, vec![c.sys_fail], tr("Lichtstärke bei Systemfehler", "Light level on system failure")),
                (c.fade_time != o.fade_time || c.ext_fade != o.ext_fade, 1045, vec![c.fade_time, c.ext_fade], tr("Überblendzeit", "Fade time")),
                (c.fade_rate != o.fade_rate, 1046, vec![c.fade_rate], tr("Überblendrate", "Fade rate")),
            ];
            // raising the minimum above the old maximum: write the maximum first
            for (k, (changed, ty, payload, what)) in sets.iter().enumerate() {
                if !changed {
                    continue;
                }
                progress(what, k as f32 / 6.0);
                let r = p.request(*ty, payload, Some(ty + 29), 2000, 3).await?;
                ack(&r, what)?;
            }
            if let Ok(r) = get(p, 1040, 1056).await {
                d.parse_common(&r);
            } else {
                d.common = c;
            }
            Ok(d)
        }
        Flow::FactoryReset { name } => {
            progress(tr("Auf Werkseinstellungen zurücksetzen…", "Resetting to factory settings…"), 0.1);
            let r = p.request(261, &[5], Some(262), 2000, 3).await?;
            ack(&r, tr("Werkseinstellungen", "Factory settings"))?;
            sleep(1500).await;
            if let Some((short_id, n)) = name {
                let _ = p.request(563, &crate::niko::name_payload(short_id, &n), Some(564), 2000, 3).await;
            }
            progress(tr("Melderdaten neu lesen…", "Re-reading detector data…"), 0.5);
            Box::pin(run(p, Flow::Load, d, progress)).await
        }
        Flow::ResetDaliInputs => {
            d.dali_pb = empty_dali_pb();
            let pb = d.dali_pb.clone();
            p.request(317, &pb, Some(318), 2000, 3).await?;
            let mut types = vec![6u8];
            if d.fw_at_least(234) {
                types.push(21);
            }
            types.extend_from_slice(&[9, 10]);
            for (k, t) in types.iter().enumerate() {
                progress(&trf!("DALI-Eingänge löschen ({}/{})", "Clearing DALI inputs ({}/{})", k + 1, types.len()), k as f32 / (types.len() + 2) as f32);
                p.request(261, &[*t], Some(262), 2000, 3).await?;
                sleep(5000).await;
            }
            d.rotaries = [(255, 0); 4];
            d.inputs.clear();
            Box::pin(run(p, Flow::Commission { search: 3 }, d, progress)).await
        }
        Flow::ChangeToBroadcast { llm } => {
            d.set_zones_configuration(false, llm);
            d.rotaries = [(255, 0); 4];
            let mut types = vec![2u8, 3, 9, 10, 11, 12];
            if d.kind == crate::detector::Kind::DaliComfort {
                types.push(13);
            }
            if d.fw_at_least(234) {
                types.push(21);
            }
            for (k, t) in types.iter().enumerate() {
                progress(tr("Zonen löschen…", "Clearing zones…"), k as f32 / types.len() as f32);
                p.request(261, &[*t], Some(262), 2000, 3).await?;
            }
            upload(p, &mut d, &[Block::UserConfig]).await?;
            if let Ok(r) = p.request(1088, &[], Some(1089), 3000, 3).await {
                d.parse_zone_counts(&r);
            }
            for dev in &mut d.devices {
                dev.zone = None;
                dev.muz = false;
            }
            if let Ok(r) = get(p, 275, 276).await {
                d.wired = r;
            }
            if let Ok(r) = get(p, 289, 290).await {
                d.ble = r;
            }
            Ok(d)
        }
        Flow::Calibrate => {
            let r = get(p, 322, 323).await?;
            if r.first() == Some(&1) {
                d.calib_pending = true;
                return Err(tr("Die Kalibrierung erfolgt bereits.", "Calibration is already running.").into());
            }
            p.request(321, &[1], None, 2000, 1).await?;
            d.calib_pending = true;
            Ok(d)
        }
        Flow::DeskLux { zone, off, on } => {
            let z0 = zone.saturating_sub(1);
            progress(tr("Alle Leuchten aus…", "All luminaires off…"), 0.1);
            p.request(1030, &[10, 0, 0], Some(1064), 2000, 3).await?;
            let mut q = vec![z0];
            q.extend_from_slice(&off.to_le_bytes());
            let r = p.request(327, &q, Some(335), 10_000, 1).await?;
            ack(&r, tr("Tageslicht am Arbeitsplatz", "Daylight at the desk"))?;
            d.set_z16(zone as usize, Z_DAYLIGHT, off);
            progress(tr("Alle Leuchten ein…", "All luminaires on…"), 0.5);
            p.request(1030, &[10, 1, 0], Some(1064), 2000, 3).await?;
            let mut q = vec![z0];
            q.extend_from_slice(&on.to_le_bytes());
            let r = p.request(330, &q, Some(331), 2000, 3).await?;
            if r.first() == Some(&z0) && r.len() >= 7 {
                d.set_z16(zone as usize, Z_DAYLIGHT, u16::from_le_bytes([r[3], r[4]]));
                d.set_z16(zone as usize, Z_DESK_MAX, u16::from_le_bytes([r[5], r[6]]));
            }
            upload(p, &mut d, &[Block::UserConfig]).await?;
            Ok(d)
        }
        Flow::SetScene { scene, levels } => {
            let n = levels.len().max(1);
            for (k, (sa, lvl)) in levels.into_iter().enumerate() {
                progress(&trf!("Lichtszene {}: A{sa}", "Light scene {}: A{sa}", scene + 1), k as f32 / n as f32);
                let r = p.request(1035, &[sa, scene, lvl], Some(1069), 2000, 3).await?;
                ack(&r, &trf!("Szene A{sa}", "Scene A{sa}"))?;
                if let Some(dev) = d.devices.iter_mut().find(|x| x.sa == sa) {
                    if (scene as usize) < 16 {
                        dev.scenes[scene as usize] = lvl;
                    }
                }
            }
            Ok(d)
        }
        Flow::Learn { dali, secs } => {
            let (on, ev) = if dali { (347u16, 349u16) } else { (338, 340) };
            p.request(on, &[1], Some(on + 1), 2000, 3).await?;
            d.learned = None;
            let start = std::time::Instant::now();
            while start.elapsed().as_secs() < secs {
                progress(tr("Drücke jetzt den Taster…", "Press the button now…"), start.elapsed().as_secs_f32() / secs as f32);
                if let Some((_, r)) = p.note(&[ev], 1000).await {
                    if dali && r.len() >= 2 {
                        d.learned = Some((vec![r[0]], r[1]));
                        break;
                    }
                    if !dali && r.len() >= 7 {
                        let input = (0..4u8).find(|k| r[6] & (1 << k) != 0).unwrap_or(0);
                        d.learned = Some((r[3..6].to_vec(), input));
                        break;
                    }
                }
            }
            let _ = p.request(on, &[0], Some(on + 1), 2000, 3).await;
            if d.learned.is_none() {
                return Err(tr("Kein Tastendruck erkannt.", "No button press detected.").into());
            }
            Ok(d)
        }
        Flow::Rotary { idx, sa, cfg } => {
            let r = p.request(1347, &[idx, sa, cfg], Some(1348), 2000, 3).await?;
            ack(&r, tr("Drehregler", "Rotary dial"))?;
            d.rotaries[(idx as usize).min(3)] = (sa, cfg);
            Ok(d)
        }
        Flow::Hvac8Progress => {
            let r = get(p, 550, 551).await?;
            d.hvac8_hours = 8u8.saturating_sub(*r.first().unwrap_or(&8));
            Ok(d)
        }
        Flow::SetTime => {
            let now = chrono::Local::now();
            let secs = (now.timestamp() + now.offset().local_minus_utc() as i64) as u64;
            let mut q = vec![1u8];
            q.extend_from_slice(&secs.to_le_bytes());
            p.request(336, &q, Some(337), 2000, 3).await?;
            Ok(d)
        }
    }
}

async fn get_sa<P: Port>(p: &mut P, ty: u16, reply: u16, sa: u8) -> Result<Vec<u8>, String> {
    p.request(ty, &[sa], Some(reply), 2000, 2).await
}

/// UploadDataToDevice: requested blocks in the original's order.
async fn upload<P: Port>(p: &mut P, d: &mut SensorData, blocks: &[Block]) -> Result<(), String> {
    let order = [Block::Wired, Block::Ble, Block::Profile, Block::UserConfig, Block::DaliPb, Block::TwList, Block::TwPreset, Block::WirelessLink];
    for b in order.iter().filter(|b| blocks.contains(b)) {
        match b {
            Block::Wired => ack(&p.request(273, &d.wired, Some(274), 2000, 3).await?, tr("Taster", "Button"))?,
            Block::Ble => ack(&p.request(281, &d.ble, Some(288), 2000, 3).await?, tr("Bluetooth-Taster", "Bluetooth button"))?,
            Block::Profile => {
                let sw = d.profile.get(5..PROFILE_LEN).unwrap_or(&[]).to_vec();
                p.request(311, &sw, Some(312), 2000, 3).await?;
            }
            Block::UserConfig => {
                d.uc[UC_CONFIGSTATE] = 255;
                let uc = d.uc.clone();
                crate::detble::check_set(&p.request(269, &uc, Some(270), 2000, 3).await?)?;
            }
            Block::DaliPb => ack(&p.request(317, &d.dali_pb, Some(318), 2000, 3).await?, tr("DALI-2-Taster", "DALI-2 button"))?,
            Block::TwList => {
                let r = p.request(341, &d.tw_list_payload(), Some(342), 2000, 3).await?;
                if r.get(1).copied().unwrap_or(0) != 0 {
                    return Err(tr("Der Melder lehnt die HCL-Kurve ab.", "The detector rejects the HCL curve.").into());
                }
            }
            Block::TwPreset => {
                p.request(343, &d.tw_preset_payload(), Some(344), 2000, 3).await?;
            }
            Block::WirelessLink => {
                p.request(552, &d.wl_payload(), Some(553), 2000, 3).await?;
            }
        }
    }
    Ok(())
}

/// Query every control gear: type (1036), groups (1037) and scenes (1038).
async fn bus_scan<P: Port>(p: &mut P, mut d: SensorData, progress: &dyn Fn(&str, f32)) -> SensorData {
    let want = d.count_102.max(d.devices.len() as u8) as usize;
    if want == 0 {
        return d;
    }
    let mut found = Vec::new();
    for sa in 0..64u8 {
        if found.len() >= want {
            break;
        }
        progress(&trf!("Abfrage des DALI-Busses: A{sa}", "Querying the DALI bus: A{sa}"), 0.8 + 0.2 * found.len() as f32 / want as f32);
        let Ok(t) = get_sa(p, 1036, 1052, sa).await else { continue };
        let dtype = *t.get(1).unwrap_or(&9);
        if t.first() != Some(&0) || dtype == 9 {
            continue;
        }
        let groups = get_sa(p, 1037, 1053, sa).await.ok().filter(|r| r.len() >= 3).map(|r| u16::from_le_bytes([r[1], r[2]])).unwrap_or(0);
        let (zone, muz) = zone_of_groups(groups);
        let mut scenes = [255u8; 16];
        if let Ok(r) = get_sa(p, 1038, 1054, sa).await {
            for (k, v) in r.iter().skip(1).take(16).enumerate() {
                scenes[k] = *v;
            }
        }
        found.push(BusDevice { sa, zone, muz, dtype, dtype1: *t.get(2).unwrap_or(&255), scenes });
    }
    d.devices = found;
    d.recount_zones();
    d
}

/// SCS::DaliGetDeviceAssignedZone: zone n = group n-1 plus MultiDLC n-1;
/// 256 + group bit = in the multizone.
pub fn zone_of_groups(g: u16) -> (Option<u8>, bool) {
    match g {
        17 => (Some(1), false),
        34 => (Some(2), false),
        68 => (Some(3), false),
        136 => (Some(4), false),
        257 => (Some(1), true),
        258 => (Some(2), true),
        260 => (Some(3), true),
        264 => (Some(4), true),
        _ => (None, false),
    }
}

// ------------------------------------------------------------------ demo ----

/// The demo detector as a Port (answers after a short, realistic delay).
pub struct DemoPort(pub Arc<Mutex<DemoSensor>>);

impl Port for DemoPort {
    async fn request(&mut self, ty: u16, payload: &[u8], reply: Option<u16>, _ms: u64, _tries: u32) -> Result<Vec<u8>, String> {
        sleep(if reply.is_some() { 90 } else { 40 }).await;
        let r = self.0.lock().map_err(|_| tr("Demo-Melder gesperrt", "Demo detector locked").to_string())?.handle(ty, payload)?;
        Ok(if reply.is_some() { r } else { Vec::new() })
    }
    async fn note(&mut self, types: &[u16], ms: u64) -> Option<(u16, Vec<u8>)> {
        let end = std::time::Instant::now() + Duration::from_millis(ms);
        loop {
            if let Some(n) = self.0.lock().ok()?.take_note(types) {
                return Some(n);
            }
            if std::time::Instant::now() >= end {
                return None;
            }
            sleep(100).await;
        }
    }
}

/// Run a demo job on its own thread; messages go to `tx`.
pub fn spawn_demo(sim: Arc<Mutex<DemoSensor>>, op: String, flow: Flow, data: SensorData, tx: std::sync::mpsc::Sender<FlowMsg>, ctx: eframe::egui::Context) {
    std::thread::spawn(move || {
        let rt = match tokio::runtime::Builder::new_current_thread().enable_time().build() {
            Ok(rt) => rt,
            Err(e) => {
                let _ = tx.send(FlowMsg::Done { op, result: Err(e.to_string()) });
                return;
            }
        };
        let tx2 = tx.clone();
        let ctx2 = ctx.clone();
        let op2 = op.clone();
        let prog = move |t: &str, f: f32| {
            let _ = tx2.send(FlowMsg::Progress { op: op2.clone(), text: t.to_string(), frac: f });
            ctx2.request_repaint();
        };
        let mut port = DemoPort(sim);
        let result = rt.block_on(run(&mut port, flow, data, &prog));
        let _ = tx.send(FlowMsg::Done { op, result });
        ctx.request_repaint();
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detector::Kind;

    fn demo(kind: Kind) -> (DemoPort, SensorData) {
        let d = demo_data(kind, 1, 234, true);
        (DemoPort(Arc::new(Mutex::new(DemoSensor::new(d.clone())))), d)
    }

    #[test]
    fn groups() {
        assert_eq!(zone_of_groups(34), (Some(2), false));
        assert_eq!(zone_of_groups(260), (Some(3), true));
        assert_eq!(zone_of_groups(5), (None, false));
    }

    #[test]
    fn demo_jobs() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
        let (mut p, d) = demo(Kind::DaliStandard);
        let d = rt.block_on(run(&mut p, Flow::Load, d, &|_, _| {})).unwrap();
        assert_eq!(d.devices.len(), 6);
        assert_eq!(d.zones.in_zone[..2], [3, 3]);
        let d = rt.block_on(run(&mut p, Flow::Assign(vec![(0, 2, false)]), d, &|_, _| {})).unwrap();
        assert_eq!(d.zones.in_zone[..2], [2, 4]);
        let mut c = d.common;
        c.max = 200;
        let d = rt.block_on(run(&mut p, Flow::DaliCommon(c), d, &|_, _| {})).unwrap();
        assert_eq!(d.common.max, 200);
    }
}
