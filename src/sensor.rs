// Everything a detector stores, in the original's byte layout
// (Niko.ServiceModule SensorData, Niko.BleLibrary payload models), with
// named accessors, payload encoders/decoders, and a demo detector that answers
// the same telegrams. Rules and sources: MECHANICS.md "Detector data".

#![allow(dead_code)]

use crate::detector::Kind;
use crate::i18n::tr;

// ------------------------------------------------------------ user config ----

pub const UC_LEN: usize = 160;
pub const UC_VERSION: usize = 0;
pub const UC_CONFIGSTATE: usize = 1;
pub const UC_NETWORK_ID: usize = 2;
pub const UC_FUNC0: usize = 3;
pub const UC_FUNC1: usize = 4;
pub const UC_DALI_FUNC2: usize = 5;
pub const UC_PIR: usize = 8; // A, B, C at 8, 9, 10
pub const UC_T_SP: usize = 11;
pub const UC_T_LP: usize = 13;
pub const UC_HVAC_ON: usize = 19;
pub const UC_HVAC_OFF: usize = 21;
pub const UC_STDBY: usize = 23;

/// CFG_SYSTEM_COMMON_FUNC0: internal relay function (a value, not bits).
pub const RELAY_NONE: u8 = 0;
pub const RELAY_STANDBY: u8 = 1;
pub const RELAY_HVAC: u8 = 2;
pub const RELAY_LIGHTING: u8 = 4;

/// CFG_SYSTEM_COMMON_FUNC1 bits.
pub const F1_RED_LED: u8 = 2;
pub const F1_WALKTEST: u8 = 4;
pub const F1_BLE_PB: u8 = 8;
pub const F1_ECO: u8 = 16;
pub const F1_WIRELESS_SLAVE: u8 = 32;
pub const F1_WIRELESS_LINK: u8 = 64;

/// CFG_SYSTEM_DALI_FUNC2 bits.
pub const D2_AUTO_ADD: u8 = 1;
pub const D2_EXT_HVAC_8H: u8 = 2;
pub const D2_BURNIN: u8 = 4;
pub const D2_ZONES: u8 = 8;
pub const D2_DYN_SETPOINT: u8 = 32;

/// Zone record (27 bytes) relative offsets.
pub const Z_FUNC1: usize = 0;
pub const Z_T_OFF: usize = 3;
pub const Z_T_PRESENCE: usize = 5;
pub const Z_T_NON_PRESENCE: usize = 7;
pub const Z_T_ORIENT: usize = 9;
pub const Z_T_ON: usize = 11;
pub const Z_TYPE: usize = 13;
pub const Z_DESK_FACTOR: usize = 15;
pub const Z_DESK_MAX: usize = 17;
pub const Z_SETPOINT: usize = 19;
pub const Z_DAYLIGHT: usize = 21;
pub const Z_PRESENCE_LVL: usize = 23;
pub const Z_NON_PRESENCE_LVL: usize = 24;
pub const Z_ORIENT_LVL: usize = 25;
pub const Z_TURNON_LVL: usize = 26;

/// CFG_ZONE_COMMON_FUNC1 bits.
pub const ZF_DLC: u8 = 1;
pub const ZF_OVEREXP: u8 = 2;
pub const ZF_8H: u8 = 4;
pub const ZF_MAN_OFF: u8 = 16;
pub const ZF_MAN_ON: u8 = 32;
pub const ZF_AUTO_ON: u8 = 64;

/// CFG_ZONE_TYPE values.
pub const ZT_NOT_USED: u8 = 0;
pub const ZT_DLZ: u8 = 1;
pub const ZT_SEZ: u8 = 2;
pub const ZT_MUZ: u8 = 3;
pub const ZT_HVAC: u8 = 4;
pub const ZT_LLM: u8 = 5;

pub const NO_LUX: u16 = 65535;
pub const INFINITE: u16 = 65535;

pub fn zone_off(n: usize) -> usize {
    25 + 27 * (n - 1)
}

// --------------------------------------------------------------- profile ----

pub const PROFILE_LEN: usize = 35;
pub const P_NUM_PB: usize = 1;
pub const P_NUM_RELAY: usize = 2;
pub const P_NUM_ZONES: usize = 3;
pub const P_NUM_PIR: usize = 4;
pub const P_FUNC1: usize = 7;
pub const P_FUNC2: usize = 8;
pub const P_FUNC3: usize = 9;
pub const P_APP7: usize = 30;
pub const P_APP11: usize = 34;
pub const PF1_WALKTEST: u8 = 128;
pub const PA7_TW: u8 = 64;

// ------------------------------------------------------------ push buttons ----

/// PushButtonSensorData: 5 bytes.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Pb {
    pub cfg: u8,
    pub f1: u8,
    pub f2: u8,
    pub p1: u8,
    pub p2: u8,
}

impl Pb {
    pub fn from(b: &[u8]) -> Pb {
        Pb { cfg: b[0], f1: b[1], f2: b[2], p1: b[3], p2: b[4] }
    }
    pub fn bytes(&self) -> [u8; 5] {
        [self.cfg, self.f1, self.f2, self.p1, self.p2]
    }
}

/// PushButtonCfgInfo bits.
pub const PB_SWITCH: u8 = 1;
pub const PB_ZONE1: u8 = 2;
pub const PB_ZONE2: u8 = 4;
pub const PB_ZONE3: u8 = 8;
pub const PB_ZONE4: u8 = 16;
pub const PB_RELAY: u8 = 32;
pub const PB_MUZ: u8 = 64;
pub const PB_ALL_ZONES: u8 = 30;

/// PushButtonFunction values.
pub const FN_NONE: u8 = 0;
pub const FN_ONLY_ON: u8 = 1;
pub const FN_ON_OFF: u8 = 2;
pub const FN_ONLY_OFF: u8 = 3;
pub const FN_TW_DIM: u8 = 5;
pub const FN_TW_WARMER: u8 = 6;
pub const FN_TW_COOLER: u8 = 7;
pub const FN_SCENE: u8 = 8;
pub const FN_FDOOR_OPEN: u8 = 9;
pub const FN_FDOOR_CLOSED: u8 = 10;
pub const FN_TW1: u8 = 11; // 11..=14
pub const FN_AUTO: u8 = 19;
pub const FN_NIGHT_ON: u8 = 24;
pub const FN_NIGHT_OFF: u8 = 25;
pub const FN_LEVEL: u8 = 27;

pub const WIRED_LEN: usize = 21;
pub const BLE_LEN: usize = 93;
pub const DALI_PB_LEN: usize = 101;

// ------------------------------------------------------------------- DALI ----

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct ZoneCounts {
    pub in_zone: [u8; 4],
    pub in_muz: u8,
    pub muz_from: u8,
    pub ext_hvac: u8,
    pub ext_standby: u8,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct DaliCommon {
    pub max: u8,
    pub min: u8,
    pub power_on: u8,
    pub sys_fail: u8,
    pub fade_time: u8,
    pub fade_rate: u8,
    pub ext_fade: u8,
}

impl Default for DaliCommon {
    fn default() -> Self {
        DaliCommon { max: 254, min: 1, power_on: 254, sys_fail: 254, fade_time: 0, fade_rate: 7, ext_fade: 0 }
    }
}

/// A luminaire / control gear on the DALI bus (SCS::GetDaliBusDevice).
#[derive(Clone, PartialEq, Debug)]
pub struct BusDevice {
    pub sa: u8,
    /// 1..=4, None = not assigned.
    pub zone: Option<u8>,
    pub muz: bool,
    pub dtype: u8,
    pub dtype1: u8,
    /// Level per scene 0..15, 255 = not in the scene.
    pub scenes: [u8; 16],
}

impl BusDevice {
    /// "A{sa} LED-Lampe" (DALI_DEVICE_TYPES).
    pub fn label(&self) -> String {
        format!("A{} {}", self.sa, dali_type_name(self.dtype))
    }
}

pub fn dali_type_name(t: u8) -> &'static str {
    match t {
        0 => tr("Leuchtstofflampe", "Fluorescent lamp"),
        1 => tr("Notbeleuchtung", "Emergency lighting"),
        2 => tr("Entladungslampe", "Discharge lamp"),
        3 => tr("Niedervolt-Halogenlampe", "Low-voltage halogen lamp"),
        4 => tr("Glühlampen-Dimmer", "Incandescent dimmer"),
        5 => tr("1–10-V-Wandler", "1–10 V converter"),
        6 => tr("LED-Lampe", "LED lamp"),
        7 => tr("Schaltrelais", "Switching relay"),
        8 => tr("Farbsteuerung (Tunable White)", "Color control (Tunable White)"),
        _ => tr("Unbekanntes Gerät", "Unknown device"),
    }
}

/// DaliStatus (synchronous result of DALI telegrams).
pub fn dali_status_text(s: u8) -> &'static str {
    match s {
        0 => "OK",
        1 => tr("Wert außerhalb des Bereichs", "Value out of range"),
        3 => tr("Inbetriebnahme läuft noch", "Commissioning is still running"),
        4 | 7 => tr("Nur in der Einschaltphase erlaubt", "Only allowed during the switch-on phase"),
        6 => tr("Kein Relais zugewiesen", "No relay assigned"),
        10 => tr("Aktuelle Lichtstärke", "Current light level"),
        11 => tr("Einstellungen werden gerade gespeichert", "Settings are being saved"),
        _ => tr("Unbekannte Antwort", "Unknown response"),
    }
}

// ------------------------------------------------------------ sensor data ----

#[derive(Clone, PartialEq, Debug)]
pub struct SensorData {
    pub kind: Kind,
    /// Application firmware as a number, e.g. 218.
    pub fw_app: u32,
    pub sw_text: String,
    pub actor: String,
    pub uc: Vec<u8>,
    pub profile: Vec<u8>,
    /// FatalErrors, Errors, YouGotMail.
    pub error: [u32; 3],
    pub hw: Vec<u8>,
    pub wired: Vec<u8>,
    pub ble: Vec<u8>,
    pub dali_pb: Vec<u8>,
    pub hcl_on: bool,
    /// 24 hours of (Kelvin, lux); Kelvin 65535 at hour 0 = empty curve.
    pub hcl: [(u16, u16); 24],
    /// 4 presets of (Kelvin, lux); Kelvin 0/65535 = empty, lux 65535 = follow zone.
    pub tw_presets: [(u16, u16); 4],
    pub wl_function: u8,
    pub wl_ids: [u8; 16],
    pub wl_param: u8,
    pub zones: ZoneCounts,
    pub common: DaliCommon,
    pub cutoff_sa: u8,
    pub hvac_sa: u8,
    pub devices: Vec<BusDevice>,
    pub count_102: u8,
    /// Count, BMS count, rotary count (1047 -> 1076).
    pub count_103: (u8, u8, u8),
    /// Rotary index 0..3 -> (short address, config); 255 = free.
    pub rotaries: [(u8, u8); 4],
    /// DALI-103 input devices: (short address, instance types).
    pub inputs: Vec<(u8, Vec<u8>)>,
    pub calib_pending: bool,
    pub hvac8_hours: u8,
    /// Last button found by a learn (loop-back) run: BLE (mac3, input) or DALI (sa, instance).
    pub learned: Option<(Vec<u8>, u8)>,
    /// Lux / switch-on level per zone saved before commissioning (restored after).
    pub backup: Vec<(usize, u16, u8)>,
}

fn u16_at(b: &[u8], o: usize) -> u16 {
    if o + 1 < b.len() { u16::from_le_bytes([b[o], b[o + 1]]) } else { 0 }
}

fn put_u16(b: &mut [u8], o: usize, v: u16) {
    if o + 1 < b.len() {
        b[o..o + 2].copy_from_slice(&v.to_le_bytes());
    }
}

impl SensorData {
    pub fn empty(kind: Kind) -> Self {
        SensorData {
            kind,
            fw_app: 0,
            sw_text: String::new(),
            actor: String::new(),
            uc: vec![0; UC_LEN],
            profile: vec![0; PROFILE_LEN],
            error: [0; 3],
            hw: vec![0; 14],
            wired: vec![0; WIRED_LEN],
            ble: vec![0; BLE_LEN],
            dali_pb: empty_dali_pb(),
            hcl_on: false,
            hcl: [(65535, 65535); 24],
            tw_presets: [(65535, 65535); 4],
            wl_function: 0,
            wl_ids: [254; 16],
            wl_param: 0,
            zones: ZoneCounts::default(),
            common: DaliCommon::default(),
            cutoff_sa: 255,
            hvac_sa: 255,
            devices: Vec::new(),
            count_102: 0,
            count_103: (0, 0, 0),
            rotaries: [(255, 0); 4],
            inputs: Vec::new(),
            calib_pending: false,
            hvac8_hours: 0,
            learned: None,
            backup: Vec::new(),
        }
    }

    /// UniqueSensorType of the original.
    pub fn sensor_type(&self) -> u8 {
        match self.kind {
            Kind::Master230 => 1,
            Kind::Slave230 => 2,
            Kind::DaliStandard => 3,
            Kind::DaliBms => 5,
            Kind::DaliComfort => 6,
        }
    }
    pub fn is_dali_master(&self) -> bool {
        matches!(self.kind, Kind::DaliStandard | Kind::DaliComfort)
    }
    pub fn fw_at_least(&self, v: u32) -> bool {
        self.fw_app >= v
    }

    // ---- raw access
    pub fn u8(&self, o: usize) -> u8 {
        *self.uc.get(o).unwrap_or(&0)
    }
    pub fn set_u8(&mut self, o: usize, v: u8) {
        if o < self.uc.len() {
            self.uc[o] = v;
        }
    }
    pub fn u16(&self, o: usize) -> u16 {
        u16_at(&self.uc, o)
    }
    pub fn set_u16(&mut self, o: usize, v: u16) {
        put_u16(&mut self.uc, o, v)
    }
    pub fn bit(&self, o: usize, m: u8) -> bool {
        self.u8(o) & m != 0
    }
    pub fn set_bit(&mut self, o: usize, m: u8, on: bool) {
        let v = self.u8(o);
        self.set_u8(o, if on { v | m } else { v & !m });
    }
    /// Zone n (1..=5) fields.
    pub fn z8(&self, n: usize, rel: usize) -> u8 {
        self.u8(zone_off(n) + rel)
    }
    pub fn set_z8(&mut self, n: usize, rel: usize, v: u8) {
        self.set_u8(zone_off(n) + rel, v)
    }
    pub fn z16(&self, n: usize, rel: usize) -> u16 {
        self.u16(zone_off(n) + rel)
    }
    pub fn set_z16(&mut self, n: usize, rel: usize, v: u16) {
        self.set_u16(zone_off(n) + rel, v)
    }
    pub fn zbit(&self, n: usize, m: u8) -> bool {
        self.bit(zone_off(n) + Z_FUNC1, m)
    }
    pub fn set_zbit(&mut self, n: usize, m: u8, on: bool) {
        self.set_bit(zone_off(n) + Z_FUNC1, m, on)
    }

    // ---- modes
    pub fn zones_mode(&self) -> bool {
        self.bit(UC_DALI_FUNC2, D2_ZONES)
    }
    pub fn llm(&self) -> bool {
        self.z8(1, Z_TYPE) == ZT_LLM
    }
    pub fn tw_available(&self) -> bool {
        self.profile.get(P_APP7).map(|b| b & PA7_TW != 0).unwrap_or(false)
    }
    pub fn relay(&self) -> u8 {
        self.u8(UC_FUNC0)
    }
    pub fn num_pir(&self) -> u8 {
        *self.profile.get(P_NUM_PIR).unwrap_or(&1)
    }
    pub fn walk_test_capable(&self) -> bool {
        self.profile.get(P_FUNC1).map(|b| b & PF1_WALKTEST != 0).unwrap_or(true)
    }
    pub fn secondary_count(&self) -> u8 {
        *self.profile.get(P_APP11).unwrap_or(&0)
    }
    /// Zones 1..4 that hold devices (from 1089).
    pub fn used_zones(&self) -> Vec<usize> {
        (1..=4).filter(|&n| self.zones.in_zone[n - 1] > 0).collect()
    }
    pub fn zone_count_configured(&self) -> usize {
        self.used_zones().len().max(1)
    }

    /// SensorData::SetZonesConfiguration(enable, isLLM).
    pub fn set_zones_configuration(&mut self, enable: bool, llm: bool) {
        self.set_bit(UC_DALI_FUNC2, D2_ZONES, enable);
        let t = if llm { ZT_LLM } else { ZT_DLZ };
        self.set_z8(1, Z_TYPE, t);
        for n in 2..=4 {
            let has = enable && self.devices.iter().any(|d| d.zone == Some(n as u8));
            self.set_z8(n, Z_TYPE, if has { t } else { ZT_NOT_USED });
        }
    }

    /// Recount devices per zone from the bus list (like 1088/1089 would report).
    pub fn recount_zones(&mut self) {
        let mut z = [0u8; 4];
        let mut muz = 0u8;
        let mut from = 0u8;
        for d in &self.devices {
            if let Some(n) = d.zone {
                if (1..=4).contains(&n) {
                    z[n as usize - 1] += 1;
                    if d.muz {
                        muz += 1;
                        from |= 1 << (n - 1);
                    }
                }
            }
        }
        self.zones.in_zone = z;
        self.zones.in_muz = muz;
        self.zones.muz_from = from;
    }

    // ---- wired push buttons (Version + 4 x 5)
    pub fn wired_pb(&self, i: usize) -> Pb {
        let o = 1 + 5 * i;
        if self.wired.len() >= o + 5 { Pb::from(&self.wired[o..o + 5]) } else { Pb::default() }
    }
    pub fn set_wired_pb(&mut self, i: usize, pb: Pb) {
        if self.wired.len() < WIRED_LEN {
            self.wired.resize(WIRED_LEN, 0);
        }
        let o = 1 + 5 * i;
        self.wired[o..o + 5].copy_from_slice(&pb.bytes());
    }

    // ---- Bluetooth push buttons (Version + 4 x (mac3 + 4 x 5))
    pub fn ble_mac(&self, dev: usize) -> [u8; 3] {
        let o = 1 + 23 * dev;
        if self.ble.len() >= o + 3 { [self.ble[o], self.ble[o + 1], self.ble[o + 2]] } else { [0; 3] }
    }
    pub fn ble_pb(&self, dev: usize, input: usize) -> Pb {
        let o = 1 + 23 * dev + 3 + 5 * input;
        if self.ble.len() >= o + 5 { Pb::from(&self.ble[o..o + 5]) } else { Pb::default() }
    }
    pub fn set_ble_pb(&mut self, dev: usize, mac: [u8; 3], input: usize, pb: Pb) {
        if self.ble.len() < BLE_LEN {
            self.ble.resize(BLE_LEN, 0);
        }
        let o = 1 + 23 * dev;
        self.ble[o..o + 3].copy_from_slice(&mac);
        let p = o + 3 + 5 * input;
        self.ble[p..p + 5].copy_from_slice(&pb.bytes());
    }
    /// SensorData::ClearBlePushButtonData: zero the input, and the MAC when no input is left.
    pub fn clear_ble_pb(&mut self, dev: usize, input: usize) {
        let mac = self.ble_mac(dev);
        self.set_ble_pb(dev, mac, input, Pb::default());
        if (0..4).all(|k| self.ble_pb(dev, k) == Pb::default()) {
            let o = 1 + 23 * dev;
            self.ble[o..o + 3].copy_from_slice(&[0, 0, 0]);
        }
    }
    /// Slot of a button with this MAC, or the first empty slot (MAC 00 00 00).
    pub fn ble_slot_for(&self, mac: [u8; 3]) -> Option<usize> {
        (0..4).find(|&d| self.ble_mac(d) == mac).or_else(|| (0..4).find(|&d| self.ble_mac(d) == [0, 0, 0]))
    }
    pub fn ble_count(&self) -> usize {
        (0..4).filter(|&d| self.ble_mac(d) != [0, 0, 0]).count()
    }

    // ---- DALI-2 push buttons (Version + 4 x (4 x (5 + instance) + sa))
    pub fn dali_pb_sa(&self, dev: usize) -> u8 {
        *self.dali_pb.get(1 + 25 * dev + 24).unwrap_or(&255)
    }
    pub fn dali_pb(&self, dev: usize, k: usize) -> (Pb, u8) {
        let o = 1 + 25 * dev + 6 * k;
        if self.dali_pb.len() >= o + 6 { (Pb::from(&self.dali_pb[o..o + 5]), self.dali_pb[o + 5]) } else { (Pb::default(), 255) }
    }
    pub fn set_dali_pb(&mut self, dev: usize, sa: u8, k: usize, pb: Pb, instance: u8) {
        if self.dali_pb.len() < DALI_PB_LEN {
            self.dali_pb = empty_dali_pb();
        }
        let o = 1 + 25 * dev;
        self.dali_pb[o + 24] = sa;
        let p = o + 6 * k;
        self.dali_pb[p..p + 5].copy_from_slice(&pb.bytes());
        self.dali_pb[p + 5] = instance;
    }
    pub fn remove_dali_pb(&mut self, dev: usize) {
        let o = 1 + 25 * dev;
        for k in 0..4 {
            let p = o + 6 * k;
            self.dali_pb[p..p + 5].copy_from_slice(&[0; 5]);
            self.dali_pb[p + 5] = 255;
        }
        self.dali_pb[o + 24] = 255;
    }

    // ---- payloads
    pub fn tw_list_payload(&self) -> Vec<u8> {
        let mut p = vec![1, 2, self.hcl_on as u8];
        for (k, l) in self.hcl {
            p.extend_from_slice(&k.to_le_bytes());
            p.extend_from_slice(&l.to_le_bytes());
        }
        p
    }
    pub fn tw_preset_payload(&self) -> Vec<u8> {
        let mut p = vec![1, 1];
        for (k, l) in self.tw_presets {
            p.extend_from_slice(&k.to_le_bytes());
            p.extend_from_slice(&l.to_le_bytes());
        }
        p
    }
    pub fn wl_payload(&self) -> Vec<u8> {
        let mut p = vec![1, 1, self.wl_function];
        p.extend_from_slice(&self.wl_ids);
        p.push(self.wl_param);
        p
    }

    // ---- reply parsers
    pub fn parse_tw_list(&mut self, r: &[u8]) {
        // WasSetRead, Result, Version, Command, Hours[24]
        if r.len() >= 4 + 96 {
            self.hcl_on = r[3] > 0;
            for h in 0..24 {
                self.hcl[h] = (u16_at(r, 4 + 4 * h), u16_at(r, 6 + 4 * h));
            }
        }
    }
    pub fn parse_tw_presets(&mut self, r: &[u8]) {
        // WasSetRead, Version, Result, Presets[4]
        if r.len() >= 3 + 16 {
            for k in 0..4 {
                self.tw_presets[k] = (u16_at(r, 3 + 4 * k), u16_at(r, 5 + 4 * k));
            }
        }
    }
    pub fn parse_wl(&mut self, r: &[u8]) {
        // GetSet, Result, Version, Function, NetworkIdList[16], Parameter
        if r.len() >= 21 {
            self.wl_function = r[3];
            self.wl_ids.copy_from_slice(&r[4..20]);
            self.wl_param = r[20];
        }
    }
    pub fn parse_zone_counts(&mut self, r: &[u8]) {
        if r.len() >= 8 {
            self.zones = ZoneCounts { in_zone: [r[0], r[1], r[2], r[3]], in_muz: r[4], muz_from: r[5], ext_hvac: r[6], ext_standby: r[7] };
        }
    }
    pub fn parse_common(&mut self, r: &[u8]) {
        if r.len() >= 8 {
            self.common = DaliCommon { max: r[1], min: r[2], power_on: r[3], sys_fail: r[4], fade_time: r[5], fade_rate: r[6], ext_fade: r[7] };
        }
    }
    pub fn parse_error(&mut self, r: &[u8]) {
        if r.len() >= 12 {
            for k in 0..3 {
                self.error[k] = u32::from_le_bytes([r[4 * k], r[4 * k + 1], r[4 * k + 2], r[4 * k + 3]]);
            }
        }
    }

    /// "Gerber.Leaded.Smd" or "N/A" (HwRevisionModel::GetSensorBoardVersion).
    pub fn board(&self, actor: bool) -> String {
        let o = if actor { 8 } else { 2 };
        match self.hw.get(o..o + 3) {
            Some([0, 0, 0]) | None => "N/A".into(),
            Some(v) => format!("{}.{}.{}", v[0], v[1], v[2]),
        }
    }

    /// Notifications from the error state and the UserConfig (SensorNotificationParser).
    pub fn notifications(&self) -> Vec<(&'static str, &'static str, bool)> {
        let mut v = Vec::new();
        let [fatal, err, ygm] = self.error;
        let e = |bit: u32, w: u32| w & bit != 0;
        if self.bit(UC_DALI_FUNC2, D2_BURNIN) || e(1, ygm) {
            v.push((
                tr("Burn-in EIN", "Burn-in ON"),
                tr("Die Leuchten laufen 100 Stunden auf voller Leistung, damit Leuchtstofflampen einbrennen.", "The luminaires run at full power for 100 hours so fluorescent lamps burn in."),
                false,
            ));
        }
        if e(4, ygm) {
            v.push((tr("HLK-Test aktiviert", "HVAC test enabled"), tr("Der 8-Stunden-Test der Heizung/Lüftung läuft.", "The 8-hour heating/ventilation test is running."), false));
        }
        if e(2, ygm) {
            v.push((tr("+ 2 Stunden EIN", "+ 2 hours ON"), tr("Die Beleuchtung bleibt 2 Stunden eingeschaltet.", "The lighting stays on for 2 hours."), false));
        }
        let list: [(u32, &str, &str); 9] = [
            (1, tr("Fehlerhafter Taster", "Faulty push button"), tr("Ein Taster ist sehr lange gedrückt oder klemmt.", "A push button has been pressed for a very long time or is stuck.")),
            (2, tr("Kurzadresse fehlt", "Short address missing"), tr("Ein DALI-Gerät hat keine Kurzadresse. Bitte die Zonen neu in Betrieb nehmen.", "A DALI device has no short address. Please commission the zones again.")),
            (4, tr("DALI-Initialisierung fehlgeschlagen", "DALI initialization failed"), tr("Der DALI-Bus konnte nicht eingerichtet werden.", "The DALI bus could not be set up.")),
            (8, tr("Steuerungsgerät Fehler", "Control gear error"), tr("Ein Vorschaltgerät meldet einen Fehler.", "A ballast reports an error.")),
            (16, tr("Ausfall der Leuchte", "Luminaire failure"), tr("Eine Leuchte ist ausgefallen.", "A luminaire has failed.")),
            (32, tr("DALI-Busspannung zu niedrig", "DALI bus voltage too low"), tr("Die Spannung auf dem DALI-Bus ist zu niedrig.", "The voltage on the DALI bus is too low.")),
            (64, tr("DALI-Bus überlastet", "DALI bus overloaded"), tr("Am DALI-Bus hängen zu viele Geräte.", "Too many devices are connected to the DALI bus.")),
            (128, tr("DALI-Bus kurzgeschlossen", "DALI bus short-circuited"), tr("Der DALI-Bus ist kurzgeschlossen.", "The DALI bus is short-circuited.")),
            (256, tr("Uhrzeit nicht gestellt", "Time not set"), tr("Die Uhr des Melders ist nicht gestellt; sie wird beim nächsten Verbinden gestellt.", "The detector's clock is not set; it will be set the next time you connect.")),
        ];
        for (b, t, d) in list {
            if e(b, err) {
                v.push((t, d, b == 16));
            }
        }
        let fl: [(u32, &str, &str); 4] = [
            (1, tr("Fehler im Speicher des Melders", "Detector memory error"), tr("Der Melder konnte Daten nicht speichern.", "The detector could not save data.")),
            (2, tr("Melderkomponenten gemischt", "Mixed detector components"), tr("Sensor und Aktor passen nicht zusammen.", "Sensor and actor do not match.")),
            (4, tr("Ungültige Software für diesen Melder", "Invalid software for this detector"), tr("Die Firmware passt nicht zu diesem Melder.", "The firmware does not match this detector.")),
            (8, tr("Ungültige Melder-Referenznummer", "Invalid detector reference number"), tr("Die Artikelnummer im Melder ist ungültig.", "The article number in the detector is invalid.")),
        ];
        for (b, t, d) in fl {
            if e(b, fatal) {
                v.push((t, d, true));
            }
        }
        v
    }

    /// Keep values that belong to this detector when a template is applied
    /// (ReuseSettingsOverviewViewModel): network ID, FUNC1 bit 32, per zone
    /// daylight and desk maximum, and for DALI masters the zones bit.
    pub fn apply_template_uc(&mut self, tpl: &[u8]) {
        if tpl.len() < UC_LEN || tpl[UC_VERSION] != self.u8(UC_VERSION) {
            return;
        }
        let mut n = tpl.to_vec();
        n[UC_NETWORK_ID] = self.u8(UC_NETWORK_ID);
        n[UC_FUNC1] = (n[UC_FUNC1] & !F1_WIRELESS_SLAVE) | (self.u8(UC_FUNC1) & F1_WIRELESS_SLAVE);
        for z in 1..=5 {
            let o = zone_off(z);
            for rel in [Z_DAYLIGHT, Z_DESK_MAX] {
                n[o + rel] = self.uc[o + rel];
                n[o + rel + 1] = self.uc[o + rel + 1];
            }
        }
        if self.is_dali_master() {
            n[UC_DALI_FUNC2] = (n[UC_DALI_FUNC2] & !D2_ZONES) | (self.u8(UC_DALI_FUNC2) & D2_ZONES);
        }
        self.uc = n;
    }
}

pub fn empty_dali_pb() -> Vec<u8> {
    let mut v = vec![3u8];
    for _ in 0..4 {
        for _ in 0..4 {
            v.extend_from_slice(&[0, 0, 0, 0, 0, 255]);
        }
        v.push(255);
    }
    v
}

/// Predefined HCL curves (GraphHelper::.ctor), hours 0..23.
pub fn hcl_curve(n: u8) -> [(u16, u16); 24] {
    let k1: [u16; 24] = [3500, 3500, 3500, 3500, 3500, 3000, 2700, 3000, 3500, 4000, 4500, 5000, 6000, 5000, 5500, 5000, 4500, 4000, 3000, 3000, 3500, 3500, 3500, 3500];
    let k2: [u16; 24] = [3500, 3500, 3500, 3500, 3500, 3000, 2700, 3000, 3500, 4000, 4500, 4500, 4500, 4500, 4500, 4500, 4500, 4000, 3000, 3000, 3500, 3500, 3500, 3500];
    let lx: [u16; 24] = [400, 400, 400, 400, 400, 400, 300, 400, 500, 500, 500, 600, 700, 700, 600, 600, 500, 500, 500, 400, 400, 400, 400, 400];
    let k = if n == 2 { k2 } else { k1 };
    let mut c = [(0u16, 0u16); 24];
    for h in 0..24 {
        c[h] = (k[h], lx[h]);
    }
    c
}

// ------------------------------------------------------------------- demo ----

/// Factory data of a demo detector of this kind (values follow the
/// original's demo sensors where known, otherwise plausible).
pub fn demo_data(kind: Kind, channels: u8, fw_app: u32, three_pir: bool) -> SensorData {
    let mut d = SensorData::empty(kind);
    d.fw_app = fw_app;
    d.sw_text = format!("App: {:02}.{:02} Boot: 6.02 BLE: 3.5.2.344", fw_app / 100, fw_app % 100);
    d.uc[UC_VERSION] = 3;
    d.uc[UC_CONFIGSTATE] = 255;
    d.uc[UC_FUNC1] = F1_BLE_PB;
    for k in 0..3 {
        d.uc[UC_PIR + k] = 3;
    }
    d.set_u16(UC_T_SP, 500);
    d.set_u16(UC_T_LP, 500);
    d.set_u16(UC_HVAC_ON, 120);
    d.set_u16(UC_HVAC_OFF, 600);
    d.set_u16(UC_STDBY, 300);
    let dali = kind.is_dali();
    for z in 1..=5 {
        d.set_z8(z, Z_FUNC1, ZF_OVEREXP | ZF_AUTO_ON | ZF_DLC);
        d.set_z16(z, Z_T_OFF, if dali { 900 } else { 300 });
        d.set_z16(z, Z_T_PRESENCE, 300);
        d.set_z16(z, Z_T_NON_PRESENCE, INFINITE);
        d.set_z16(z, Z_T_ORIENT, 0);
        d.set_z16(z, Z_SETPOINT, if dali { 300 } else { 500 });
        d.set_z8(z, Z_PRESENCE_LVL, 40);
        d.set_z8(z, Z_NON_PRESENCE_LVL, 20);
        d.set_z8(z, Z_ORIENT_LVL, 10);
        d.set_z8(z, Z_TURNON_LVL, 100);
    }
    d.profile[P_NUM_PB] = if kind == Kind::DaliComfort { 4 } else { 1 };
    d.profile[P_NUM_RELAY] = channels;
    d.profile[P_NUM_ZONES] = 5;
    d.profile[P_NUM_PIR] = if three_pir { 3 } else { 1 };
    d.profile[P_FUNC1] = PF1_WALKTEST | 4;
    d.hw = vec![1, 0, 2, 1, 3, 0, 0, 0, 1, 0, 2, 0, 0, 0];
    d.wired[0] = 2;
    d.ble[0] = 2;
    match kind {
        Kind::Master230 => {
            d.set_z8(1, Z_TYPE, ZT_SEZ);
            d.set_wired_pb(0, Pb { cfg: PB_ZONE1, f1: FN_ON_OFF, ..Default::default() });
            if channels > 1 {
                d.set_z8(2, Z_TYPE, ZT_HVAC);
                d.profile[zone_en(2)] |= 4;
                d.set_wired_pb(1, Pb { cfg: PB_ZONE2, f1: FN_ON_OFF, ..Default::default() });
            }
        }
        Kind::Slave230 | Kind::DaliBms => {
            d.set_z8(1, Z_TYPE, ZT_SEZ);
        }
        Kind::DaliStandard | Kind::DaliComfort => {
            let comfort = kind == Kind::DaliComfort;
            d.actor = "0105".into();
            d.common = DaliCommon { max: 254, min: 1, power_on: 254, sys_fail: 254, fade_time: 5, fade_rate: 7, ext_fade: 0 };
            // a demo bus: luminaires spread over zones (LED, one Tunable White on Comfort)
            let n = if comfort { 10 } else { 6 };
            for sa in 0..n {
                let zone = if comfort { [1, 1, 1, 2, 2, 2, 3, 3, 1, 2][sa as usize] } else { [1, 1, 1, 2, 2, 2][sa as usize] };
                let mut scenes = [255u8; 16];
                if comfort {
                    scenes[0] = if zone == 1 { 254 } else { 128 };
                }
                d.devices.push(BusDevice { sa, zone: Some(zone), muz: false, dtype: if comfort && sa == 8 { 8 } else { 6 }, dtype1: 255, scenes });
            }
            d.count_102 = n;
            d.recount_zones();
            d.set_zones_configuration(true, false);
            d.set_wired_pb(0, Pb { cfg: PB_ALL_ZONES, f1: FN_ON_OFF, ..Default::default() });
            if comfort {
                d.profile[P_APP7] |= PA7_TW;
                d.uc[UC_FUNC0] = RELAY_HVAC;
                d.set_z8(5, Z_TYPE, ZT_HVAC);
                d.hcl = hcl_curve(1);
                d.tw_presets = [(4000, 65535), (3000, 300), (65535, 65535), (65535, 65535)];
                d.set_wired_pb(1, Pb { cfg: PB_ZONE1, f1: FN_SCENE, p1: 0, ..Default::default() });
                d.set_wired_pb(2, Pb { cfg: PB_SWITCH | PB_ALL_ZONES, f1: FN_NIGHT_ON, f2: FN_NIGHT_OFF, ..Default::default() });
                d.set_dali_pb(0, 20, 0, Pb { cfg: PB_ZONE1, f1: FN_ON_OFF, ..Default::default() }, 0);
                d.set_dali_pb(0, 20, 1, Pb { cfg: PB_ZONE2, f1: FN_ON_OFF, ..Default::default() }, 1);
                d.inputs = vec![(20, vec![1, 1, 1, 1]), (21, vec![2]), (22, vec![3])];
                d.count_103 = (3, 1, 1);
                d.rotaries[0] = (21, PB_ZONE1 | PB_ZONE2);
                d.profile[P_APP11] = 1;
            }
        }
    }
    d.wl_ids = [254; 16];
    d
}

fn zone_en(n: usize) -> usize {
    13 + 2 * (n - 1)
}

/// A simulated detector that answers telegrams like a real one (demo mode).
pub struct DemoSensor {
    pub d: SensorData,
    /// Factory state for a reset.
    factory: SensorData,
    /// Unsolicited telegrams with the time they become due.
    notes: Vec<(std::time::Instant, u16, Vec<u8>)>,
    name: Vec<u8>,
    pin: Option<u16>,
}

fn at(ms: u64) -> std::time::Instant {
    std::time::Instant::now() + std::time::Duration::from_millis(ms)
}

impl DemoSensor {
    pub fn new(d: SensorData) -> Self {
        DemoSensor { factory: d.clone(), d, notes: Vec::new(), name: Vec::new(), pin: None }
    }

    /// Next due unsolicited telegram of one of `types`.
    pub fn take_note(&mut self, types: &[u16]) -> Option<(u16, Vec<u8>)> {
        let now = std::time::Instant::now();
        let k = self.notes.iter().position(|(t, ty, _)| *t <= now && types.contains(ty))?;
        let (_, ty, p) = self.notes.remove(k);
        Some((ty, p))
    }

    fn devices_found(&mut self, fresh: bool) -> u8 {
        if fresh {
            for d in &mut self.d.devices {
                d.zone = None;
                d.muz = false;
            }
        }
        if self.d.devices.is_empty() {
            for sa in 0..6u8 {
                self.d.devices.push(BusDevice { sa, zone: None, muz: false, dtype: 6, dtype1: 255, scenes: [255; 16] });
            }
        }
        self.d.devices.len() as u8
    }

    /// Answer one telegram: Ok(reply payload) or Err(text) when the demo
    /// detector does not know it.
    pub fn handle(&mut self, ty: u16, p: &[u8]) -> Result<Vec<u8>, String> {
        let b = |i: usize| *p.get(i).unwrap_or(&0);
        let d = &mut self.d;
        Ok(match ty {
            16 => vec![1],
            305 => vec![if self.pin.is_none() || self.pin == Some(u16::from_le_bytes([b(0), b(1)])) { 0 } else { 1 }],
            307 => {
                self.pin = Some(u16::from_le_bytes([b(1), b(2)]));
                vec![0]
            }
            309 => {
                self.pin = None;
                vec![0]
            }
            297 => d.sw_text.as_bytes().to_vec(),
            299 => if d.actor.is_empty() { b"A".to_vec() } else { format!("App: {}.{} Boot: 1.00", &d.actor[..2], &d.actor[2..]).into_bytes() },
            538 => d.hw.clone(),
            315 => {
                let mut r = Vec::new();
                for v in d.error {
                    r.extend_from_slice(&v.to_le_bytes());
                }
                r
            }
            265 => d.profile.clone(),
            311 => {
                let n = p.len().min(30);
                d.profile[5..5 + n].copy_from_slice(&p[..n]);
                d.profile.clone()
            }
            267 => d.uc.clone(),
            269 => {
                if p.len() >= UC_LEN {
                    d.uc = p[..UC_LEN].to_vec();
                }
                vec![0]
            }
            261 => {
                let t = b(0);
                match t {
                    5 => {
                        let keep = d.fw_app;
                        *d = self.factory.clone();
                        d.fw_app = keep;
                        self.pin = None;
                    }
                    0 => d.uc = self.factory.uc.clone(),
                    2 => d.wired = self.factory.wired.clone(),
                    3 => d.ble = { let mut v = vec![0; BLE_LEN]; v[0] = 2; v },
                    4 => self.pin = None,
                    6 => d.dali_pb = empty_dali_pb(),
                    _ => {}
                }
                vec![0]
            }
            563 => {
                self.name = p.get(2..).unwrap_or(&[]).to_vec();
                vec![0]
            }
            277 | 518 => vec![0],
            275 => d.wired.clone(),
            273 => {
                d.wired = p.to_vec();
                vec![0]
            }
            289 => d.ble.clone(),
            281 => {
                d.ble = p.to_vec();
                vec![0]
            }
            319 => d.dali_pb.clone(),
            317 => {
                d.dali_pb = p.to_vec();
                vec![0]
            }
            341 => {
                if b(0) == 1 && p.len() >= 3 + 96 {
                    d.hcl_on = b(2) > 0;
                    for h in 0..24 {
                        d.hcl[h] = (u16_at(p, 3 + 4 * h), u16_at(p, 5 + 4 * h));
                    }
                }
                let mut r = vec![b(0), 0, 2, d.hcl_on as u8];
                for (k, l) in d.hcl {
                    r.extend_from_slice(&k.to_le_bytes());
                    r.extend_from_slice(&l.to_le_bytes());
                }
                r
            }
            343 => {
                if b(0) == 1 && p.len() >= 2 + 16 {
                    for k in 0..4 {
                        d.tw_presets[k] = (u16_at(p, 2 + 4 * k), u16_at(p, 4 + 4 * k));
                    }
                }
                let mut r = vec![b(0), 1, 0];
                for (k, l) in d.tw_presets {
                    r.extend_from_slice(&k.to_le_bytes());
                    r.extend_from_slice(&l.to_le_bytes());
                }
                r
            }
            552 => {
                if b(0) == 1 && p.len() >= 20 {
                    d.wl_function = b(2);
                    d.wl_ids.copy_from_slice(&p[3..19]);
                    d.wl_param = b(19);
                }
                let mut r = vec![b(0), 0, 1, d.wl_function];
                r.extend_from_slice(&d.wl_ids);
                r.push(d.wl_param);
                r
            }
            336 => p.to_vec(),
            321 => {
                d.calib_pending = true;
                vec![0]
            }
            322 => vec![d.calib_pending as u8],
            327 => {
                let z = b(0) as usize + 1;
                if (1..=5).contains(&z) {
                    d.set_z16(z, Z_DAYLIGHT, u16::from_le_bytes([b(1), b(2)]));
                }
                vec![0]
            }
            330 => {
                let z = b(0) as usize + 1;
                let sum = u16::from_le_bytes([b(1), b(2)]);
                let day = if (1..=5).contains(&z) { d.z16(z, Z_DAYLIGHT) } else { 0 };
                let max = sum.saturating_sub(day);
                if (1..=5).contains(&z) {
                    d.set_z16(z, Z_DESK_MAX, max);
                }
                let mut r = vec![b(0)];
                r.extend_from_slice(&sum.to_le_bytes());
                r.extend_from_slice(&day.to_le_bytes());
                r.extend_from_slice(&max.to_le_bytes());
                r
            }
            532 => vec![37],
            550 => vec![8u8.saturating_sub(d.hvac8_hours)],
            554 => vec![0],
            1555 => vec![0],
            338 => {
                if b(0) == 1 {
                    // a demo Bluetooth button gets pressed a moment later
                    let mut n = vec![0x10, 0xB9, 0xF7, 0xA4, 0x51, 0x0C];
                    n.extend_from_slice(&[1, 200]);
                    self.notes.push((at(2500), 340, n));
                }
                vec![b(0)]
            }
            347 => {
                if b(0) == 1 {
                    let sa = d.inputs.iter().find(|(_, inst)| inst.contains(&1)).map(|(s, _)| *s).unwrap_or(20);
                    self.notes.push((at(2500), 349, vec![sa, 2]));
                }
                vec![b(0)]
            }
            // ---- DALI
            1024 => {
                let st = b(0);
                if st <= 2 {
                    let n = self.devices_found(st == 1);
                    self.d.count_102 = n;
                    self.notes.push((at(3500), 1057, vec![if n > 0 { 6 } else { 5 }, n]));
                } else {
                    let n = self.d.inputs.len() as u8;
                    self.notes.push((at(3000), 1057, vec![if n > 0 { 8 } else { 7 }, n]));
                }
                vec![0, 0]
            }
            1039 => vec![0, 0, d.count_102],
            1047 => {
                let (c, bms, rot) = d.count_103;
                if d.fw_app >= 234 { vec![0, 0, c, bms, rot] } else { vec![0, 0, c] }
            }
            1048 => {
                let sa = b(0);
                let mut r = vec![0];
                let inst = d.inputs.iter().find(|(s, _)| *s == sa).map(|(_, v)| v.clone()).unwrap_or_default();
                let mut v = inst;
                v.resize(8, 255);
                r.extend_from_slice(&v);
                r
            }
            1026 => {
                let (sa, z, muz) = (b(0), b(1), b(2) == 1);
                if let Some(dev) = d.devices.iter_mut().find(|x| x.sa == sa) {
                    dev.zone = Some(z + 1);
                    dev.muz = muz;
                }
                d.recount_zones();
                self.notes.push((at(400), 1057, vec![10, 0]));
                vec![0, 0]
            }
            1027 => {
                d.cutoff_sa = b(0);
                d.zones.ext_standby = b(0);
                vec![0, 0]
            }
            1028 => {
                d.hvac_sa = b(0);
                d.zones.ext_hvac = b(0);
                vec![0, 0]
            }
            1029 | 1030 | 1031 | 1032 | 1033 => vec![0, 0],
            1036 => {
                let sa = b(0);
                match d.devices.iter().find(|x| x.sa == sa) {
                    Some(dev) => vec![0, dev.dtype, dev.dtype1],
                    None => vec![0, 9, 255],
                }
            }
            1037 => {
                let sa = b(0);
                let g: u16 = match d.devices.iter().find(|x| x.sa == sa).and_then(|x| x.zone.map(|z| (z, x.muz))) {
                    Some((z, muz)) => {
                        let bit = 1u16 << (z - 1);
                        if muz { 256 | bit } else { bit | (bit << 4) }
                    }
                    None => 0,
                };
                let mut r = vec![0];
                r.extend_from_slice(&g.to_le_bytes());
                r
            }
            1038 => {
                let sa = b(0);
                let mut r = vec![0];
                r.extend_from_slice(&d.devices.iter().find(|x| x.sa == sa).map(|x| x.scenes).unwrap_or([255; 16]));
                r
            }
            1035 => {
                let (sa, sc, lvl) = (b(0), b(1) as usize, b(2));
                if let Some(dev) = d.devices.iter_mut().find(|x| x.sa == sa) {
                    if sc < 16 {
                        dev.scenes[sc] = lvl;
                    }
                }
                vec![0, 0]
            }
            1082 => vec![0, 0],
            1040 => {
                let c = d.common;
                vec![0, c.max, c.min, c.power_on, c.sys_fail, c.fade_time, c.fade_rate, c.ext_fade]
            }
            1041 => {
                if b(0) < d.common.min {
                    return Ok(vec![1, 0]);
                }
                d.common.max = b(0);
                vec![0, 0]
            }
            1042 => {
                if b(0) > d.common.max {
                    return Ok(vec![1, 0]);
                }
                d.common.min = b(0);
                vec![0, 0]
            }
            1043 => {
                d.common.power_on = b(0);
                vec![0, 0]
            }
            1044 => {
                d.common.sys_fail = b(0);
                vec![0, 0]
            }
            1045 => {
                d.common.fade_time = b(0);
                d.common.ext_fade = b(1);
                vec![0, 0]
            }
            1046 => {
                d.common.fade_rate = b(0);
                vec![0, 0]
            }
            1078 => vec![0, d.cutoff_sa],
            1079 => vec![0, d.hvac_sa],
            1088 => {
                d.recount_zones();
                let z = d.zones;
                vec![z.in_zone[0], z.in_zone[1], z.in_zone[2], z.in_zone[3], z.in_muz, z.muz_from, d.hvac_sa, d.cutoff_sa]
            }
            1347 => {
                let k = (b(0) as usize).min(3);
                d.rotaries[k] = (b(1), b(2));
                vec![0]
            }
            1349 => {
                let k = (b(0) as usize).min(3);
                vec![0, d.rotaries[k].0, d.rotaries[k].1]
            }
            1084 | 1085 => {
                self.notes.push((at(1500), 1087, vec![1]));
                vec![0, 0]
            }
            _ => return Err(trf!("Telegramm {ty} wird vom Demo-Melder nicht unterstützt.", "Telegram {ty} is not supported by the demo detector.")),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout() {
        assert_eq!(zone_off(1), 25);
        assert_eq!(zone_off(5), 133);
        assert_eq!(zone_off(5) + 27, UC_LEN);
        assert_eq!(empty_dali_pb().len(), DALI_PB_LEN);
        let d = demo_data(Kind::DaliComfort, 1, 234, true);
        assert!(d.zones_mode());
        assert!(d.tw_available());
        assert_eq!(d.tw_list_payload().len(), 99);
        assert_eq!(d.tw_preset_payload().len(), 18);
        assert_eq!(d.wl_payload().len(), 20);
    }

    #[test]
    fn push_buttons() {
        let mut d = SensorData::empty(Kind::DaliComfort);
        d.set_ble_pb(1, [1, 2, 3], 2, Pb { cfg: 2, f1: 2, ..Default::default() });
        assert_eq!(d.ble_mac(1), [1, 2, 3]);
        assert_eq!(d.ble_count(), 1);
        d.clear_ble_pb(1, 2);
        assert_eq!(d.ble_mac(1), [0, 0, 0]);
        d.set_dali_pb(2, 7, 1, Pb { f1: 8, ..Default::default() }, 3);
        assert_eq!(d.dali_pb_sa(2), 7);
        assert_eq!(d.dali_pb(2, 1).1, 3);
    }

    #[test]
    fn demo_answers() {
        let mut s = DemoSensor::new(demo_data(Kind::DaliStandard, 1, 220, false));
        assert_eq!(s.handle(1088, &[]).unwrap()[..2], [3, 3]);
        s.handle(1026, &[0, 1, 0]).unwrap();
        assert_eq!(s.handle(1088, &[]).unwrap()[..2], [2, 4]);
        assert_eq!(s.handle(1041, &[0]).unwrap()[0], 1);
    }
}
