// Universal RC: catalogue of all infrared detectors the adapter can program,
// their settings models and how each setting becomes an adapter telegram.
// Behaviour and tables are described in MECHANICS.md ("Universal RC").

use crate::i18n::tr;
use crate::protocol::{self as pr, Step};
use uuid::Uuid;

/// RC3 bit-timing and remote-word characteristics of the adapter.
pub const RC3_TRANSMIT: Uuid = pr::RC3_TRANSMIT;
pub const RC3_CONFIG: Uuid = pr::RC3_CONFIG;
pub const AMBIENT_USER_CAL: Uuid = Uuid::from_u128(0x0000ad0b_0200_11e4_984a_0002a5d5c51b);
/// ControlPoint: ambient light measurement on / off.
pub const AMBIENT_ON: [u8; 2] = [0xa0, 0x01];
pub const AMBIENT_OFF: [u8; 2] = [0xa0, 0x00];

pub const RC3_REPEAT: u8 = 10;
pub const RC3_PAUSE_MS: u16 = 2000;
pub const RC3_WAIT_MS: u64 = 2000;
pub const CC_BROADCAST: u8 = 135;
pub const CC_SERVODAN: u8 = 130;
pub const CC_EXTENDED: u8 = 131;
pub const HOLD_REPEAT_MS: u64 = 1000;
pub const ENOCEAN_WINDOW_S: u64 = 11;

// ───────────────────────── enumerations ─────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Proto {
    Iq,
    Ax2,
    Lx,
    DaliBroadcast,
    Servodan,
}

impl Proto {
    /// Rc3Config timing bytes l0on, l0off, l1on, l1off, endDelay.
    pub fn timing(self) -> Option<[u8; 5]> {
        match self {
            Proto::Iq => Some([19, 34, 50, 10, 1]),
            Proto::Ax2 => Some([15, 35, 45, 14, 1]),
            Proto::Lx => Some([14, 37, 54, 12, 1]),
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Proto::Iq => "IQ",
            Proto::Ax2 => "AX2",
            Proto::Lx => "LX",
            Proto::DaliBroadcast => "DALI Broadcast",
            Proto::Servodan => "DALI-IR",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Family {
    Standard,
    DaliBroadcast,
    DaliBasic,
    DaliComfort,
    Duo,
}

impl Family {
    pub fn is_dali(self) -> bool {
        matches!(self, Family::DaliBroadcast | Family::DaliBasic | Family::DaliComfort)
    }
    pub fn servodan(self) -> bool {
        matches!(self, Family::DaliBasic | Family::DaliComfort)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Ceiling,
    WallSwitch,
    Wall,
    Outdoor,
}

impl Group {
    pub const ALL: [Group; 4] = [Group::Ceiling, Group::Wall, Group::WallSwitch, Group::Outdoor];
    pub fn label(self) -> &'static str {
        match self {
            Group::Ceiling => tr("Deckenmelder", "Ceiling detectors"),
            Group::WallSwitch => tr("Wandschalter-Melder", "Wall switch detectors"),
            Group::Wall => tr("Wandmelder", "Wall detectors"),
            Group::Outdoor => tr("Außenmelder", "Outdoor detectors"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Cmd {
    On,
    Off,
    Auto,
    Pause20s,
    Test,
    VacationalMode,
    Pause60s,
    Lock,
    Unlock,
    LuxLearning,
    TechNext,
    TechReset,
    ModeAuto,
    ModeSemiAuto,
    PetOn,
    PetOff,
    IndicationOff,
    IndicationOn,
    ModeCorridor,
    LightOnOffCh1,
    LightOnOffCh2,
    StatusCh1,
    StatusCh2,
    Channel1,
    Channel2,
    IndicationOnOff,
    PushShort,
    PushLong,
    DimMinusAll,
    DimPlusAll,
    DimMinus,
    DimPlus,
    TestOn,
    TestOff,
    TestExchange,
    LightOnOffAll,
    LightOnOff,
    SaveScene(u8),
    RecallScene(u8),
    FactoryReset,
    BurnInOn,
    BurnInOff,
    AssignZonesStart,
    ChangeZonesStart,
    AssignZone,
    AssignZoneMulti,
    AssignHlk,
    AssignCutOff,
    AssignNext,
    AssignZonesFinish,
    CalibrateLux,
    NightLevel,
    LuxMinus,
    LuxPlus,
    LuxPlusHold,
    LuxMinusHold,
    LuxPlusReleased,
    LuxMinusReleased,
    StatusTime(u8),
    StatusBurnIn,
    StatusLuxLevel,
    StatusMode,
    StatusMinOrOff,
    Status23Zones,
    StatusZone,
    StatusAutoSemi,
    StatusAutoSemiNoZone,
    StatusCalibration,
    StatusVersion,
    StandbyStart,
    StandbyStop,
    StandbyPlus,
    StandbyPlusHold,
    StandbyMinus,
    StandbyMinusHold,
    RfLearn,
    DayLightZone,
    SecZone3,
    SecZone4,
}

impl Cmd {
    /// Button text in the "Bedienung" page.
    pub fn label(self) -> String {
        match self {
            Cmd::Off => tr("6 h aus", "6 h off").into(),
            Cmd::On => tr("6 h ein", "6 h on").into(),
            Cmd::Auto => tr("Automatik", "Automatic").into(),
            Cmd::VacationalMode => tr("Ferienmodus", "Vacation mode").into(),
            Cmd::Test => tr("Testmodus", "Test mode").into(),
            Cmd::TestOn => tr("Test ein", "Test on").into(),
            Cmd::TestOff => tr("Test aus", "Test off").into(),
            Cmd::TestExchange => tr("Test ein/aus", "Test on/off").into(),
            Cmd::PushShort => tr("Taster kurz", "Short press").into(),
            Cmd::PushLong => tr("Taster lang", "Long press").into(),
            Cmd::LightOnOffCh1 => tr("Ein/Aus Kanal 1", "On/Off channel 1").into(),
            Cmd::LightOnOffCh2 => tr("Ein/Aus Kanal 2", "On/Off channel 2").into(),
            Cmd::IndicationOnOff => tr("LED ein/aus", "LED on/off").into(),
            Cmd::Unlock => tr("Entsperren", "Unlock").into(),
            Cmd::Lock => tr("Sperren", "Lock").into(),
            Cmd::ModeAuto => "Auto".into(),
            Cmd::ModeSemiAuto => "Semi-Auto".into(),
            Cmd::LightOnOffAll | Cmd::LightOnOff => tr("Ein/Aus", "On/Off").into(),
            Cmd::DimMinusAll | Cmd::DimMinus => tr("Dimmen −", "Dim −").into(),
            Cmd::DimPlusAll | Cmd::DimPlus => tr("Dimmen +", "Dim +").into(),
            Cmd::FactoryReset => tr("Werkseinstellungen", "Factory settings").into(),
            Cmd::BurnInOn => tr("Einbrennen ein", "Burn-in on").into(),
            Cmd::BurnInOff => tr("Einbrennen aus", "Burn-in off").into(),
            Cmd::RecallScene(n) => trf!("Szene {n}", "Scene {n}"),
            Cmd::SaveScene(n) => trf!("Szene {n} speichern", "Save scene {n}"),
            c => format!("{c:?}"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lux {
    Min,
    Lx(u16),
    Endless,
    Learn,
}

impl Lux {
    pub fn label(self) -> String {
        match self {
            Lux::Min => "Min.".into(),
            Lux::Lx(l) => format!("{l} lx"),
            Lux::Endless => tr("∞ (ohne Lichtmessung)", "∞ (no light measurement)").into(),
            Lux::Learn => tr("Einlernen", "Learn").into(),
        }
    }
    pub fn key(self) -> i32 {
        match self {
            Lux::Min => -1,
            Lux::Lx(l) => l as i32,
            Lux::Endless => -2,
            Lux::Learn => -3,
        }
    }
    pub fn from_key(k: i64) -> Lux {
        match k {
            -1 => Lux::Min,
            -2 => Lux::Endless,
            -3 => Lux::Learn,
            l => Lux::Lx(l.clamp(0, 65535) as u16),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Time {
    Impulse,
    Imp20s,
    Imp60s,
    Sec(u16),
    Min(u16),
    Off,
    On,
}

impl Time {
    pub fn label(self) -> String {
        match self {
            Time::Impulse => tr("Impuls", "Pulse").into(),
            Time::Imp20s => tr("Impuls 20 s", "Pulse 20 s").into(),
            Time::Imp60s => tr("Impuls 60 s", "Pulse 60 s").into(),
            Time::Sec(s) => format!("{s} s"),
            Time::Min(m) => format!("{m} min"),
            Time::Off => tr("Aus", "Off").into(),
            Time::On => tr("Dauernd ein", "Always on").into(),
        }
    }
    pub fn key(self) -> i32 {
        match self {
            Time::Impulse => -1,
            Time::Imp20s => -20,
            Time::Imp60s => -60,
            Time::Sec(s) => 10000 + s as i32,
            Time::Min(m) => m as i32,
            Time::Off => -100,
            Time::On => -101,
        }
    }
    pub fn from_key(k: i64) -> Time {
        match k {
            -1 => Time::Impulse,
            -20 => Time::Imp20s,
            -60 => Time::Imp60s,
            -100 => Time::Off,
            -101 => Time::On,
            k if k >= 10000 => Time::Sec((k - 10000) as u16),
            k => Time::Min(k.max(0) as u16),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sens {
    Min,
    D6,
    D8,
    Max,
    Off,
    S1,
    S2,
    S3,
    S4,
}

impl Sens {
    pub const ALL: [Sens; 9] = [Sens::Min, Sens::D6, Sens::D8, Sens::Max, Sens::Off, Sens::S1, Sens::S2, Sens::S3, Sens::S4];
    pub fn label(self) -> String {
        match self {
            Sens::Min => "40 %",
            Sens::D6 => "60 % (6 m)",
            Sens::D8 => "80 % (8 m)",
            Sens::Max => "Max.",
            Sens::Off => tr("Aus", "Off"),
            Sens::S1 => "Min.",
            Sens::S2 => tr("Niedrig", "Low"),
            Sens::S3 => tr("Hoch", "High"),
            Sens::S4 => "Max.",
        }
        .into()
    }
    pub fn idx(self) -> usize {
        Sens::ALL.iter().position(|s| *s == self).unwrap_or(3)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tech {
    Pir,
    PirOnHfPirOff,
    Hf,
    HfOrPir,
    HfAndPir,
}

impl Tech {
    pub const ALL: [Tech; 5] = [Tech::Pir, Tech::PirOnHfPirOff, Tech::HfAndPir, Tech::HfOrPir, Tech::Hf];
    /// Number of TechNext presses after TechReset (the enum value).
    pub fn steps(self) -> u8 {
        match self {
            Tech::Pir => 0,
            Tech::PirOnHfPirOff => 1,
            Tech::Hf => 2,
            Tech::HfOrPir => 3,
            Tech::HfAndPir => 4,
        }
    }
    pub fn from_steps(n: i64) -> Tech {
        match n {
            1 => Tech::PirOnHfPirOff,
            2 => Tech::Hf,
            3 => Tech::HfOrPir,
            4 => Tech::HfAndPir,
            _ => Tech::Pir,
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Tech::Pir => tr("Robust (PIR)", "Robust (PIR)"),
            Tech::PirOnHfPirOff => tr("Normal (PIR, HF / PIR)", "Normal (PIR, HF / PIR)"),
            Tech::HfAndPir => tr("Sehr robust (HF + PIR)", "Very robust (HF + PIR)"),
            Tech::HfOrPir => tr("Höchste Empfindlichkeit (HF / PIR)", "Highest sensitivity (HF / PIR)"),
            Tech::Hf => tr("Empfindlich (HF)", "Sensitive (HF)"),
        }
    }
    pub fn text(self) -> &'static str {
        match self {
            Tech::Pir => tr("Ein bei PIR, aus ohne PIR", "On with PIR, off without PIR"),
            Tech::PirOnHfPirOff => tr("Ein bei PIR, aus ohne HF und PIR", "On with PIR, off without HF and PIR"),
            Tech::HfAndPir => tr("Ein bei HF und PIR, aus ohne HF oder PIR", "On with HF and PIR, off without HF or PIR"),
            Tech::HfOrPir => tr("Ein bei HF oder PIR", "On with HF or PIR"),
            Tech::Hf => tr("Ein bei HF, aus ohne HF", "On with HF, off without HF"),
        }
    }
    pub fn color(self) -> egui::Color32 {
        use eframe::egui;
        match self {
            Tech::Pir => egui::Color32::from_rgb(0xe0, 0x30, 0x30),
            Tech::PirOnHfPirOff => egui::Color32::from_rgb(0xf0, 0x90, 0x20),
            Tech::HfAndPir => egui::Color32::from_rgb(0xe8, 0xe8, 0xe8),
            Tech::HfOrPir => egui::Color32::from_rgb(0x40, 0xb0, 0x50),
            Tech::Hf => egui::Color32::from_rgb(0x30, 0x70, 0xe0),
        }
    }
}
use eframe::egui;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Room,
    Corridor,
    Auto,
    SemiAuto,
}

impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Mode::Room => tr("Raum", "Room"),
            Mode::Corridor => tr("Korridor", "Corridor"),
            Mode::Auto => "Auto",
            Mode::SemiAuto => "Semi-Auto",
        }
    }
    pub fn text(self) -> &'static str {
        match self {
            Mode::Auto => tr("Automatisch ein/aus, Taster ein/aus", "Automatic on/off, push button on/off"),
            Mode::SemiAuto => tr("Manuell ein, Taster ein/aus", "Manual on, push button on/off"),
            Mode::Corridor => tr("Automatisch ein/aus, Taster nur ein", "Automatic on/off, push button on only"),
            Mode::Room => tr("Raumsteuerung", "Room control"),
        }
    }
    fn key(self) -> i64 {
        self as i64
    }
    fn from_key(k: i64) -> Mode {
        match k {
            0 => Mode::Room,
            1 => Mode::Corridor,
            3 => Mode::SemiAuto,
            _ => Mode::Auto,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Relay {
    Light,
    Hvac,
    CutOff,
}

impl Relay {
    pub fn label(self) -> &'static str {
        match self {
            Relay::Light => tr("Licht Zone 4", "Light zone 4"),
            Relay::Hvac => tr("HLK", "HVAC"),
            Relay::CutOff => "Cut-Off",
        }
    }
}

// ───────────────────────── catalogue ─────────────────────────

pub struct Product {
    pub ty: u8,
    pub art: &'static str,
    pub name: &'static str,
    pub group: Group,
    pub color: u32,
}

impl Product {
    /// `name` for display: the German descriptive words are translated in English
    /// mode ("360° Präsenz Master 30 m" → "360° Presence Master 30 m").
    pub fn display_name(&self) -> String {
        if !crate::i18n::en() {
            return self.name.to_string();
        }
        self.name
            .replace("Präsenz", "Presence")
            .replace("verdeckt", "concealed")
            .replace("Wandmelder", "Wall detector")
            .replace("Außenmelder", "Outdoor detector")
            .replace("Korridor", "Corridor")
            .replace("Mini-Wand", "Mini Wall")
    }
}

/// All detectors of the Universal RC catalogue (Type id, article numbers,
/// a plain description and the group colour).
pub const PRODUCTS: &[Product] = &[
    Product { ty: 30, art: "26003", name: "360° DALI Master 16 m", group: Group::Ceiling, color: 0x812d00 },
    Product { ty: 31, art: "41657", name: "360° DALI Master Basic", group: Group::Ceiling, color: 0x812d00 },
    Product { ty: 32, art: "41751", name: "360° DALI Master Comfort AP", group: Group::Ceiling, color: 0x812d00 },
    Product { ty: 33, art: "41721", name: "360° Präsenz Master Duo 24 m", group: Group::Ceiling, color: 0x0090d7 },
    Product { ty: 0, art: "25475", name: "360° Präsenz Dualtec Master", group: Group::Ceiling, color: 0x0090d7 },
    Product { ty: 3, art: "25466", name: "360° Präsenz Master 30 m", group: Group::Ceiling, color: 0x0090d7 },
    Product { ty: 4, art: "25467", name: "360° Präsenz Master UP 30 m", group: Group::Ceiling, color: 0x0090d7 },
    Product { ty: 5, art: "25456", name: "360° Präsenz Master 16 m", group: Group::Ceiling, color: 0x0090d7 },
    Product { ty: 6, art: "25457", name: "360° Präsenz Master UP 16 m", group: Group::Ceiling, color: 0x0090d7 },
    Product { ty: 7, art: "25451", name: "360° Präsenz Master PF 16 m", group: Group::Ceiling, color: 0x0090d7 },
    Product { ty: 8, art: "25463", name: "360° Präsenz Master PF UP 16 m", group: Group::Ceiling, color: 0x0090d7 },
    Product { ty: 10, art: "25465", name: "360° Präsenz UP 30 m", group: Group::Ceiling, color: 0x0090d7 },
    Product { ty: 9, art: "25470", name: "360° Präsenz 30 m", group: Group::Ceiling, color: 0x0090d7 },
    Product { ty: 11, art: "25450", name: "360° Plus Präsenz 16 m", group: Group::Ceiling, color: 0x0090d7 },
    Product { ty: 12, art: "25460", name: "360° Plus Präsenz UP 16 m", group: Group::Ceiling, color: 0x0090d7 },
    Product { ty: 14, art: "25471", name: "Präsenz verdeckt DA", group: Group::Ceiling, color: 0x0090d7 },
    Product { ty: 13, art: "25478", name: "Präsenz verdeckt", group: Group::Ceiling, color: 0x0090d7 },
    Product { ty: 15, art: "25170", name: "360° Präsenz EB", group: Group::Ceiling, color: 0x0090d7 },
    Product { ty: 36, art: "25468", name: "360° Präsenz 24 V, 16 m", group: Group::Ceiling, color: 0x0090d7 },
    Product { ty: 19, art: "25050", name: "360° Premium AP", group: Group::Ceiling, color: 0x0069b3 },
    Product { ty: 17, art: "25060", name: "360° Premium UP", group: Group::Ceiling, color: 0x0069b3 },
    Product { ty: 18, art: "25065", name: "360° Premium UP rund", group: Group::Ceiling, color: 0x0069b3 },
    Product { ty: 20, art: "25000", name: "360° Plus", group: Group::Ceiling, color: 0x0069b3 },
    Product { ty: 21, art: "25340", name: "360° Plus UP", group: Group::Ceiling, color: 0x0069b3 },
    Product { ty: 22, art: "25005", name: "360° Korridor", group: Group::Ceiling, color: 0x0069b3 },
    Product { ty: 16, art: "25480", name: "360° Mini", group: Group::Ceiling, color: 0x0069b3 },
    Product { ty: 37, art: "25500", name: "360° Plus 24 V, 16 m", group: Group::Ceiling, color: 0x0069b3 },
    Product { ty: 34, art: "25380", name: "180° Präsenz Master", group: Group::WallSwitch, color: 0x4faee4 },
    Product { ty: 35, art: "25384", name: "180° Zero Standby", group: Group::WallSwitch, color: 0x4faee4 },
    Product { ty: 24, art: "25210", name: "300° Präsenz UP", group: Group::Wall, color: 0x4faee4 },
    Product { ty: 23, art: "25395", name: "300° Präsenz UP Max", group: Group::Wall, color: 0x4faee4 },
    Product { ty: 28, art: "25100", name: "300° Wandmelder IR", group: Group::Wall, color: 0x4faee4 },
    Product { ty: 26, art: "25230", name: "300° UP IP55", group: Group::Wall, color: 0x4faee4 },
    Product { ty: 27, art: "25235", name: "300° AP IP55", group: Group::Wall, color: 0x4faee4 },
    Product { ty: 25, art: "25290", name: "300° UP", group: Group::Wall, color: 0x4faee4 },
    Product { ty: 29, art: "25490", name: "300° Mini-Wand", group: Group::Wall, color: 0x4faee4 },
    Product { ty: 38, art: "25393", name: "300° Präsenz UP PMI", group: Group::Wall, color: 0x4faee4 },
    Product { ty: 39, art: "26250", name: "Außenmelder 2100 IR", group: Group::Outdoor, color: 0x01737e },
    Product { ty: 2, art: "26450", name: "Außenmelder 3100", group: Group::Outdoor, color: 0x01737e },
    Product { ty: 40, art: "24110", name: "Außenmelder 3100 24 V", group: Group::Outdoor, color: 0x01737e },
    Product { ty: 1, art: "26550 · 26560 · 26570", name: "Außenmelder 4000 (120/240/300)", group: Group::Outdoor, color: 0x01737e },
];

pub fn product(ty: u8) -> &'static Product {
    PRODUCTS.iter().find(|p| p.ty == ty).unwrap_or(&PRODUCTS[0])
}

/// What one product type supports (ProductManager.CreateInstance).
pub struct Caps {
    pub family: Family,
    pub proto: Proto,
    pub cmds: Vec<Cmd>,
    pub lux: Vec<Lux>,
    pub sens: Vec<Sens>,
    pub time: Vec<Time>,
    pub standby: Vec<Time>,
    pub channels: u8,
}

impl Caps {
    pub fn has(&self, c: Cmd) -> bool {
        self.cmds.contains(&c)
    }
}

fn mins(v: &[u16]) -> Vec<Time> {
    v.iter().map(|m| Time::Min(*m)).collect()
}

pub fn caps(ty: u8) -> Caps {
    use Cmd::*;
    let l14: Vec<Lux> = [Lux::Learn, Lux::Min].into_iter().chain([25, 50, 75, 100, 150, 200, 250, 300, 400, 500, 800, 2000].map(Lux::Lx)).collect();
    let l5 = vec![Lux::Learn, Lux::Min, Lux::Lx(50), Lux::Lx(150), Lux::Lx(2000)];
    let s4 = vec![Sens::Min, Sens::D6, Sens::D8, Sens::Max];
    let t10: Vec<Time> = [Time::Imp20s, Time::Imp60s, Time::Sec(10), Time::Sec(30)].into_iter().chain(mins(&[1, 2, 4, 6, 10, 20])).collect();
    let t9: Vec<Time> = t10.iter().copied().filter(|t| *t != Time::Min(4)).collect();
    let cstd = vec![Test, Auto, Off, On, Unlock, VacationalMode];
    let with = |extra: &[Cmd]| {
        let mut v = cstd.clone();
        v.extend_from_slice(extra);
        v
    };
    let std = |proto, cmds, lux, time| Caps { family: Family::Standard, proto, cmds, lux, sens: s4.clone(), time, standby: vec![], channels: 1 };
    let servo_lux: Vec<Lux> = [100, 200, 300, 400, 500, 600, 700, 800, 900, 1000].map(Lux::Lx).to_vec();
    let servo_time: Vec<Time> = mins(&[5, 10, 15, 30, 45, 60]).into_iter().chain([Time::On]).collect();
    let servo_standby: Vec<Time> = [Time::Off].into_iter().chain(servo_time.iter().copied()).collect();
    let basic_cmds = vec![
        DimMinus, DimPlus, DimMinusAll, DimPlusAll, Test, LightOnOffAll, LightOnOff, Auto, FactoryReset, BurnInOn, BurnInOff, AssignZonesStart, ChangeZonesStart, AssignZone, AssignNext, AssignZonesFinish, LuxPlus, LuxPlusHold,
        LuxPlusReleased, LuxMinus, LuxMinusHold, LuxMinusReleased, StatusTime(1), StatusTime(4), StatusLuxLevel, StatusBurnIn, StatusMode, StatusMinOrOff, Status23Zones, StatusZone, StatusAutoSemi, StatusVersion,
    ];
    match ty {
        0 => std(Proto::Ax2, with(&[ModeAuto, ModeSemiAuto, TechNext, TechReset]), l14, t10),
        1 => std(Proto::Ax2, with(&[PetOn, PetOff]), l5, t9),
        3..=12 | 23 | 38 => std(Proto::Ax2, cstd, l5, t9),
        34 => std(Proto::Iq, with(&[ModeAuto, ModeSemiAuto, ModeCorridor, IndicationOff, IndicationOn]), l14, t10),
        35 => Caps {
            family: Family::Standard,
            proto: Proto::Iq,
            cmds: vec![Test, Auto, Off, On, Unlock, IndicationOff, IndicationOn],
            lux: vec![],
            sens: s4.clone(),
            time: [Time::Sec(10), Time::Sec(30)].into_iter().chain(mins(&[1, 2, 4, 6, 20])).collect(),
            standby: vec![],
            channels: 1,
        },
        30 => Caps {
            family: Family::DaliBroadcast,
            proto: Proto::DaliBroadcast,
            cmds: vec![DimMinusAll, DimPlusAll, LuxMinus, LuxPlus, Test, ModeAuto, ModeSemiAuto, LightOnOffAll, Unlock],
            lux: l14,
            sens: vec![],
            time: mins(&[1, 5, 15, 30]),
            standby: [Time::Off].into_iter().chain(mins(&[1, 5, 10, 15, 30, 60])).chain([Time::On]).collect(),
            channels: 1,
        },
        31 => Caps {
            family: Family::DaliBasic,
            proto: Proto::Servodan,
            cmds: basic_cmds,
            lux: servo_lux,
            sens: vec![Sens::Off, Sens::S1, Sens::S2, Sens::S3, Sens::S4],
            time: servo_time,
            standby: servo_standby,
            channels: 1,
        },
        32 => {
            let mut cmds = basic_cmds;
            cmds.extend((1..=4).map(SaveScene));
            cmds.extend((1..=4).map(RecallScene));
            cmds.extend([CalibrateLux, StatusTime(2), StatusTime(3), StatusCalibration]);
            Caps {
                family: Family::DaliComfort,
                proto: Proto::Servodan,
                cmds,
                lux: servo_lux,
                sens: vec![Sens::Off, Sens::S1, Sens::S2, Sens::S3, Sens::S4],
                time: servo_time,
                standby: servo_standby,
                channels: 1,
            }
        }
        33 => Caps {
            family: Family::Duo,
            proto: Proto::Servodan,
            cmds: vec![TestOn, TestOff, PushLong, LightOnOffCh1, LightOnOffCh2, IndicationOnOff, FactoryReset, StatusCh1, StatusCh2, Channel1, Channel2, Unlock, Lock],
            lux: [Lux::Learn].into_iter().chain([20, 50, 100, 200, 300, 400, 500, 700, 1000].map(Lux::Lx)).chain([Lux::Endless]).collect(),
            sens: vec![],
            time: [Time::Impulse].into_iter().chain(mins(&[2, 5, 10, 15, 30, 60])).collect(),
            standby: vec![],
            channels: 2,
        },
        // 2, 13-22, 24-29, 36, 37, 39, 40
        _ => std(Proto::Lx, cstd, l5, t9),
    }
}

// ───────────────────────── settings ─────────────────────────

#[derive(Clone, Debug, PartialEq)]
pub struct StdSettings {
    pub sens: Option<Sens>,
    pub lux1: Option<Lux>,
    pub lux2: Option<Lux>,
    pub time1: Time,
    pub time2: Option<Time>,
    pub standby: Option<Time>,
    pub tech: Option<Tech>,
    pub mode: Option<Mode>,
    pub pet: Option<bool>,
    pub led: Option<bool>,
    pub ext_on_only: Option<bool>,
    pub eco: Option<bool>,
}

impl StdSettings {
    /// StandardSettings.GetDefaultSettings, then the slider fallbacks.
    pub fn defaults(c: &Caps) -> Self {
        let mut s = StdSettings { sens: Some(Sens::Max), lux1: Some(Lux::Lx(2000)), lux2: None, time1: Time::Min(2), time2: None, standby: None, tech: Some(Tech::Pir), mode: Some(Mode::Auto), pet: None, led: None, ext_on_only: None, eco: None };
        if c.family == Family::Duo {
            s.lux1 = Some(Lux::Lx(200));
            s.lux2 = Some(Lux::Lx(200));
            s.time2 = Some(Time::Min(2));
            s.sens = None;
        }
        if c.family == Family::DaliBroadcast {
            s.time1 = pick(&c.time, &[Time::Min(2), Time::Min(5)]);
            s.standby = Some(pick(&c.standby, &[Time::Off, Time::Min(5)]));
            s.sens = None;
        }
        if !c.time.contains(&s.time1) {
            s.time1 = pick(&c.time, &[Time::Min(2), Time::Min(5)]);
        }
        if let Some(l) = s.lux1 {
            if !c.lux.is_empty() && !c.lux.contains(&l) {
                s.lux1 = c.lux.last().copied();
            }
        }
        s
    }
}

/// Init(list, preferred): first preferred value in the list, otherwise the last list item.
pub fn pick(list: &[Time], pref: &[Time]) -> Time {
    pref.iter().find(|p| list.contains(p)).copied().or(list.last().copied()).unwrap_or(Time::Min(2))
}

#[derive(Clone, Debug, PartialEq)]
pub struct DaliSettings {
    pub function: Mode,
    pub relay: Relay,
    pub sectors: bool,
    pub sens: [Sens; 4],
    pub dlc_active: bool,
    pub zones3: bool,
    pub group_semi: bool,
    pub zone3_semi: bool,
    pub zone4_semi: bool,
    pub min_illum: bool,
    pub lux: Lux,
    pub lux_max: Lux,
    pub light: Time,
    pub standby: Time,
    pub hvac: Time,
    pub cutoff: Time,
    pub standby_pct: u8,
    pub night_presence: u8,
    pub night_absence: u8,
    pub night_absence_standby_timer: bool,
    pub r11: bool,
    pub lux_zone: [u16; 3],
}

impl Default for DaliSettings {
    /// ComfortSettings.GetComfortDefaultSettings.
    fn default() -> Self {
        DaliSettings {
            function: Mode::Room,
            relay: Relay::Light,
            sectors: false,
            sens: [Sens::S4; 4],
            dlc_active: true,
            zones3: false,
            group_semi: false,
            zone3_semi: false,
            zone4_semi: false,
            min_illum: true,
            lux: Lux::Lx(300),
            lux_max: Lux::Lx(300),
            light: Time::Min(15),
            standby: Time::Min(10),
            hvac: Time::Min(30),
            cutoff: Time::Min(60),
            standby_pct: 10,
            night_presence: 10,
            night_absence: 10,
            night_absence_standby_timer: false,
            r11: false,
            lux_zone: [0; 3],
        }
    }
}

// ───────────────────────── encoding: standard RC3 ─────────────────────────

fn std_cmd_code(c: Cmd) -> Option<u8> {
    use Cmd::*;
    Some(match c {
        On => 1,
        Off => 2,
        Auto => 3,
        Pause20s => 4,
        Test => 5,
        IndicationOn => 6,
        VacationalMode => 7,
        Pause60s => 8,
        Lock => 9,
        Unlock => 10,
        LuxLearning => 11,
        TechNext | IndicationOff => 12,
        TechReset | ModeCorridor => 13,
        ModeAuto | PetOn => 14,
        ModeSemiAuto | PetOff => 15,
        _ => return None,
    })
}

pub fn std_lux_code(l: Lux) -> u8 {
    match l {
        Lux::Lx(50) => 2,
        Lux::Lx(150) => 3,
        Lux::Lx(2000) => 4,
        Lux::Lx(25) => 5,
        Lux::Lx(75) => 6,
        Lux::Lx(100) => 7,
        Lux::Lx(200) => 8,
        Lux::Lx(250) => 9,
        Lux::Lx(300) => 10,
        Lux::Lx(400) => 11,
        Lux::Lx(500) => 12,
        Lux::Lx(800) => 13,
        _ => 1,
    }
}

pub fn std_sens_code(s: Sens) -> u8 {
    match s {
        Sens::D6 => 2,
        Sens::D8 => 3,
        Sens::Max => 4,
        _ => 1,
    }
}

pub fn std_time_code(t: Time) -> u8 {
    match t {
        Time::Sec(10) => 2,
        Time::Sec(30) => 3,
        Time::Min(1) => 4,
        Time::Min(2) => 5,
        Time::Min(6) => 6,
        Time::Min(10) => 7,
        Time::Min(20) => 8,
        Time::Min(4) => 9,
        _ => 1,
    }
}

fn rc3_word(steps: &mut Vec<Step>, w: u16) {
    steps.push(Step::Write(RC3_TRANSMIT, vec![(w >> 8) as u8, w as u8, RC3_REPEAT]));
    steps.push(Step::Wait(RC3_WAIT_MS));
}

fn rc3_cmd(steps: &mut Vec<Step>, c: Cmd) {
    if let Some(code) = std_cmd_code(c) {
        rc3_word(steps, (code as u16) << 12);
    }
}

fn set_protocol(steps: &mut Vec<Step>, p: Proto) {
    if let Some(t) = p.timing() {
        let mut v = RC3_PAUSE_MS.to_be_bytes().to_vec();
        v.extend_from_slice(&t);
        steps.push(Step::Write(RC3_CONFIG, v));
    }
}

pub fn config_word(lux: Lux, sens: Sens, time: Time) -> u16 {
    (std_lux_code(lux) as u16) << 8 | (std_sens_code(sens) as u16) << 4 | std_time_code(time) as u16
}

// ───────────────────────── encoding: DALI ─────────────────────────

fn dali_tx(steps: &mut Vec<Step>, ty: u8, cc: u8, data: &[u8], wait_per_byte: u64) {
    let mut v = vec![ty, cc];
    v.extend_from_slice(data);
    steps.push(Step::Write(pr::DALI_TRANSMIT, v));
    steps.push(Step::Wait(wait_per_byte * data.len() as u64));
}

fn bc_cmd_value(c: Cmd) -> Option<u8> {
    use Cmd::*;
    Some(match c {
        LuxLearning => 1,
        DimPlusAll | LuxPlus => 2,
        DimMinusAll | LuxMinus => 3,
        Unlock => 4,
        Test => 5,
        ModeAuto => 8,
        ModeSemiAuto => 12,
        LightOnOffAll => 13,
        Lock => 15,
        _ => return None,
    })
}

pub fn bc_lux(l: Lux) -> u8 {
    match l {
        Lux::Min => 32,
        Lux::Lx(25) => 36,
        Lux::Lx(50) => 33,
        Lux::Lx(75) => 37,
        Lux::Lx(100) => 16,
        Lux::Lx(150) => 34,
        Lux::Lx(200) => 38,
        Lux::Lx(250) => 39,
        Lux::Lx(300) => 17,
        Lux::Lx(400) => 40,
        Lux::Lx(500) => 18,
        Lux::Lx(800) => 19,
        Lux::Lx(2000) => 35,
        _ => 127,
    }
}

pub fn bc_time(t: Time) -> u8 {
    match t {
        Time::Min(1) => 20,
        Time::Min(5) => 21,
        Time::Min(15) => 22,
        Time::Min(30) => 23,
        _ => 127,
    }
}

pub fn bc_standby(t: Time) -> u8 {
    match t {
        Time::Off => 24,
        Time::Min(1) => 25,
        Time::Min(5) => 26,
        Time::Min(10) => 27,
        Time::Min(15) => 28,
        Time::Min(30) => 29,
        Time::Min(60) => 30,
        Time::On => 31,
        _ => 127,
    }
}

pub fn sd_lux(l: Lux) -> u8 {
    match l {
        Lux::Lx(100) => 38,
        Lux::Lx(200) => 39,
        Lux::Lx(300) => 40,
        Lux::Lx(400) => 41,
        Lux::Lx(600) => 42,
        Lux::Lx(800) => 43,
        Lux::Lx(1000) => 44,
        Lux::Lx(2000) => 108,
        Lux::Lx(500) => 112,
        Lux::Lx(700) => 113,
        Lux::Lx(900) => 114,
        _ => 127,
    }
}

pub fn sd_time(t: Time) -> u8 {
    match t {
        Time::Off => 74,
        Time::Min(5) => 45,
        Time::Min(10) => 46,
        Time::Min(15) => 47,
        Time::Min(30) => 48,
        Time::Min(45) => 49,
        Time::Min(60) => 50,
        Time::On => 51,
        _ => 127,
    }
}

pub fn sd_sens(s: Sens) -> u8 {
    match s {
        Sens::Off => 74,
        Sens::S1 => 72,
        Sens::S2 => 71,
        Sens::S3 => 70,
        _ => 69,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum SdType {
    Plain = 0,
    Block = 1,
    App = 2,
    Fast = 3,
}

/// Servodan command bytes before the zone patch and the 0x80 marker.
fn sd_cmd(c: Cmd) -> Option<(Vec<u8>, SdType)> {
    use Cmd::*;
    let app = |v: &[u8]| Some((v.to_vec(), SdType::App));
    let fast = |v: &[u8]| Some((v.to_vec(), SdType::Fast));
    match c {
        Auto => app(&[36, 33, 75]),
        Test => app(&[36, 33, 37]),
        DimMinusAll => app(&[30]),
        DimPlusAll => app(&[31]),
        DimMinus => app(&[24, 30]),
        DimPlus => app(&[24, 31]),
        LightOnOffAll => app(&[28]),
        LightOnOff => app(&[24, 28]),
        SaveScene(n) => app(&[98 + n]),
        RecallScene(n) => app(&[90 + n]),
        FactoryReset => app(&[55]),
        BurnInOn => app(&[57]),
        BurnInOff => app(&[56]),
        Lock | StandbyStop | AssignZonesFinish => app(&[33]),
        RfLearn => app(&[18]),
        AssignZonesStart => app(&[34]),
        ChangeZonesStart => app(&[1]),
        AssignZone | DayLightZone => app(&[24]),
        SecZone3 => app(&[25]),
        SecZone4 => app(&[26]),
        AssignZoneMulti => app(&[109]),
        AssignHlk => app(&[14, 24]),
        AssignCutOff => app(&[14, 26]),
        AssignNext => app(&[2]),
        CalibrateLux => app(&[66]),
        NightLevel => app(&[27]),
        LuxMinus => fast(&[104, 69, 105]),
        LuxPlus => fast(&[104, 69, 106]),
        LuxMinusHold => fast(&[105; 5]),
        LuxPlusHold => fast(&[106; 5]),
        LuxPlusReleased | LuxMinusReleased => app(&[107]),
        StandbyMinus => fast(&[76]),
        StandbyPlus => fast(&[77]),
        StandbyMinusHold => fast(&[30; 5]),
        StandbyPlusHold => fast(&[31; 5]),
        StandbyStart => Some((vec![0, 158], SdType::App)),
        StatusVersion => app(&[121]),
        StatusTime(n) => app(&[17, 12, 23 + n]),
        StatusBurnIn => app(&[17, 16]),
        StatusLuxLevel => app(&[17, 13]),
        StatusMode => app(&[17, 14]),
        StatusMinOrOff => app(&[17, 23]),
        Status23Zones => app(&[17, 19]),
        StatusZone => app(&[17, 24]),
        StatusAutoSemi => app(&[17, 103, 24]),
        StatusAutoSemiNoZone => app(&[17, 103]),
        StatusCalibration => Some((vec![17, 22], SdType::Plain)),
        _ => None,
    }
}

/// Zone patch: first 24 → 23+zone, first 69 → 68+zone, first 109 → 108+zone.
pub fn zone_patch(v: &mut [u8], zone: u8) {
    if zone == 0 {
        return;
    }
    for (from, base) in [(24u8, 23u8), (69, 68), (109, 108)] {
        if let Some(b) = v.iter_mut().find(|b| **b == from) {
            *b = base + zone;
        }
    }
}

fn sd_send(steps: &mut Vec<Step>, data: &[u8], ty: SdType) {
    let v: Vec<u8> = data.iter().map(|b| b | 0x80).collect();
    let wait = if ty == SdType::Fast { 10 } else { 100 };
    dali_tx(steps, ty as u8, CC_SERVODAN, &v, wait);
}

fn extended(steps: &mut Vec<Step>, opcode: u8, data: &[u8]) {
    dali_tx(steps, 3, CC_SERVODAN, &[206, 254], 0);
    let mut v = vec![opcode, 0, data.len() as u8];
    v.extend_from_slice(data);
    let mut w = vec![3, CC_EXTENDED];
    w.extend(v);
    steps.push(Step::Write(pr::DALI_TRANSMIT, w));
    steps.push(Step::Wait(400));
}

// Duo (two-channel Servodan, customer 130, telegram type 0)
fn duo_bytes(c: Cmd) -> Option<&'static [u8]> {
    use Cmd::*;
    Some(match c {
        LightOnOffCh1 => &[1],
        LightOnOffCh2 => &[2],
        IndicationOnOff => &[3],
        Channel1 => &[16],
        Channel2 => &[17],
        StatusCh1 => &[18],
        StatusCh2 => &[19],
        TestOn => &[28],
        TestOff => &[28, 0],
        PushShort => &[29],
        PushLong => &[30],
        FactoryReset => &[31],
        Unlock => &[0, 0, 0],
        Lock => &[0],
        _ => return None,
    })
}

pub fn duo_lux(l: Lux) -> u8 {
    match l {
        Lux::Learn => 9,
        Lux::Lx(20) => 4,
        Lux::Lx(50) => 5,
        Lux::Lx(100) => 6,
        Lux::Lx(200) => 7,
        Lux::Lx(300) => 8,
        Lux::Lx(400) => 11,
        Lux::Lx(500) => 12,
        Lux::Lx(700) => 13,
        Lux::Lx(1000) => 14,
        _ => 15,
    }
}

pub fn duo_time(t: Time) -> u8 {
    match t {
        Time::Min(2) => 21,
        Time::Min(5) => 22,
        Time::Min(10) => 23,
        Time::Min(15) => 24,
        Time::Min(30) => 25,
        Time::Min(60) => 26,
        _ => 20,
    }
}

fn duo_send(steps: &mut Vec<Step>, data: &[u8]) {
    dali_tx(steps, 0, CC_SERVODAN, data, 200);
}

// ───────────────────────── public send builders ─────────────────────────

/// Product.SendCommand(cmd, zone).
pub fn command_steps(ty: u8, c: Cmd, zone: u8) -> Vec<Step> {
    let caps = caps(ty);
    let mut s = Vec::new();
    match caps.family {
        Family::Standard => {
            set_protocol(&mut s, caps.proto);
            if matches!(c, Cmd::Test | Cmd::LightOnOffAll | Cmd::VacationalMode) && caps.has(Cmd::Unlock) {
                rc3_cmd(&mut s, Cmd::Unlock);
            }
            rc3_cmd(&mut s, c);
        }
        Family::DaliBroadcast => {
            if matches!(c, Cmd::Test | Cmd::CalibrateLux | Cmd::TestOn | Cmd::AssignZonesStart | Cmd::ChangeZonesStart | Cmd::ModeAuto | Cmd::ModeSemiAuto | Cmd::SaveScene(_)) && caps.has(Cmd::Unlock) {
                dali_tx(&mut s, 0, CC_BROADCAST, &[4], 100);
            }
            if let Some(v) = bc_cmd_value(c) {
                dali_tx(&mut s, 0, CC_BROADCAST, &[v], 100);
            }
        }
        Family::DaliBasic | Family::DaliComfort => {
            let c = if caps.family == Family::DaliBasic && c == Cmd::StatusAutoSemi { Cmd::StatusAutoSemiNoZone } else { c };
            if let Some((mut v, ty)) = sd_cmd(c) {
                zone_patch(&mut v, zone);
                sd_send(&mut s, &v, ty);
            }
        }
        Family::Duo => {
            if matches!(c, Cmd::TestOn | Cmd::FactoryReset) {
                duo_send(&mut s, &[0, 0, 0]);
                s.push(Step::Wait(3000));
            }
            if let Some(v) = duo_bytes(c) {
                duo_send(&mut s, v);
            }
        }
    }
    s
}

/// Sequence of commands sent one after the other (e.g. RfLearn + DayLightZone).
pub fn commands_steps(ty: u8, cmds: &[(Cmd, u8)]) -> Vec<Step> {
    cmds.iter().flat_map(|(c, z)| command_steps(ty, *c, *z)).collect()
}

/// Standard / broadcast / Duo SendConfiguration.
pub fn std_config_steps(ty: u8, st: &StdSettings) -> Vec<Step> {
    let caps = caps(ty);
    let mut s = Vec::new();
    match caps.family {
        Family::Standard => {
            s.push(Step::Write(pr::CONTROL_POINT, pr::SEQ_START.to_vec()));
            set_protocol(&mut s, caps.proto);
            let lx = caps.proto == Proto::Lx;
            let unlock200 = |s: &mut Vec<Step>| {
                s.push(Step::Write(RC3_TRANSMIT, vec![(10u16 << 12 >> 8) as u8, 0, RC3_REPEAT]));
                s.push(Step::Wait(200));
            };
            if caps.has(Cmd::Unlock) {
                unlock200(&mut s);
            }
            if let (Some(l), Some(se)) = (st.lux1, st.sens) {
                rc3_word(&mut s, config_word(l, se, st.time1));
            }
            let mode_cmd = match st.mode {
                Some(Mode::Corridor) => Some(Cmd::ModeCorridor),
                Some(Mode::Auto) => Some(Cmd::ModeAuto),
                Some(Mode::SemiAuto) => Some(Cmd::ModeSemiAuto),
                _ => None,
            };
            if let Some(m) = mode_cmd.filter(|m| caps.has(*m)) {
                s.push(Step::Wait(1000));
                if lx {
                    unlock200(&mut s);
                }
                rc3_cmd(&mut s, m);
            }
            if let Some(on) = st.led.filter(|_| caps.has(Cmd::IndicationOn)) {
                s.push(Step::Wait(1000));
                rc3_cmd(&mut s, if on { Cmd::IndicationOn } else { Cmd::IndicationOff });
            }
            if let Some(on) = st.pet.filter(|_| caps.has(Cmd::PetOn)) {
                s.push(Step::Wait(1000));
                rc3_cmd(&mut s, if on { Cmd::PetOn } else { Cmd::PetOff });
            }
            if let Some(t) = st.tech.filter(|_| caps.has(Cmd::TechNext)) {
                s.push(Step::Wait(1000));
                rc3_cmd(&mut s, Cmd::TechReset);
                for _ in 0..t.steps() {
                    rc3_cmd(&mut s, Cmd::TechNext);
                }
            }
            let tail = match (st.time1, st.lux1) {
                (Time::Imp20s, _) => vec![Cmd::Pause20s],
                (Time::Imp60s, _) => vec![Cmd::Pause60s],
                _ => vec![],
            }
            .into_iter()
            .chain(if st.lux1 == Some(Lux::Learn) { Some(Cmd::LuxLearning) } else { None });
            for c in tail {
                s.push(Step::Wait(1000));
                if lx {
                    unlock200(&mut s);
                }
                rc3_cmd(&mut s, c);
            }
            s.push(Step::Write(pr::CONTROL_POINT, pr::SEQ_STOP.to_vec()));
        }
        Family::DaliBroadcast => {
            dali_tx(&mut s, 0, CC_BROADCAST, &[4], 100);
            if let Some(m) = st.mode {
                s.push(Step::Wait(500));
                dali_tx(&mut s, 0, CC_BROADCAST, &[if m == Mode::SemiAuto { 12 } else { 8 }], 100);
            }
            s.push(Step::Wait(2000));
            let mut l = bc_lux(st.lux1.unwrap_or(Lux::Lx(100)));
            if l == 127 {
                l = 16;
            }
            let mut t = bc_time(st.time1);
            if t == 127 {
                t = 22;
            }
            let mut sb = bc_standby(st.standby.unwrap_or(Time::Min(15)));
            if sb == 127 {
                sb = 28;
            }
            dali_tx(&mut s, 0, CC_BROADCAST, &[l, t, sb], 100);
            s.push(Step::Wait(300));
            if st.lux1 == Some(Lux::Learn) {
                s.push(Step::Wait(500));
                dali_tx(&mut s, 0, CC_BROADCAST, &[1], 100);
            }
        }
        Family::Duo => {
            s.push(Step::Write(pr::CONTROL_POINT, pr::SEQ_START.to_vec()));
            duo_send(&mut s, &[0, 0, 0]);
            s.push(Step::Wait(3000));
            duo_send(&mut s, &[16]);
            duo_send(&mut s, &[duo_lux(st.lux1.unwrap_or(Lux::Lx(200)))]);
            duo_send(&mut s, &[duo_time(st.time1)]);
            duo_send(&mut s, &[17]);
            duo_send(&mut s, &[duo_time(st.time2.unwrap_or(Time::Min(2)))]);
            duo_send(&mut s, &[duo_lux(st.lux2.unwrap_or(Lux::Lx(200)))]);
            duo_send(&mut s, &[0]);
            s.push(Step::Write(pr::CONTROL_POINT, pr::SEQ_STOP.to_vec()));
        }
        _ => {}
    }
    s
}

/// The 13-byte configuration block (before the 0x80 marker).
pub fn dali_block(basic: bool, d: &DaliSettings) -> [u8; 13] {
    let nc = 127u8;
    let semi = |s: bool, a: u8| if s { a + 1 } else { a };
    [
        if basic { nc } else if d.function == Mode::Corridor { 79 } else { 78 },
        if basic {
            nc
        } else {
            match d.relay {
                Relay::Hvac => 80,
                Relay::Light => 81,
                Relay::CutOff => 82,
            }
        },
        if basic { nc } else if d.zones3 { 61 } else { 60 },
        sd_lux(d.lux),
        sd_lux(d.lux_max),
        sd_time(d.light),
        if basic { nc } else { sd_time(d.hvac) },
        if basic { nc } else { sd_time(d.cutoff) },
        sd_time(d.standby),
        if d.min_illum { 68 } else { 67 },
        semi(d.group_semi, 83),
        if basic { nc } else { semi(d.zone3_semi, 85) },
        if basic { nc } else { semi(d.zone4_semi, 87) },
    ]
}

/// Servodan Basic/Comfort SendConfiguration.
pub fn dali_config_steps(ty: u8, d: &DaliSettings) -> Vec<Step> {
    let basic = caps(ty).family == Family::DaliBasic;
    let mut s = vec![Step::Write(pr::CONTROL_POINT, pr::SEQ_START.to_vec())];
    if !d.sectors || basic {
        sd_send(&mut s, &[95, sd_sens(d.sens[0])], SdType::App);
    } else {
        for (i, k) in [96u8, 97, 98].into_iter().enumerate() {
            sd_send(&mut s, &[k, sd_sens(d.sens[i + 1])], SdType::App);
        }
    }
    sd_send(&mut s, &dali_block(basic, d), SdType::Block);
    if d.r11 {
        for (f, v) in [(1u8, d.night_absence), (0, d.night_presence), (2, d.standby_pct), (3, if d.dlc_active { 0 } else { 1 }), (5, 2)] {
            extended(&mut s, 3, &[f, v]);
        }
    }
    s.push(Step::Write(pr::CONTROL_POINT, pr::SEQ_STOP.to_vec()));
    s
}

/// Lux at desk for zones 1..3 with a value > 0 (extended opcode 2).
pub fn lux_at_desk_steps(values: [u16; 3]) -> Vec<Step> {
    let mut s = Vec::new();
    for (i, v) in values.iter().enumerate() {
        if *v > 0 {
            extended(&mut s, 2, &[i as u8 + 1, (*v & 0xff) as u8, (*v >> 8) as u8]);
        }
    }
    s
}

/// Lux-sensor calibration of the adapter: correction in % (−30..+30) ↔ per-mille factor.
pub fn cal_from_raw(raw: u16) -> i32 {
    ((raw as i32 - 1000) / 10).clamp(-30, 30)
}
pub fn cal_to_raw(pct: i32) -> u16 {
    (1000 + 10 * pct.clamp(-30, 30)) as u16
}

// ───────────────────────── quick configuration ─────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Situation {
    Outdoor,
    Garage,
    Staircase,
    Office,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lamp {
    Fluorescent,
    Bulb,
    Led,
    Impulse,
}

impl Situation {
    pub const ALL: [Situation; 4] = [Situation::Outdoor, Situation::Garage, Situation::Staircase, Situation::Office];
    pub fn label(self) -> &'static str {
        match self {
            Situation::Outdoor => tr("Außen", "Outdoor"),
            Situation::Garage => tr("Garage", "Garage"),
            Situation::Staircase => tr("Treppenhaus", "Staircase"),
            Situation::Office => tr("Büro", "Office"),
        }
    }
}

impl Lamp {
    pub const ALL: [Lamp; 4] = [Lamp::Fluorescent, Lamp::Bulb, Lamp::Led, Lamp::Impulse];
    pub fn label(self) -> &'static str {
        match self {
            Lamp::Fluorescent => tr("Leuchtstofflampe", "Fluorescent lamp"),
            Lamp::Bulb => tr("Glühlampe / Halogen", "Incandescent / halogen"),
            Lamp::Led => "LED",
            Lamp::Impulse => tr("Impuls (Treppenlicht-Automat)", "Pulse (staircase timer)"),
        }
    }
}

/// Presets: writes the preset into the settings (PresetsModel).
pub fn apply_preset(ty: u8, st: &mut StdSettings, sit: Situation, lamp: Lamp) {
    let c = caps(ty);
    let art = product(ty).art;
    let wall_switch = art == "25380" || art == "25384";
    let time = match (sit, lamp) {
        (_, Lamp::Impulse) => Time::Imp20s,
        (_, Lamp::Fluorescent) => Time::Min(6),
        (Situation::Outdoor, Lamp::Bulb) => Time::Min(1),
        (Situation::Outdoor, Lamp::Led) => Time::Sec(30),
        (Situation::Staircase, _) => Time::Min(1),
        _ => Time::Min(2),
    };
    let (sens, lux, lux_ws, tech) = match sit {
        Situation::Outdoor => (Sens::D8, Lux::Min, Lux::Min, Tech::Pir),
        Situation::Garage => (Sens::Max, Lux::Lx(150), Lux::Lx(100), Tech::HfOrPir),
        Situation::Staircase => (Sens::Max, Lux::Lx(50), Lux::Lx(50), Tech::Pir),
        Situation::Office => (Sens::Max, Lux::Lx(150), Lux::Lx(200), Tech::PirOnHfPirOff),
    };
    let mode = match sit {
        Situation::Staircase if art == "25380" => Some(Mode::Corridor),
        Situation::Office if art != "25380" => None,
        _ => Some(Mode::Auto),
    };
    st.time1 = time;
    st.lux1 = Some(if wall_switch { lux_ws } else { lux });
    if !c.sens.is_empty() {
        st.sens = Some(sens);
    }
    if c.has(Cmd::TechNext) {
        st.tech = Some(tech);
    }
    if (c.has(Cmd::ModeCorridor) || c.has(Cmd::ModeAuto)) && mode.is_some() {
        st.mode = mode;
    }
}

// ───────────────────────── status legend ─────────────────────────

pub struct StatusEntry {
    pub label: &'static str,
    pub cmd: Cmd,
    pub zone: u8,
    pub legend: &'static str,
}

fn time_legend() -> &'static str {
    tr("Grüne LED: 1× 5 min · 2× 10 min · 3× 15 min · 4× 30 min · 5× 45 min · 6× 60 min · 7× dauernd", "Green LED: 1× 5 min · 2× 10 min · 3× 15 min · 4× 30 min · 5× 45 min · 6× 60 min · 7× always")
}

pub fn status_entries(family: Family) -> Vec<StatusEntry> {
    let e = |label, cmd, zone, legend| StatusEntry { label, cmd, zone, legend };
    let zone_l = tr("Die Leuchten dieser Zone schalten 5 s ein.", "The luminaires of this zone switch on for 5 s.");
    let semi_l = tr("Grün = Semi-Auto · Rot = Auto", "Green = Semi-Auto · Red = Auto");
    let mut v = Vec::new();
    match family {
        Family::DaliComfort | Family::DaliBasic => {
            let comfort = family == Family::DaliComfort;
            v.push(e(tr("Zeit 1 (Licht-Timer)", "Time 1 (light timer)"), Cmd::StatusTime(1), 0, time_legend()));
            if comfort {
                v.push(e(tr("Zeit 2 (HLK-Timer)", "Time 2 (HVAC timer)"), Cmd::StatusTime(2), 0, time_legend()));
                v.push(e(tr("Zeit 3 (Cut-Off-Timer)", "Time 3 (cut-off timer)"), Cmd::StatusTime(3), 0, time_legend()));
            }
            v.push(e(
                tr("Zeit 4 (Standby Licht)", "Time 4 (light standby)"),
                Cmd::StatusTime(4),
                0,
                tr(
                    "Grüne LED: 1× 5 min · 2× 10 min · 3× 15 min · 4× 30 min · 5× 45 min · 6× 60 min · 7× dauernd · 8× aus",
                    "Green LED: 1× 5 min · 2× 10 min · 3× 15 min · 4× 30 min · 5× 45 min · 6× 60 min · 7× always · 8× off",
                ),
            ));
            v.push(e(
                tr("Einbrennen", "Burn-in"),
                Cmd::StatusBurnIn,
                0,
                tr("Rote LED = inaktiv · grüne LED 1×…10× = gewählte Einbrennzeit", "Red LED = inactive · green LED 1×…10× = selected burn-in time"),
            ));
            v.push(e(
                tr("Luxwert", "Lux level"),
                Cmd::StatusLuxLevel,
                0,
                tr(
                    "Grüne LED: 1× 100 · 2× 200 · 3× 300 · 4× 400 · 5× 600 · 6× 800 · 7× 1000 · 8× 2000 lx · 9× eigener Wert · 10× 500 · 11× 700 · 12× 900 lx",
                    "Green LED: 1× 100 · 2× 200 · 3× 300 · 4× 400 · 5× 600 · 6× 800 · 7× 1000 · 8× 2000 lx · 9× custom value · 10× 500 · 11× 700 · 12× 900 lx",
                ),
            ));
            if comfort {
                v.push(e(
                    tr("Modus", "Mode"),
                    Cmd::StatusMode,
                    0,
                    tr(
                        "Rot: 1× Raum, 2× Korridor · Grün (Relais): 1× HLK, 2× Licht, 3× Cut-Off",
                        "Red: 1× room, 2× corridor · Green (relay): 1× HVAC, 2× light, 3× cut-off",
                    ),
                ));
            }
            v.push(e(tr("Minimum oder Aus", "Minimum or off"), Cmd::StatusMinOrOff, 0, tr("Grün = Aus · Rot = Minimum", "Green = off · Red = minimum")));
            if comfort {
                v.push(e(
                    tr("2/3 Tageslichtzonen", "2/3 daylight zones"),
                    Cmd::Status23Zones,
                    0,
                    tr("Grün 2× = Zonen 1+2 · 3× = Zonen 1+2+3", "Green 2× = zones 1+2 · 3× = zones 1+2+3"),
                ));
            }
            for z in 1..=if comfort { 4 } else { 3 } {
                v.push(e(
                    [tr("Zone 1", "Zone 1"), tr("Zone 2", "Zone 2"), tr("Zone 3", "Zone 3"), tr("Zone 4", "Zone 4")][z as usize - 1],
                    Cmd::StatusZone,
                    z,
                    zone_l,
                ));
            }
            v.push(e(tr("Auto/Semi-Auto Tageslichtzonen", "Auto/Semi-Auto daylight zones"), Cmd::StatusAutoSemi, 1, semi_l));
            if comfort {
                v.push(e(tr("Auto/Semi-Auto Zone 3", "Auto/Semi-Auto zone 3"), Cmd::StatusAutoSemi, 3, semi_l));
                v.push(e(tr("Auto/Semi-Auto Zone 4", "Auto/Semi-Auto zone 4"), Cmd::StatusAutoSemi, 4, semi_l));
                v.push(e(
                    tr("Kalibration", "Calibration"),
                    Cmd::StatusCalibration,
                    0,
                    tr("2× grün = erledigt · grün + rot = ausstehend", "2× green = done · green + red = pending"),
                ));
            }
            v.push(e(
                tr("Version", "Version"),
                Cmd::StatusVersion,
                0,
                tr(
                    "Blaue LED 1…9× = Version · rot 1× = 10 · rot und blau zusammen = 11",
                    "Blue LED 1…9× = version · red 1× = 10 · red and blue together = 11",
                ),
            ));
        }
        Family::Duo => {
            let l = tr(
                "Kanal 1 rot, Kanal 2 blau. Lux: 1× 20 · 2× 50 · 3× 100 · 4× 200 · 5× 300 · 6× 400 · 7× 500 · 8× 700 · 9× 1000 lx · 10× ∞ · 11× eigener Wert. Zeit: 1× Impuls · 2× 2 · 3× 5 · 4× 10 · 5× 15 · 6× 30 · 7× 60 min",
                "Channel 1 red, channel 2 blue. Lux: 1× 20 · 2× 50 · 3× 100 · 4× 200 · 5× 300 · 6× 400 · 7× 500 · 8× 700 · 9× 1000 lx · 10× ∞ · 11× custom value. Time: 1× pulse · 2× 2 · 3× 5 · 4× 10 · 5× 15 · 6× 30 · 7× 60 min",
            );
            v.push(e(tr("Kanal 1", "Channel 1"), Cmd::StatusCh1, 0, l));
            v.push(e(tr("Kanal 2", "Channel 2"), Cmd::StatusCh2, 0, l));
        }
        _ => {}
    }
    v
}

// ───────────────────────── storage (settings, named configurations, .brg) ─────────────────────────

fn opt<T>(v: &serde_json::Value, f: impl Fn(i64) -> T) -> Option<T> {
    v.as_i64().map(f)
}

pub fn std_to_json(ty: u8, name: &str, s: &StdSettings) -> serde_json::Value {
    serde_json::json!({
        "ProductType": ty, "Name": name, "Kind": "standard",
        "Sens": s.sens.map(|x| x.idx()),
        "LuxChannel1": s.lux1.map(|l| l.key()), "LuxChannel2": s.lux2.map(|l| l.key()),
        "TimeChannel1": s.time1.key(), "TimeChannel2": s.time2.map(|t| t.key()),
        "Standby": s.standby.map(|t| t.key()), "Tech": s.tech.map(|t| t.steps()),
        "Modus": s.mode.map(|m| m.key()), "PetCmd": s.pet, "DetectionLed": s.led,
        "ExtOnOnly": s.ext_on_only, "Eco": s.eco,
    })
}

pub fn std_from_json(v: &serde_json::Value, c: &Caps) -> StdSettings {
    let mut s = StdSettings::defaults(c);
    s.sens = opt(&v["Sens"], |i| Sens::ALL[(i as usize).min(8)]);
    s.lux1 = opt(&v["LuxChannel1"], Lux::from_key);
    s.lux2 = opt(&v["LuxChannel2"], Lux::from_key);
    if let Some(t) = opt(&v["TimeChannel1"], Time::from_key) {
        s.time1 = t;
    }
    s.time2 = opt(&v["TimeChannel2"], Time::from_key);
    s.standby = opt(&v["Standby"], Time::from_key);
    s.tech = opt(&v["Tech"], Tech::from_steps);
    s.mode = opt(&v["Modus"], Mode::from_key);
    s.pet = v["PetCmd"].as_bool();
    s.led = v["DetectionLed"].as_bool();
    s.ext_on_only = v["ExtOnOnly"].as_bool();
    s.eco = v["Eco"].as_bool();
    s
}

pub fn dali_to_json(ty: u8, name: &str, d: &DaliSettings) -> serde_json::Value {
    serde_json::json!({
        "ProductType": ty, "Name": name, "Kind": "dali",
        "Function": d.function.key(), "Relay": d.relay as u8, "SensType": d.sectors,
        "Sens": d.sens.iter().map(|s| s.idx()).collect::<Vec<_>>(),
        "DaylightControlActive": d.dlc_active, "Zones3": d.zones3,
        "DaylightGroupSemi": d.group_semi, "Zone3Semi": d.zone3_semi, "Zone4Semi": d.zone4_semi,
        "MinIllumination": d.min_illum, "Lux": d.lux.key(), "LuxMax": d.lux_max.key(),
        "Light": d.light.key(), "Standby": d.standby.key(), "HVAC": d.hvac.key(), "CutOff": d.cutoff.key(),
        "StandbyPercent": d.standby_pct, "NightPresence": d.night_presence, "NightAbsence": d.night_absence,
        "NightAbsenceStandbyTimerOn": d.night_absence_standby_timer, "R11FeaturesActive": d.r11,
        "LuxZone": d.lux_zone,
    })
}

pub fn dali_from_json(v: &serde_json::Value) -> DaliSettings {
    let mut d = DaliSettings::default();
    let b = |k: &str, def: bool| v[k].as_bool().unwrap_or(def);
    let n = |k: &str| v[k].as_i64();
    if let Some(f) = n("Function") {
        d.function = Mode::from_key(f);
    }
    d.relay = match n("Relay") {
        Some(1) => Relay::Hvac,
        Some(2) => Relay::CutOff,
        _ => Relay::Light,
    };
    d.sectors = b("SensType", false);
    if let Some(a) = v["Sens"].as_array() {
        for (i, x) in a.iter().take(4).enumerate() {
            d.sens[i] = Sens::ALL[(x.as_u64().unwrap_or(8) as usize).min(8)];
        }
    }
    d.dlc_active = b("DaylightControlActive", true);
    d.zones3 = b("Zones3", false);
    d.group_semi = b("DaylightGroupSemi", false);
    d.zone3_semi = b("Zone3Semi", false);
    d.zone4_semi = b("Zone4Semi", false);
    d.min_illum = b("MinIllumination", true);
    for (k, t) in [("Light", &mut d.light), ("Standby", &mut d.standby), ("HVAC", &mut d.hvac), ("CutOff", &mut d.cutoff)] {
        if let Some(x) = n(k) {
            *t = Time::from_key(x);
        }
    }
    if let Some(x) = n("Lux") {
        d.lux = Lux::from_key(x);
    }
    if let Some(x) = n("LuxMax") {
        d.lux_max = Lux::from_key(x);
    }
    for (k, t) in [("StandbyPercent", &mut d.standby_pct), ("NightPresence", &mut d.night_presence), ("NightAbsence", &mut d.night_absence)] {
        if let Some(x) = n(k) {
            *t = (x.clamp(0, 100) as u8) / 5 * 5;
        }
    }
    d.night_absence_standby_timer = b("NightAbsenceStandbyTimerOn", false);
    d.r11 = b("R11FeaturesActive", false);
    if let Some(a) = v["LuxZone"].as_array() {
        for (i, x) in a.iter().take(3).enumerate() {
            d.lux_zone[i] = x.as_u64().unwrap_or(0).min(65535) as u16;
        }
    }
    d
}

pub fn store_dir() -> std::path::PathBuf {
    crate::fwupdate::data_dir().join("universal_rc")
}

/// Unique name: "<name> <n>" when the name is taken (MainActivity import rule).
pub fn unique_name(existing: &[String], name: &str) -> String {
    if !existing.iter().any(|e| e == name) {
        return name.to_string();
    }
    let n = existing.iter().filter(|e| *e == name || e.strip_prefix(name).map(|r| r.trim().parse::<u32>().is_ok() && r.starts_with(' ')).unwrap_or(false)).count();
    format!("{name} {}", n + 1)
}

pub fn hex_steps(steps: &[Step]) -> Vec<String> {
    steps
        .iter()
        .filter_map(|s| match s {
            Step::Write(u, d) => {
                let ch = format!("{u}");
                Some(format!("{} ← {}", &ch[4..8].to_uppercase(), pr::hex(d)))
            }
            Step::Wait(_) => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn writes(s: &[Step]) -> Vec<Vec<u8>> {
        s.iter().filter_map(|x| if let Step::Write(_, d) = x { Some(d.clone()) } else { None }).collect()
    }

    #[test]
    fn standard_test_command() {
        // AX2 "Test": timing, unlock, test
        let w = writes(&command_steps(0, Cmd::Test, 0));
        assert_eq!(w[0], vec![0x07, 0xd0, 15, 35, 45, 14, 1]);
        assert_eq!(w[1], vec![0xa0, 0x00, 10]);
        assert_eq!(w[2], vec![0x50, 0x00, 10]);
    }

    #[test]
    fn config_word_bits() {
        assert_eq!(config_word(Lux::Lx(2000), Sens::Max, Time::Min(2)), 0x0445);
        assert_eq!(config_word(Lux::Lx(800), Sens::D6, Time::Min(4)), 0x0d29);
    }

    #[test]
    fn dali_zone_onoff() {
        let w = writes(&command_steps(32, Cmd::LightOnOff, 2));
        assert_eq!(w[0], vec![0x02, 0x82, 0x99, 0x9c]);
        let w = writes(&command_steps(32, Cmd::LuxPlus, 3));
        assert_eq!(w[0], vec![0x03, 0x82, 104 | 0x80, 71 | 0x80, 106 | 0x80]);
    }

    #[test]
    fn lux_at_desk() {
        let w = writes(&lux_at_desk_steps([500, 0, 0]));
        assert_eq!(w, vec![vec![0x03, 0x82, 0xce, 0xfe], vec![0x03, 0x83, 0x02, 0x00, 0x03, 0x01, 0xf4, 0x01]]);
    }

    #[test]
    fn basic_block_nochange() {
        let b = dali_block(true, &DaliSettings::default());
        assert_eq!(b[0], 127);
        assert_eq!(b[3], 40);
        assert_eq!(b[5], 47);
        assert_eq!(b[8], 46);
        assert_eq!(b[9], 68);
    }

    #[test]
    fn calibration() {
        assert_eq!(cal_to_raw(-30), 700);
        assert_eq!(cal_to_raw(30), 1300);
        assert_eq!(cal_from_raw(1100), 10);
    }

    #[test]
    fn all_products_have_caps() {
        assert_eq!(PRODUCTS.len(), 41);
        for p in PRODUCTS {
            let c = caps(p.ty);
            assert!(!c.cmds.is_empty());
            let d = StdSettings::defaults(&c);
            let back = std_from_json(&std_to_json(p.ty, "x", &d), &c);
            assert_eq!(back, d);
        }
    }

    #[test]
    fn names() {
        let e = vec!["A".to_string(), "A 2".to_string()];
        assert_eq!(unique_name(&e, "A"), "A 3");
        assert_eq!(unique_name(&e, "B"), "B");
    }
}
