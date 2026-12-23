// Byte-level protocol facts read from the original's .NET code. See
// MECHANICS.md for the source of every value.

#![allow(dead_code)] // complete tables from the original, not every entry has a button

use crate::i18n::tr;
use uuid::Uuid;

/// Service of the Bluetooth detectors (NikoBleLibrary.NikoBleDevice::.cctor).
pub const DETECTOR_SERVICE: Uuid = Uuid::from_u128(0x0003cdd0_0000_1000_8000_00805f9b0131);

// ---- BLE-IR adapter ("Universal RC" gateway, Niko.URC Gateway / GatewayManager)

const fn irgate(xx: u128) -> Uuid {
    Uuid::from_u128(0x0000ad00_0200_11e4_984a_0002a5d5c51b | (xx << 96))
}
pub const IRGATE_SERVICE: Uuid = irgate(0x00);
pub const CONTROL_POINT: Uuid = irgate(0x01);
pub const RC3_TRANSMIT: Uuid = irgate(0x02);
pub const RC3_CONFIG: Uuid = irgate(0x03);
pub const DEVICE_NAME: Uuid = irgate(0x05);
pub const DALI_TRANSMIT: Uuid = irgate(0x06);
pub const AMBIENT_VALUE: Uuid = irgate(0x09);

const fn sig(x: u128) -> Uuid {
    Uuid::from_u128(0x0000_0000_0000_1000_8000_00805f9b34fb | (x << 96))
}
pub const BATTERY_LEVEL: Uuid = sig(0x2a19);
pub const MANUFACTURER: Uuid = sig(0x2a29);
pub const MODEL: Uuid = sig(0x2a24);
pub const SERIAL: Uuid = sig(0x2a25);
pub const FIRMWARE_REV: Uuid = sig(0x2a26);
pub const SOFTWARE_REV: Uuid = sig(0x2a28);

/// Required characteristics after connecting (Gateway::InitializeAsync).
pub const REQUIRED: [Uuid; 4] = [CONTROL_POINT, RC3_TRANSMIT, RC3_CONFIG, BATTERY_LEVEL];

/// Minimum adapter firmware build (Gateway::CheckForUpdate).
pub const MIN_FIRMWARE_BUILD: u32 = 231;

/// Control point: sequence recording start / stop.
pub const SEQ_START: [u8; 2] = [0x20, 0x00];
pub const SEQ_STOP: [u8; 2] = [0x20, 0x02];

/// Every IR telegram is written to DaliTransmit as [type, customer, payload..]:
/// type 0 = broadcast, customer code 130 (IrDetectorTypeServodan::.ctor).
pub const DALI_TX_BROADCAST: u8 = 0x00;
pub const CUSTOMER_CODE: u8 = 0x82;
/// Wait after each IR telegram: 200 ms per payload byte.
pub const IR_TRANSMIT_DELAY_MS: u64 = 200;
/// Extra wait after Unlock before TestOn / FactoryReset / a settings sequence.
pub const UNLOCK_WAIT_MS: u64 = 3000;

pub fn ir_frame(payload: &[u8]) -> Vec<u8> {
    let mut v = vec![DALI_TX_BROADCAST, CUSTOMER_CODE];
    v.extend_from_slice(payload);
    v
}

/// Parse the software revision "URC_..._<build>" and return the build number.
pub fn firmware_build(software_rev: &str) -> Option<u32> {
    let parts: Vec<&str> = software_rev.split('_').collect();
    if parts.len() < 3 || parts[0] != "URC" {
        return None;
    }
    parts.last()?.trim_matches('*').trim().parse().ok()
}

/// IR command payloads (DetectorCommandEnum -> CommandValues).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IrCmd {
    Auto,
    Lock,
    Unlock,
    LightOnOffCh1,
    LightOnOffCh2,
    StatusCh1,
    StatusCh2,
    Channel1,
    Channel2,
    IndicationOnOff,
    PushShort,
    PushLong,
    TestOn,
    TestOff,
    FactoryReset,
    BurnInOn,
    BurnInOff,
}

impl IrCmd {
    pub fn payload(self) -> &'static [u8] {
        match self {
            IrCmd::Auto => &[0x24, 0x21, 0x4b],
            IrCmd::Lock => &[0x00],
            IrCmd::Unlock => &[0x00, 0x00, 0x00],
            IrCmd::LightOnOffCh1 => &[0x01],
            IrCmd::LightOnOffCh2 => &[0x02],
            IrCmd::StatusCh1 => &[0x12],
            IrCmd::StatusCh2 => &[0x13],
            IrCmd::Channel1 => &[0x10],
            IrCmd::Channel2 => &[0x11],
            IrCmd::IndicationOnOff => &[0x03],
            IrCmd::PushShort => &[0x1d],
            IrCmd::PushLong => &[0x1e],
            IrCmd::TestOn => &[0x1c],
            IrCmd::TestOff => &[0x1c, 0x00],
            IrCmd::FactoryReset => &[0x37],
            IrCmd::BurnInOn => &[0x39],
            IrCmd::BurnInOff => &[0x38],
        }
    }
    /// TestOn and FactoryReset are preceded by Unlock + 3 s.
    pub fn needs_unlock(self) -> bool {
        matches!(self, IrCmd::TestOn | IrCmd::FactoryReset)
    }
}

/// Lux settings (IRLuxEnum) with their IR byte (LightLevelValues).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IrLux {
    NoChange,
    NoLux,
    Learn,
    Lux(u16),
}

impl IrLux {
    pub fn byte(self) -> Option<u8> {
        Some(match self {
            IrLux::NoChange => return None,
            IrLux::NoLux => 0x0f,
            IrLux::Learn => 0x09,
            IrLux::Lux(20) | IrLux::Lux(30) => 0x04,
            IrLux::Lux(50) => 0x05,
            IrLux::Lux(100) => 0x06,
            IrLux::Lux(200) => 0x07,
            IrLux::Lux(300) => 0x08,
            IrLux::Lux(400) => 0x0b,
            IrLux::Lux(500) | IrLux::Lux(600) => 0x0c,
            IrLux::Lux(700) => 0x0d,
            IrLux::Lux(1000) => 0x0e,
            IrLux::Lux(2000) => 0x0f,
            IrLux::Lux(_) => return None,
        })
    }
    pub fn label(self) -> String {
        match self {
            IrLux::NoChange => tr("Nicht ändern", "Don't change").into(),
            IrLux::NoLux => tr("Ohne Lichtmessung", "No light measurement").into(),
            IrLux::Learn => tr("Luxwert einlernen", "Learn lux level").into(),
            IrLux::Lux(l) => format!("{l} lx"),
        }
    }
}

/// Switch-off delay settings (IRDurationEnum) with their IR byte (TimeValues).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IrTime {
    NoChange,
    Pulse,
    Min(u16),
}

impl IrTime {
    pub fn byte(self) -> Option<u8> {
        Some(match self {
            IrTime::NoChange => return None,
            IrTime::Pulse => 0x14,
            IrTime::Min(2) => 0x15,
            IrTime::Min(5) => 0x16,
            IrTime::Min(10) => 0x17,
            IrTime::Min(15) => 0x18,
            IrTime::Min(30) => 0x19,
            IrTime::Min(60) => 0x1a,
            IrTime::Min(_) => return None,
        })
    }
    pub fn label(self) -> String {
        match self {
            IrTime::NoChange => tr("Nicht ändern", "Don't change").into(),
            IrTime::Pulse => tr("Impuls", "Pulse").into(),
            IrTime::Min(m) => format!("{m} min"),
        }
    }
}

/// IR detector series that the adapter can address (ProductCreationService::CreateInstance).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IrSeries {
    S41400,
    S41700One,
    S41700Two,
}

impl IrSeries {
    pub const ALL: [IrSeries; 3] = [IrSeries::S41400, IrSeries::S41700One, IrSeries::S41700Two];
    pub fn name(self) -> &'static str {
        match self {
            IrSeries::S41400 => "41-400",
            IrSeries::S41700One => tr("41-700 · 1 Kanal", "41-700 · 1 channel"),
            IrSeries::S41700Two => tr("41-700 · 2 Kanäle", "41-700 · 2 channels"),
        }
    }
    pub fn channels(self) -> u8 {
        if self == IrSeries::S41700Two { 2 } else { 1 }
    }
    pub fn lux_options(self) -> Vec<IrLux> {
        let mut v = vec![IrLux::NoChange];
        match self {
            IrSeries::S41400 => v.extend([30, 100, 300, 600, 1000, 2000].map(IrLux::Lux)),
            _ => {
                v.extend([20, 50, 100, 200, 300, 400, 500, 700, 1000].map(IrLux::Lux));
                v.push(IrLux::NoLux);
            }
        }
        v
    }
    pub fn time_options(self) -> Vec<IrTime> {
        let mut v = vec![IrTime::NoChange, IrTime::Pulse];
        v.extend([2, 5, 10, 15, 30].map(IrTime::Min));
        if self != IrSeries::S41400 {
            v.push(IrTime::Min(60));
        }
        v
    }
    pub fn supports(self, c: IrCmd) -> bool {
        use IrCmd::*;
        match self {
            IrSeries::S41400 => matches!(c, TestOn | TestOff | PushLong | IndicationOnOff | FactoryReset | Channel1 | Unlock | Lock),
            IrSeries::S41700One => matches!(c, TestOn | TestOff | PushLong | LightOnOffCh1 | Auto | IndicationOnOff | FactoryReset | StatusCh1 | Channel1 | Unlock | Lock),
            IrSeries::S41700Two => matches!(
                c,
                Auto | TestOn | TestOff | PushLong | LightOnOffCh1 | LightOnOffCh2 | IndicationOnOff | FactoryReset | StatusCh1 | StatusCh2 | Channel1 | Channel2 | Unlock | Lock
            ),
        }
    }
}

/// One step for the radio thread.
#[derive(Clone, Debug)]
pub enum Step {
    Write(Uuid, Vec<u8>),
    Wait(u64),
}

fn ir_write(steps: &mut Vec<Step>, payload: &[u8]) {
    steps.push(Step::Write(DALI_TRANSMIT, ir_frame(payload)));
    steps.push(Step::Wait(IR_TRANSMIT_DELAY_MS * payload.len() as u64));
}

/// IrDetectorTypeServodan.SendCommand.
pub fn command_steps(series: IrSeries, cmd: IrCmd) -> Vec<Step> {
    let mut s = Vec::new();
    if cmd.needs_unlock() {
        ir_write(&mut s, IrCmd::Unlock.payload());
        s.push(Step::Wait(UNLOCK_WAIT_MS));
    }
    let _ = series;
    ir_write(&mut s, cmd.payload());
    s
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct IrSettings {
    pub lux1: IrLux,
    pub time1: IrTime,
    pub lux2: IrLux,
    pub time2: IrTime,
}

impl Default for IrSettings {
    /// IrSensorSettings::GetDefaultSettings: Lux_200, 2 min.
    fn default() -> Self {
        IrSettings { lux1: IrLux::Lux(200), time1: IrTime::Min(2), lux2: IrLux::NoChange, time2: IrTime::NoChange }
    }
}

/// IrDetectorTypeServodan.SendConfiguration.
pub fn settings_steps(series: IrSeries, st: &IrSettings) -> Vec<Step> {
    let mut s = vec![Step::Write(CONTROL_POINT, SEQ_START.to_vec())];
    ir_write(&mut s, IrCmd::Unlock.payload());
    s.push(Step::Wait(UNLOCK_WAIT_MS));
    if series.supports(IrCmd::Channel1) {
        ir_write(&mut s, IrCmd::Channel1.payload());
        if let Some(b) = st.lux1.byte() {
            ir_write(&mut s, &[b]);
        }
        if let Some(b) = st.time1.byte() {
            ir_write(&mut s, &[b]);
        }
    }
    if series.supports(IrCmd::Channel2) {
        ir_write(&mut s, IrCmd::Channel2.payload());
        if let Some(b) = st.time2.byte() {
            ir_write(&mut s, &[b]);
        }
        if let Some(b) = st.lux2.byte() {
            ir_write(&mut s, &[b]);
        }
    }
    ir_write(&mut s, IrCmd::Lock.payload());
    s.push(Step::Write(CONTROL_POINT, SEQ_STOP.to_vec()));
    s
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn uuids() {
        assert_eq!(IRGATE_SERVICE.to_string(), "0000ad00-0200-11e4-984a-0002a5d5c51b");
        assert_eq!(DALI_TRANSMIT.to_string(), "0000ad06-0200-11e4-984a-0002a5d5c51b");
        assert_eq!(BATTERY_LEVEL.to_string(), "00002a19-0000-1000-8000-00805f9b34fb");
    }
    #[test]
    fn frames() {
        assert_eq!(ir_frame(IrCmd::TestOn.payload()), vec![0x00, 0x82, 0x1c]);
        assert_eq!(firmware_build("URC_X_245"), Some(245));
        let s = settings_steps(IrSeries::S41400, &IrSettings::default());
        assert!(matches!(&s[0], Step::Write(u, d) if *u == CONTROL_POINT && d == &vec![0x20, 0x00]));
    }
}
