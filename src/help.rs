// Explanation screens behind the ⓘ marks, like the original's
// "ShowInfoScreen" pages: a title and a few short paragraphs. The texts are
// written for this app; a page finds its topic by its title.

use crate::theme::*;
use eframe::egui::{self, Align2, FontId, RichText, Sense, Stroke, vec2};

pub struct Topic {
    pub key: &'static str,
    pub title: &'static str,
    pub paras: &'static [&'static str],
}

pub const TOPICS: &[Topic] = &[
    Topic {
        key: "scan",
        title: "Melderliste",
        paras: &[
            "Hier erscheinen alle Bluetooth®-Melder in Reichweite. Verbundene Melder stehen oben, danach folgen die anderen nach Signalstärke.",
            "Tippe auf einen Melder, um ihn zu öffnen. Ist er mit einer PIN geschützt, wirst du danach gefragt.",
            "Wird ein Melder nicht gefunden, geh näher heran, schalte ihn kurz stromlos oder lass dir unter „Unbekannte Geräte zeigen“ alle Bluetooth-Geräte anzeigen. Dort kannst du dich auch über die MAC-Adresse verbinden.",
            "Demo-Melder dienen nur zum Ausprobieren und senden nichts.",
        ],
    },
    Topic {
        key: "ir",
        title: "Infrarot-Melder",
        paras: &[
            "Infrarot-Melder haben kein Bluetooth. Sie werden über einen BLE-IR-Adapter eingestellt: Die App sendet die Befehle per Bluetooth an den Adapter, der Adapter gibt sie als Infrarot-Signal an den Melder weiter.",
            "Verbinde zuerst den Adapter, wähle dann die Melder-Serie und richte den Adapter auf den Melder.",
            "Universal-RC-Melder haben eigene Seiten für Bedienung, Schnellkonfiguration und Konfiguration. Benannte Konfigurationen kannst du speichern und später wieder senden.",
        ],
    },
    Topic {
        key: "firmware",
        title: "Firmware-Update",
        paras: &[
            "Eine neue Firmware bringt Verbesserungen und neue Funktionen in den Melder.",
            "Lade die Dateien einmal herunter, solange du online bist. Danach geht das Update auch ohne Internet.",
            "„Alle automatisch“ aktualisiert jeden gefundenen Melder nacheinander. „Nur nach Auswahl“ nur die angehakten. „Alle manuell“ über einen eigenen Knopf je Melder, in der Reihenfolge deiner Klicks.",
            "Während des Updates den Melder nicht stromlos schalten und in Reichweite bleiben. Bricht es ab, startet der Melder im Bootloader und das Update kann wiederholt werden.",
        ],
    },
    Topic {
        key: "cloud",
        title: "Cloud",
        paras: &[
            "Mit einem Konto kannst du Projekte sichern und auf anderen Geräten weiterverwenden.",
            "Ohne Anmeldung funktioniert die App vollständig; Einstellungen werden dann nur auf diesem Gerät gespeichert.",
        ],
    },
    Topic {
        key: "manuals",
        title: "Handbücher",
        paras: &[
            "Die Anleitungen werden von der Produktseite des Herstellers geladen und auf diesem Gerät gespeichert. Danach kannst du sie auch offline öffnen.",
            "Gibt es für eine Sprache kein Handbuch, öffnet „Online ansehen“ die Produktseite im Browser.",
        ],
    },
    Topic {
        key: "projects",
        title: "Projekte & Vorlagen",
        paras: &[
            "Ein Projekt sammelt die Melder einer Baustelle oder eines Gebäudes.",
            "Eine Vorlage speichert die Einstellungen eines Melders. Du kannst sie auf andere Melder derselben Technik übertragen und sparst dir so das erneute Einstellen.",
        ],
    },
    Topic {
        key: "channel",
        title: "Kanäle und Nachlaufzeit",
        paras: &[
            "Ein Kanal ist ein Ausgang des Melders, zum Beispiel für Licht oder für Heizung und Lüftung.",
            "Die Nachlaufzeit legt fest, wie lange der Kanal nach der letzten erkannten Bewegung eingeschaltet bleibt.",
            "Im Automatikbetrieb schaltet der Melder selbst ein und aus. Im halbautomatischen Betrieb schaltest du per Taster ein, der Melder schaltet aus.",
        ],
    },
    Topic {
        key: "lux",
        title: "Luxwert",
        paras: &[
            "Der Luxwert ist die Helligkeitsschwelle. Ist es heller als dieser Wert, schaltet der Melder das Licht bei Bewegung nicht ein.",
            "Typische Werte: Flur 100–200 lx, Büro 300–500 lx.",
        ],
    },
    Topic {
        key: "sens",
        title: "Empfindlichkeit",
        paras: &[
            "Der Erfassungsbereich ist in Sektoren aufgeteilt. Für jeden Sektor kannst du die Empfindlichkeit einstellen oder ihn ganz ausblenden.",
            "Senke die Empfindlichkeit dort, wo der Melder fälschlich schaltet, zum Beispiel an Fenstern, Türen zum Flur oder bei Lüftungsauslässen.",
            "Mit dem Gehtest prüfst du danach, ob jede Bewegung richtig erkannt wird.",
        ],
    },
    Topic {
        key: "buttons",
        title: "Taster",
        paras: &[
            "An den Melder lassen sich Taster anschließen: kabelgebunden (230 V), über Bluetooth oder über den DALI-Bus.",
            "Für jeden Taster legst du fest, was ein kurzer und ein langer Druck bewirken. Halten dimmt das Licht; wie lange du dafür drücken musst, stellst du unter „Tastverzögerung“ ein.",
            "Ein Schalter statt eines Tasters löst je eine Aktion beim Schließen und beim Öffnen aus.",
        ],
    },
    Topic {
        key: "rotary",
        title: "Drehregler",
        paras: &[
            "DALI-2-Drehregler dimmen das Licht oder ändern die Farbtemperatur stufenlos.",
            "Einem Melder kannst du höchstens vier Drehregler zuweisen. Jeder Regler steuert eine Zone oder alle Leuchten.",
        ],
    },
    Topic {
        key: "dali",
        title: "DALI-Zonen",
        paras: &[
            "Im Broadcast-Modus steuert der Melder alle Leuchten am DALI-Bus gemeinsam.",
            "Im Zonenmodus teilst du die Leuchten in Zonen auf, zum Beispiel Fensterreihe und Flurseite. Jede Zone hat eigene Licht- und Tageslichteinstellungen.",
            "Nach dem Festlegen der Zonenanzahl sucht der Melder die Leuchten. Tippe eine Leuchte an: Sie leuchtet auf, so erkennst du, welche es ist.",
        ],
    },
    Topic {
        key: "desk",
        title: "Luxwert auf der Arbeitsfläche",
        paras: &[
            "Der Melder misst die Helligkeit an der Decke. Auf dem Schreibtisch ist es meist anders hell.",
            "Miss mit einem Luxmeter auf der Arbeitsfläche, einmal mit ausgeschalteten und einmal mit eingeschalteten Leuchten. Daraus berechnet der Melder, wie er die Tageslichtsteuerung anpassen muss.",
        ],
    },
    Topic {
        key: "relay",
        title: "Relais",
        paras: &[
            "HLK schaltet Heizung, Lüftung oder Klima mit, solange jemand anwesend ist, meist mit längerer Nachlaufzeit als das Licht.",
            "Cut-Off trennt die Leuchten nach längerer Abwesenheit ganz vom Netz und spart so Standby-Strom.",
        ],
    },
    Topic {
        key: "night",
        title: "Nachtmodus",
        paras: &[
            "Im Nachtmodus schaltet der Melder das Licht nur gedimmt ein, damit niemand nachts geblendet wird.",
            "Den Nachtmodus schaltest du über einen Taster oder Schalter ein und aus.",
        ],
    },
    Topic {
        key: "scenes",
        title: "Lichtszenen",
        paras: &[
            "Eine Lichtszene speichert für mehrere Leuchten feste Helligkeiten, etwa „Besprechung“ oder „Präsentation“.",
            "Leuchten mit derselben Helligkeit fasst du zu einer Gruppe zusammen. Eine Szene rufst du über einen Taster ab.",
        ],
    },
    Topic {
        key: "tw",
        title: "Tunable White / HCL",
        paras: &[
            "Tunable-White-Leuchten können ihre Farbtemperatur ändern: warmweiß (etwa 2700 K) bis kaltweiß (etwa 6500 K).",
            "HCL (Human Centric Lighting) folgt über den Tag einer Kurve: morgens kühler und heller, abends wärmer und gedämpfter.",
        ],
    },
    Topic {
        key: "adjacent",
        title: "Angrenzende Bereiche",
        paras: &[
            "Benachbarte Melder können einander mitteilen, dass sie Bewegung erkannt haben.",
            "So bleibt zum Beispiel im Großraumbüro ein gedimmtes Grundlicht an, solange in einem Nachbarbereich jemand arbeitet.",
        ],
    },
    Topic {
        key: "doors",
        title: "Falttüren",
        paras: &[
            "Zwei Räume mit einer Falt- oder Schiebewand können getrennt oder als ein Raum genutzt werden.",
            "Ist die Wand offen, arbeiten die Melder beider Räume zusammen. Ist sie geschlossen, steuert jeder Melder nur seinen Raum.",
        ],
    },
    Topic {
        key: "comm",
        title: "Master und Sekundär-Melder",
        paras: &[
            "In großen Räumen reicht ein Melder oft nicht aus. Sekundär-Melder erweitern den Erfassungsbereich und melden Bewegung an den Master.",
            "Nur der Master schaltet das Licht. Master und Sekundär-Melder mit derselben Kommunikations-ID gehören zusammen.",
        ],
    },
    Topic {
        key: "tools",
        title: "Werkzeuge",
        paras: &[
            "Hier findest du Gehtest, Kalibrierung, PIN-Schutz, Vorlagen und das Zurücksetzen auf Werkseinstellungen.",
            "Beim Zurücksetzen gehen alle Einstellungen des Melders verloren. Sichere sie vorher als Vorlage, wenn du sie noch brauchst.",
        ],
    },
    Topic {
        key: "general",
        title: "Einstellungen",
        paras: &[
            "Ändere die Werte auf dieser Seite und tippe auf „Fertig“. Erst dann werden sie an den Melder übertragen.",
            "Mit dem Pfeil oben links verlässt du die Seite, ohne etwas zu ändern.",
        ],
    },
];

/// Manufacturer's customer service per country: name, e-mail, phone
/// (INFO_CUSTOMER_SERVICE_EMAIL / _PHONE in the original's translations).
pub const SUPPORT: &[(&str, &str, &str)] = &[
    ("Deutschland", "support.de@niko.eu", "+49 (0) 7623 966 97-0"),
    ("Österreich", "support.at@niko.eu", "+43 1 7965514"),
    ("Schweiz", "support.ch@niko.eu", "+41 44 878 22 22"),
    ("Belgien", "support.be@niko.eu", "+32 3 778 90 00"),
    ("Niederlande", "support.nl@niko.eu", "+31 88 015 96 00"),
    ("Frankreich", "support.fr@niko.eu", "+33 82 020 66 25"),
    ("Dänemark", "support.dk@niko.eu", "+45 74 42 47 26"),
    ("Norwegen", "support@micro-matic.no", "+45 74 42 47 26"),
    ("Schweden", "support.se@niko.eu", "+46 84 102 00 15"),
    ("Polen", "support.pl@niko.eu", "+48 519 088 620"),
    ("Slowakei", "support.sk@niko.eu", "+421 2 63 82 51 55"),
    ("International (anderes Land)", "support@niko.eu", "+32 3 778 90 00"),
];

/// Website button of the customer service page.
pub const SUPPORT_WEBSITE: &str = "https://www.niko.eu";

/// "tel:" link: digits and the leading plus only, "(0)" dropped.
pub fn tel_link(phone: &str) -> String {
    let p = phone.replace("(0)", "");
    let mut s = String::from("tel:");
    for (k, ch) in p.chars().enumerate() {
        if ch.is_ascii_digit() || (ch == '+' && k == 0) {
            s.push(ch);
        }
    }
    s
}

/// "mailto:" link with a subject, like the original's e-mail page.
pub fn mail_link(mail: &str, subject: &str) -> String {
    let enc: String = subject
        .bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect();
    format!("mailto:{mail}?subject={enc}")
}

pub fn topic(key: &str) -> Option<&'static Topic> {
    TOPICS.iter().find(|t| t.key == key)
}

/// Topic for a detail page, found by words in its title.
pub fn key_for_title(title: &str) -> &'static str {
    let t = title.to_lowercase();
    let has = |w: &[&str]| w.iter().any(|x| t.contains(x));
    if has(&["drehregler"]) {
        "rotary"
    } else if has(&["taster", "schalter", "tastverzögerung", "eingang"]) {
        "buttons"
    } else if has(&["arbeitsfläche", "feinabstimmen"]) {
        "desk"
    } else if has(&["zone", "beleuchtungsmodus", "leuchten zuweisen", "multizone", "dali"]) {
        "dali"
    } else if has(&["hlk", "cut-off", "230v-beleuchtung"]) {
        "relay"
    } else if has(&["nacht"]) {
        "night"
    } else if has(&["lichtszene", "gruppe"]) {
        "scenes"
    } else if has(&["tunable", "kurve", "hcl", "tbw"]) {
        "tw"
    } else if has(&["angrenz"]) {
        "adjacent"
    } else if has(&["falttür"]) {
        "doors"
    } else if has(&["sekundär", "kommunikation", "nebenmelder"]) {
        "comm"
    } else if has(&["kanal", "nachlauf"]) {
        "channel"
    } else if has(&["luxwert", "helligkeit", "tageslicht"]) {
        "lux"
    } else if has(&["empfindlich", "erfassung", "sektor"]) {
        "sens"
    } else if has(&["pin", "werkseinst", "kalibr", "begeh", "vorlage", "zurücksetzen"]) {
        "tools"
    } else {
        "general"
    }
}

fn store_id() -> egui::Id {
    egui::Id::new("help_topic")
}

/// Opens an explanation screen (shown by `show`).
pub fn open(ctx: &egui::Context, key: &str) {
    if topic(key).is_some() {
        ctx.data_mut(|d| d.insert_temp(store_id(), key.to_string()));
    }
}

/// Round "i" mark that opens the explanation screen for `key`.
pub fn mark(ui: &mut egui::Ui, key: &str) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click());
    let col = if resp.hovered() { MUTED() } else { TEXT() };
    let p = ui.painter();
    p.circle_stroke(r.center(), 10.0, Stroke::new(1.4_f32, col));
    p.text(r.center() + vec2(0.0, 0.5), Align2::CENTER_CENTER, "i", FontId::new(13.0, bold()), col);
    let resp = resp.on_hover_text("Erklärung");
    if resp.clicked() {
        open(ui.ctx(), key);
    }
    resp
}

/// Draws the open explanation screen, if any.
pub fn show(ctx: &egui::Context) {
    let Some(key) = ctx.data(|d| d.get_temp::<String>(store_id())) else { return };
    let Some(t) = topic(&key) else { return };
    let phone = compact_ctx(ctx);
    let w = (ctx.screen_rect().width() - if phone { 40.0 } else { 120.0 }).clamp(260.0, 560.0);
    let mut close = false;
    let modal = egui::Modal::new(egui::Id::new("help_modal"))
        .frame(egui::Frame::new().fill(CARD()).corner_radius(16.0).inner_margin(egui::Margin::same(if phone { 18 } else { 26 })))
        .show(ctx, |ui| {
            ui.set_width(w);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 13.0, AMBER);
                ui.painter().text(r.center() + vec2(0.0, 0.5), Align2::CENTER_CENTER, "i", FontId::new(16.0, bold()), ON_AMBER);
                ui.label(title(t.title, if phone { 21.0 } else { 24.0 }));
            });
            ui.add_space(10.0);
            egui::ScrollArea::vertical().max_height(ctx.screen_rect().height() * 0.6).show(ui, |ui| {
                for para in t.paras {
                    ui.label(RichText::new(*para).size(if phone { 15.5 } else { 17.0 }));
                    ui.add_space(6.0);
                }
            });
            ui.add_space(10.0);
            if crate::widgets::done_button(ui, "Verstanden", true) {
                close = true;
            }
        });
    if close || modal.should_close() {
        ctx.data_mut(|d| d.remove::<String>(store_id()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_title_has_a_topic() {
        for title in ["Taster T1", "DALI-2-Drehregler", "Zone 2", "Nachtmodus", "Lichtszene 3", "Falttüren", "Luxwert auf Arbeitsfläche", "HLK", "Irgendwas"] {
            assert!(topic(key_for_title(title)).is_some(), "{title}");
        }
        assert_eq!(key_for_title("Luxwert auf Arbeitsfläche"), "desk");
        assert_eq!(key_for_title("Kanal 1"), "channel");
        assert_eq!(key_for_title("Kommunikations-ID einstellen"), "comm");
    }

    #[test]
    fn contact_links() {
        assert_eq!(tel_link("+49 (0) 7623 966 97-0"), "tel:+497623966970");
        assert_eq!(mail_link("support.de@niko.eu", "Detector+ Frage"), "mailto:support.de@niko.eu?subject=Detector%2B%20Frage");
    }
}
