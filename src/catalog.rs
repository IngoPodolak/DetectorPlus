// All 49 Bluetooth detector models of the original (embedded resource
// sensorSourceBLE.json): ShortId as sent in the advertisement, article number,
// short name, kind (UniqueSensorTypeConverter), channels, range, mounting.

use crate::detector::{Kind, Model};
use crate::i18n::tr;

const BOX: &str = "Unterputzdose";
const FLUSH: &str = "Unterputz";
const SURF: &str = "Aufputz";

/// Mounting type (`Model::mount`, German data) in the language shown.
pub fn mount_text(m: &'static str) -> &'static str {
    match m {
        BOX => tr("Unterputzdose", "Flush-mount box"),
        FLUSH => tr("Unterputz", "Flush-mounted"),
        SURF => tr("Aufputz", "Surface-mounted"),
        other => other,
    }
}

/// (ShortId, article, short, kind, channels, range m, mount, motion)
const TABLE: [(u8, &str, &str, Kind, u8, u32, &str, bool); 49] = {
    use Kind::*;
    [
        (1, "353-600021", "P41MR", Slave230, 1, 14, BOX, false),
        (2, "353-600121", "P42MR", Master230, 1, 14, BOX, false),
        (3, "353-601021", "P41MR", Slave230, 1, 14, FLUSH, false),
        (4, "353-601121", "P42MR", Master230, 1, 14, FLUSH, false),
        (5, "353-601221", "P42MR", Master230, 2, 14, FLUSH, false),
        (6, "353-602021", "P41MR", Slave230, 1, 14, SURF, false),
        (7, "353-602121", "P42MR", Master230, 1, 14, SURF, false),
        (8, "353-602221", "P42MR", Master230, 2, 14, SURF, false),
        (9, "353-650021", "P46MR", DaliBms, 1, 14, BOX, false),
        (10, "353-650321", "P47MR", DaliStandard, 1, 14, BOX, false),
        (11, "353-651021", "P46MR", DaliBms, 1, 14, FLUSH, false),
        (12, "353-651321", "P47MR", DaliStandard, 1, 14, FLUSH, false),
        (13, "353-651421", "P48MR", DaliComfort, 1, 14, FLUSH, false),
        (14, "353-652021", "P46MR", DaliBms, 1, 14, SURF, false),
        (15, "353-652321", "P47MR", DaliStandard, 1, 14, SURF, false),
        (16, "353-652421", "P48MR", DaliComfort, 1, 14, SURF, false),
        (17, "353-700021", "P41LR", Slave230, 1, 32, BOX, false),
        (18, "353-700121", "P42LR", Master230, 1, 32, BOX, false),
        (19, "353-701021", "P41LR", Slave230, 1, 32, FLUSH, false),
        (20, "353-701121", "P42LR", Master230, 1, 32, FLUSH, false),
        (21, "353-701221", "P42LR", Master230, 2, 32, FLUSH, false),
        (22, "353-702021", "P41LR", Slave230, 1, 32, SURF, false),
        (23, "353-702121", "P42LR", Master230, 1, 32, SURF, false),
        (24, "353-702221", "P42LR", Master230, 2, 32, SURF, false),
        (25, "353-750021", "P46LR", DaliBms, 1, 32, BOX, false),
        (26, "353-750321", "P47LR", DaliStandard, 1, 32, BOX, false),
        (27, "353-751021", "P46LR", DaliBms, 1, 32, FLUSH, false),
        (28, "353-751321", "P47LR", DaliStandard, 1, 32, FLUSH, false),
        (29, "353-751421", "P48LR", DaliComfort, 1, 32, FLUSH, false),
        (30, "353-752021", "P46LR", DaliBms, 1, 32, SURF, false),
        (31, "353-752321", "P47LR", DaliStandard, 1, 32, SURF, false),
        (32, "353-752421", "P48LR", DaliComfort, 1, 32, SURF, false),
        (33, "353-802011", "M41HC", Slave230, 1, 40, SURF, true),
        (34, "353-802111", "M42HC", Master230, 1, 40, SURF, true),
        (35, "353-852011", "M46HC", DaliBms, 1, 40, SURF, true),
        (36, "353-852411", "M48HC", DaliComfort, 1, 40, SURF, true),
        (37, "353-602111", "M42MR", Master230, 1, 14, SURF, true),
        (38, "353-702111", "M42LR", Master230, 1, 32, SURF, true),
        (39, "353-600111", "M42MR", Master230, 1, 14, BOX, true),
        (40, "353-601111", "M42MR", Master230, 1, 14, FLUSH, true),
        (41, "353-700111", "M42LR", Master230, 1, 32, BOX, true),
        (42, "353-701111", "M42LR", Master230, 1, 32, FLUSH, true),
        (43, "353-650521", "P49MR", DaliBms, 1, 13, BOX, false),
        (44, "353-651521", "P49MR", DaliBms, 1, 13, BOX, false),
        (45, "353-652521", "P49MR", DaliBms, 1, 13, SURF, false),
        (46, "353-750521", "P49LR", DaliBms, 1, 37, BOX, false),
        (47, "353-751521", "P49LR", DaliBms, 1, 37, BOX, false),
        (48, "353-752521", "P49LR", DaliBms, 1, 37, SURF, false),
        (49, "353-852511", "M49HC", DaliBms, 1, 53, SURF, true),
    ]
};

fn model(r: &(u8, &'static str, &'static str, Kind, u8, u32, &'static str, bool)) -> Model {
    Model { short_id: r.0, article: r.1, short: r.2, kind: r.3, channels: r.4, range_m: r.5, mount: r.6, motion: r.7, locked: false }
}

pub fn all() -> Vec<Model> {
    TABLE.iter().map(model).collect()
}

pub fn by_short_id(id: u8) -> Option<Model> {
    TABLE.iter().find(|r| r.0 == id).map(model)
}

pub fn by_article(a: &str) -> Option<Model> {
    TABLE.iter().find(|r| r.1 == a).map(model)
}

#[cfg(test)]
mod tests {
    #[test]
    fn complete() {
        let all = super::all();
        assert_eq!(all.len(), 49);
        for (k, m) in all.iter().enumerate() {
            assert_eq!(m.short_id as usize, k + 1);
        }
        assert_eq!(super::by_article("353-601221").unwrap().channels, 2);
    }
}
