// Bluetooth protocol of the Niko detectors (Niko.BleLibrary), see
// MECHANICS.md "Bluetooth detectors": advertisement, telegram framing with its
// header CRC, firmware version text and the 160-byte user configuration.

#![allow(dead_code)]

use crate::detector::{Channel, Config, Kind};

pub const T_JUMP_TO_BOOT: u16 = 1;
pub const T_ACTOR_BOOT_PACKET: u16 = 20;
pub const T_ACTOR_BOOT_STATE: u16 = 23;
pub const T_LOGIN: u16 = 16;
pub const T_FACTORY_RESET: u16 = 261;
pub const T_GET_PROFILE: u16 = 265;
pub const T_GET_USER_CONFIG: u16 = 267;
pub const T_SET_USER_CONFIG: u16 = 269;
pub const T_LED_PING: u16 = 277;
pub const T_SW_VERSION: u16 = 297;
pub const T_ACTOR_VERSION: u16 = 299;
pub const T_CHECK_PIN: u16 = 305;
pub const T_SET_PIN: u16 = 307;
pub const T_CLEAR_PIN: u16 = 309;
pub const T_ERROR_STATE: u16 = 315;
pub const T_HW_REVISION: u16 = 538;
pub const T_SET_NAME: u16 = 563;
pub const T_RESTART: u16 = 1555;

/// LoginModel: constant login value.
pub const LOGIN_VALUE: u16 = 285;
/// BleClient: 2000 ms per attempt, 3 attempts, 150 ms between attempts.
pub const TIMEOUT_MS: u64 = 2000;
pub const RETRIES: u32 = 3;
pub const RETRY_DELAY_MS: u64 = 150;
/// BleClient: connect timeout.
pub const CONNECT_TIMEOUT_MS: u64 = 10_000;
pub const USER_CONFIG_LEN: usize = 160;
/// Detector name: 14 bytes ISO-8859-1 on the device.
pub const NAME_BYTES: usize = 14;

/// Header CRC (BlePacketExtensions::ComputeCrc): CCITT byte steps, start 0x8005,
/// over header bytes 0..5 only.
pub fn crc(bytes: &[u8]) -> u16 {
    let mut c: u16 = 0x8005;
    for &b in bytes {
        let mut x = ((c >> 8) as u8) ^ b;
        x ^= x >> 4;
        c = (c << 8) ^ ((x as u16) << 12) ^ ((x as u16) << 5) ^ (x as u16);
    }
    c
}

/// `01 | type LE16 | total length LE16 | CRC LE16 | payload`
pub fn telegram(ty: u16, payload: &[u8]) -> Vec<u8> {
    let mut t = vec![0x01];
    t.extend_from_slice(&ty.to_le_bytes());
    t.extend_from_slice(&((7 + payload.len()) as u16).to_le_bytes());
    let c = crc(&t);
    t.extend_from_slice(&c.to_le_bytes());
    t.extend_from_slice(payload);
    t
}

/// Payload of a reply of the expected type (NikoBleDevice::isBleResponseValid
/// plus Header.CrcValid), or None.
pub fn reply_payload(raw: &[u8], expect: u16) -> Option<Vec<u8>> {
    if raw.len() < 7 || raw[0] != 1 {
        return None;
    }
    let ty = u16::from_le_bytes([raw[1], raw[2]]);
    let len = u16::from_le_bytes([raw[3], raw[4]]) as usize;
    if ty != expect || len != raw.len() || crc(&raw[..5]) != u16::from_le_bytes([raw[5], raw[6]]) {
        return None;
    }
    Some(raw[7..].to_vec())
}

/// Any valid telegram: (type, payload).
pub fn parse_any(raw: &[u8]) -> Option<(u16, Vec<u8>)> {
    if raw.len() < 7 || raw[0] != 1 {
        return None;
    }
    let ty = u16::from_le_bytes([raw[1], raw[2]]);
    reply_payload(raw, ty).map(|p| (ty, p))
}

/// Telegrams the detector sends on its own (DALI status, async restore
/// result, BLE / DALI push-button loop-back events).
pub const UNSOLICITED: [u16; 4] = [1057, 1087, 340, 349];

// --------------------------------------------------------- advertisement ----

#[derive(Clone, Debug, PartialEq)]
pub struct Advert {
    pub mac: String,
    pub short_id: u8,
    pub article: String,
    pub name: String,
    pub network_id: u8,
    pub locked: bool,
    pub boot: bool,
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// BleDeviceExtensions::GetAdvertisementData on one manufacturer record as
/// btleplug gives it (company ID already removed, so offsets are relative to
/// the `10 B9 F7` hit). Format B: MAC(6) ShortId name(14) NetworkId Locked.
/// Format A (older): ASCII article "353-xxxxxx" in the record.
pub fn parse_advert(data: &[u8]) -> Option<Advert> {
    // Format A has the article right after the 6-byte MAC. A "353-" further on
    // lies in the name of format B (e.g. a detector renamed "353-652_02.38")
    // and must not be read as an article.
    let mac_at = find(data, &[0x10, 0xB9, 0xF7]);
    let art_at = find(data, b"353-").filter(|&j| match mac_at {
        Some(i) => j == i + 6,
        None => true,
    });
    if let Some(j) = art_at {
        let art: String = data.get(j..j + 10)?.iter().map(|&b| b as char).collect();
        if !art[4..].chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let mac = data.get(j.checked_sub(6)?..j).map(fmt_mac).unwrap_or_default();
        return Some(Advert { mac, short_id: 0, article: art, name: String::new(), network_id: *data.get(j + 15).unwrap_or(&0), locked: data.get(j + 16) == Some(&1), boot: false });
    }
    let i = mac_at?;
    if data.len() < i + 23 {
        return None;
    }
    let name: String = data[i + 7..i + 21].iter().take_while(|&&b| b != 0).map(|&b| b as char).collect();
    Some(Advert { mac: fmt_mac(&data[i..i + 6]), short_id: data[i + 6], article: String::new(), name, network_id: data[i + 21], locked: data[i + 22] == 1, boot: false })
}

pub fn fmt_mac(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(":")
}

/// Everything known about a scanned device. Bootloader mode is advertised as
/// the name "Niko Boot".
pub fn advert_of(name: &str, manufacturer: &[(u16, Vec<u8>)]) -> Option<Advert> {
    if name == "Niko Boot" {
        return Some(Advert { mac: String::new(), short_id: 0, article: String::new(), name: name.into(), network_id: 0, locked: false, boot: true });
    }
    // Plugin.BLE only parses records of at least 26 bytes including the
    // 2-byte company ID, so 24 here
    manufacturer.iter().filter(|(_, d)| d.len() >= 24).find_map(|(_, d)| parse_advert(d))
}

// --------------------------------------------------------------- versions ----

/// FirmwareVersionService: split on spaces, word 1 = application, word 3 =
/// bootloader, dots removed ("App: 02.18 Boot: 6.02 BLE: …" -> 0218, 602).
pub fn parse_versions(text: &str) -> (String, String) {
    let t: Vec<&str> = text.trim_matches(char::from(0)).split(' ').collect();
    let app = if t.len() > 2 { t[1].replace('.', "") } else { String::new() };
    let boot = if t.len() > 4 { t[3].replace('.', "") } else { String::new() };
    (app, boot)
}

/// Actor version: word 1 of the actor text; a 1-character text means no actor.
pub fn parse_actor_version(text: &str) -> String {
    let s = text.trim_matches(char::from(0));
    if s.chars().count() <= 1 {
        return String::new();
    }
    parse_versions(s).0
}

/// IsCloudVersionHigher, compared by number (a leading letter marks a test
/// build and is ignored).
pub fn is_newer(cloud: &str, device: &str) -> bool {
    let n = |s: &str| s.trim_start_matches(|c: char| c.is_ascii_alphabetic()).parse::<u32>().ok();
    match (n(cloud), n(device)) {
        (Some(c), Some(d)) => c > d,
        (Some(_), None) => !cloud.is_empty() && device.is_empty(),
        _ => false,
    }
}

/// Display "0218" as "02.18".
pub fn show_version(v: &str) -> String {
    if v.len() == 4 && v.chars().all(|c| c.is_ascii_digit()) { format!("{}.{}", &v[..2], &v[2..]) } else { v.to_string() }
}

// ------------------------------------------------------------ user config ----

const ZONE: usize = 25;
const ZONE_LEN: usize = 27;
fn u16_at(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}
fn set_u16(b: &mut [u8], o: usize, v: u16) {
    b[o..o + 2].copy_from_slice(&v.to_le_bytes());
}
fn zone(n: usize) -> usize {
    ZONE + ZONE_LEN * n
}

/// Zone flags (CFG_ZONE_COMMON_FUNC1).
pub const Z_OVEREXP: u8 = 2;
pub const Z_AUTO_ON: u8 = 64;
/// System flags (CFG_SYSTEM_COMMON_FUNC1).
pub const S_WALKTEST: u8 = 4;
/// Zone type HVAC.
pub const ZT_HVAC: u8 = 4;

/// Fill the editable fields of `cfg` from a 160-byte UserConfig block.
pub fn config_from_bytes(b: &[u8], kind: Kind, channels: u8, cfg: &mut Config) {
    if b.len() < USER_CONFIG_LEN {
        return;
    }
    cfg.sens = [b[8].min(4), b[9].min(4), b[10].min(4)];
    cfg.sens_all = cfg.sens[0] == cfg.sens[1] && cfg.sens[1] == cfg.sens[2];
    let n = if kind == Kind::Master230 { channels.max(1) as usize } else { 1 };
    cfg.channels = (0..n)
        .map(|c| {
            let z = zone(c);
            Channel {
                off_delay: u16_at(b, z + 3) as u32,
                lux: u16_at(b, z + 19) as u32,
                off_above_lux: b[z] & Z_OVEREXP != 0,
                manual_on: b[z] & Z_AUTO_ON == 0,
                hvac: b[z + 13] == ZT_HVAC,
                hvac_on_delay: u16_at(b, 19) as u32,
                hvac_off_delay: u16_at(b, 21) as u32,
            }
        })
        .collect();
    cfg.presence_level = b[zone(0) + 23];
    cfg.absence_level = b[zone(0) + 24];
    cfg.orientation_level = b[zone(0) + 25];
    cfg.standby_delay = u16_at(b, 23) as u32;
}

/// Write the editable fields back into a copy of the block read from the
/// detector; every other byte stays as the detector sent it.
pub fn config_to_bytes(base: &[u8], kind: Kind, cfg: &Config) -> Vec<u8> {
    let mut b = base.to_vec();
    if b.len() < USER_CONFIG_LEN {
        return b;
    }
    b[8] = cfg.sens[0];
    b[9] = cfg.sens[1];
    b[10] = cfg.sens[2];
    for (c, ch) in cfg.channels.iter().enumerate().take(5) {
        let z = zone(c);
        set_u16(&mut b, z + 3, ch.off_delay as u16);
        set_u16(&mut b, z + 19, ch.lux as u16);
        b[z] = if ch.off_above_lux { b[z] | Z_OVEREXP } else { b[z] & !Z_OVEREXP };
        b[z] = if ch.manual_on { b[z] & !Z_AUTO_ON } else { b[z] | Z_AUTO_ON };
        if c == 1 {
            set_u16(&mut b, 19, ch.hvac_on_delay as u16);
            set_u16(&mut b, 21, ch.hvac_off_delay as u16);
        }
    }
    if kind.is_dali() {
        b[zone(0) + 23] = cfg.presence_level;
        b[zone(0) + 24] = cfg.absence_level;
        b[zone(0) + 25] = cfg.orientation_level;
        set_u16(&mut b, 23, cfg.standby_delay as u16);
    }
    b
}

/// SetDetectorName payload: version 1, ShortId, 14 name bytes zero-padded.
pub fn name_payload(short_id: u8, name: &str) -> Vec<u8> {
    let mut p = vec![1, short_id];
    let mut n: Vec<u8> = name.chars().map(|c| if (c as u32) < 256 { c as u8 } else { b'?' }).take(NAME_BYTES).collect();
    n.resize(NAME_BYTES, 0);
    p.extend_from_slice(&n);
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_crc_examples() {
        // worked examples from the original's framing
        assert_eq!(telegram(T_LOGIN, &LOGIN_VALUE.to_le_bytes()), vec![0x01, 0x10, 0x00, 0x09, 0x00, 0xFB, 0x95, 0x1D, 0x01]);
        assert_eq!(telegram(T_GET_PROFILE, &[]), vec![0x01, 0x09, 0x01, 0x07, 0x00, 0x14, 0x69]);
        assert_eq!(telegram(T_GET_USER_CONFIG, &[]), vec![0x01, 0x0B, 0x01, 0x07, 0x00, 0x7C, 0x84]);
        assert_eq!(telegram(T_SW_VERSION, &[]), vec![0x01, 0x29, 0x01, 0x07, 0x00, 0x5A, 0x5E]);
        assert_eq!(telegram(T_ACTOR_VERSION, &[]), vec![0x01, 0x2B, 0x01, 0x07, 0x00, 0x32, 0xB3]);
        let r = telegram(17, &[1]);
        assert_eq!(reply_payload(&r, 17), Some(vec![1]));
        assert_eq!(reply_payload(&r, 18), None);
    }

    #[test]
    fn adverts() {
        let mut d = vec![0x10, 0xB9, 0xF7, 0x0F, 0x57, 0x34, 5];
        let mut name = b"Buero 1".to_vec();
        name.resize(14, 0);
        d.extend_from_slice(&name);
        d.extend_from_slice(&[0, 1, 0]);
        let a = parse_advert(&d).unwrap();
        assert_eq!(a.mac, "10:B9:F7:0F:57:34");
        assert_eq!(a.short_id, 5);
        assert_eq!(a.name, "Buero 1");
        assert!(a.locked);
        let mut old = vec![0x10, 0xB9, 0xF7, 1, 2, 3];
        old.extend_from_slice(b"353-601221");
        old.extend_from_slice(&[0, 0, 0, 0, 0, 7, 0]);
        let a = parse_advert(&old).unwrap();
        assert_eq!(a.article, "353-601221");
        assert_eq!(a.mac, "10:B9:F7:01:02:03");
        assert_eq!(a.network_id, 7);
        // format B whose name starts like an article number (renamed after an update)
        let mut d = vec![0x10, 0xB9, 0xF7, 0x14, 0xF7, 0x60, 39];
        let mut name = b"353-652_02.38".to_vec();
        name.resize(14, 0);
        d.extend_from_slice(&name);
        d.extend_from_slice(&[0, 0, 0]);
        let a = parse_advert(&d).unwrap();
        assert_eq!(a.short_id, 39);
        assert_eq!(a.name, "353-652_02.38");
        assert_eq!(a.mac, "10:B9:F7:14:F7:60");
    }

    #[test]
    fn versions() {
        assert_eq!(parse_versions("App: 02.18 Boot: 6.02 BLE: 3.5.2.344"), ("0218".into(), "602".into()));
        assert!(is_newer("0219", "0218"));
        assert!(!is_newer("0218", "0218"));
        assert!(is_newer("0602", "601"));
        assert_eq!(parse_actor_version("A"), "");
        assert_eq!(show_version("0218"), "02.18");
    }

    #[test]
    fn config_roundtrip() {
        let mut b = vec![0u8; USER_CONFIG_LEN];
        b[8] = 3;
        b[9] = 3;
        b[10] = 3;
        b[zone(0)] = 114;
        b[zone(0) + 3..zone(0) + 5].copy_from_slice(&300u16.to_le_bytes());
        b[zone(0) + 19..zone(0) + 21].copy_from_slice(&500u16.to_le_bytes());
        let model = crate::catalog::by_short_id(5).unwrap();
        let mut c = Config::demo(&model);
        config_from_bytes(&b, Kind::Master230, 2, &mut c);
        assert_eq!(c.channels[0].off_delay, 300);
        assert_eq!(c.channels[0].lux, 500);
        assert!(c.channels[0].off_above_lux);
        assert!(!c.channels[0].manual_on);
        c.channels[0].off_delay = 600;
        c.sens = [1, 2, 3];
        let out = config_to_bytes(&b, Kind::Master230, &c);
        assert_eq!(u16_at(&out, zone(0) + 3), 600);
        assert_eq!(&out[8..11], &[1, 2, 3]);
        assert_eq!(out[zone(0)], 114);
        assert_eq!(out.len(), USER_CONFIG_LEN);
        assert_eq!(name_payload(5, "Flur").len(), 16);
    }
}
