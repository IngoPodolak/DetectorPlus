// Explanation screens behind the ⓘ marks, like the original's
// "ShowInfoScreen" pages: a title and a few short paragraphs. The texts are
// written for this app; a page finds its topic by its title (German or English).

use crate::i18n::tr;
use crate::theme::*;
use eframe::egui::{self, Align2, FontId, RichText, Sense, Stroke, vec2};

pub struct Topic {
    pub key: &'static str,
    pub title: &'static str,
    pub paras: &'static [&'static str],
    pub title_en: &'static str,
    pub paras_en: &'static [&'static str],
}

impl Topic {
    /// Title in the language shown right now.
    pub fn title(&self) -> &'static str {
        tr(self.title, self.title_en)
    }

    /// Paragraphs in the language shown right now.
    pub fn paras(&self) -> &'static [&'static str] {
        if crate::i18n::en() { self.paras_en } else { self.paras }
    }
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
        title_en: "Detector list",
        paras_en: &[
            "All Bluetooth® detectors in range appear here. Connected detectors are listed first, followed by the others by signal strength.",
            "Tap a detector to open it. If it is protected by a PIN, you will be asked for it.",
            "If a detector is not found, move closer, briefly disconnect it from power, or use “Show unknown devices” to list all Bluetooth devices. There you can also connect using the MAC address.",
            "Demo detectors are for trying things out only and send nothing.",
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
        title_en: "Infrared detectors",
        paras_en: &[
            "Infrared detectors have no Bluetooth. They are set up through a BLE-IR adapter: the app sends the commands to the adapter via Bluetooth, and the adapter passes them on to the detector as an infrared signal.",
            "Connect the adapter first, then choose the detector series and point the adapter at the detector.",
            "Universal RC detectors have their own pages for operation, quick configuration and configuration. You can save named configurations and send them again later.",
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
        title_en: "Firmware update",
        paras_en: &[
            "New firmware brings improvements and new features to the detector.",
            "Download the files once while you are online. After that, the update also works without internet.",
            "“All automatically” updates every detector found, one after another. “Selected only” updates just the checked ones. “All manually” uses a separate button per detector, in the order you click.",
            "During the update, do not disconnect the detector from power and stay in range. If it is interrupted, the detector starts in the bootloader and the update can be repeated.",
        ],
    },
    Topic {
        key: "cloud",
        title: "Cloud",
        paras: &[
            "Mit einem Konto kannst du Projekte sichern und auf anderen Geräten weiterverwenden.",
            "Ohne Anmeldung funktioniert die App vollständig; Einstellungen werden dann nur auf diesem Gerät gespeichert.",
        ],
        title_en: "Cloud",
        paras_en: &[
            "With an account you can back up projects and keep using them on other devices.",
            "The app works fully without signing in; settings are then stored on this device only.",
        ],
    },
    Topic {
        key: "manuals",
        title: "Handbücher",
        paras: &[
            "Die Anleitungen werden von der Produktseite des Herstellers geladen und auf diesem Gerät gespeichert. Danach kannst du sie auch offline öffnen.",
            "Gibt es für eine Sprache kein Handbuch, öffnet „Online ansehen“ die Produktseite im Browser.",
        ],
        title_en: "Manuals",
        paras_en: &[
            "The instructions are downloaded from the manufacturer's product page and stored on this device. After that you can also open them offline.",
            "If there is no manual for a language, “View online” opens the product page in the browser.",
        ],
    },
    Topic {
        key: "projects",
        title: "Projekte & Vorlagen",
        paras: &[
            "Ein Projekt sammelt die Melder einer Baustelle oder eines Gebäudes.",
            "Eine Vorlage speichert die Einstellungen eines Melders. Du kannst sie auf andere Melder derselben Technik übertragen und sparst dir so das erneute Einstellen.",
        ],
        title_en: "Projects & templates",
        paras_en: &[
            "A project collects the detectors of a construction site or a building.",
            "A template stores the settings of a detector. You can transfer it to other detectors of the same technology and save yourself from setting everything up again.",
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
        title_en: "Channels and switch-off delay",
        paras_en: &[
            "A channel is an output of the detector, for example for lighting or for heating and ventilation.",
            "The switch-off delay sets how long the channel stays on after the last detected motion.",
            "In automatic mode the detector switches on and off by itself. In semi-automatic mode you switch on with a push button and the detector switches off.",
        ],
    },
    Topic {
        key: "lux",
        title: "Luxwert",
        paras: &[
            "Der Luxwert ist die Helligkeitsschwelle. Ist es heller als dieser Wert, schaltet der Melder das Licht bei Bewegung nicht ein.",
            "Typische Werte: Flur 100–200 lx, Büro 300–500 lx.",
        ],
        title_en: "Lux level",
        paras_en: &[
            "The lux level is the brightness threshold. If it is brighter than this value, the detector does not switch on the light when it detects motion.",
            "Typical values: corridor 100–200 lx, office 300–500 lx.",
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
        title_en: "Sensitivity",
        paras_en: &[
            "The detection area is divided into sectors. For each sector you can adjust the sensitivity or hide it completely.",
            "Lower the sensitivity where the detector switches by mistake, for example at windows, doors to the corridor or ventilation outlets.",
            "Then use the walk test to check that every movement is detected correctly.",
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
        title_en: "Push buttons",
        paras_en: &[
            "Push buttons can be connected to the detector: wired (230 V), via Bluetooth or via the DALI bus.",
            "For each push button you set what a short and a long press do. Holding dims the light; how long you have to press for this is set under “Button delay”.",
            "A switch instead of a push button triggers one action when closing and one when opening.",
        ],
    },
    Topic {
        key: "rotary",
        title: "Drehregler",
        paras: &[
            "DALI-2-Drehregler dimmen das Licht oder ändern die Farbtemperatur stufenlos.",
            "Einem Melder kannst du höchstens vier Drehregler zuweisen. Jeder Regler steuert eine Zone oder alle Leuchten.",
        ],
        title_en: "Rotary controls",
        paras_en: &[
            "DALI-2 rotary controls dim the light or change the color temperature continuously.",
            "You can assign at most four rotary controls to a detector. Each control operates one zone or all luminaires.",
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
        title_en: "DALI zones",
        paras_en: &[
            "In broadcast mode the detector controls all luminaires on the DALI bus together.",
            "In zone mode you divide the luminaires into zones, for example window row and corridor side. Each zone has its own light and daylight settings.",
            "After you set the number of zones, the detector searches for the luminaires. Tap a luminaire: it lights up, so you can tell which one it is.",
        ],
    },
    Topic {
        key: "desk",
        title: "Luxwert auf der Arbeitsfläche",
        paras: &[
            "Der Melder misst die Helligkeit an der Decke. Auf dem Schreibtisch ist es meist anders hell.",
            "Miss mit einem Luxmeter auf der Arbeitsfläche, einmal mit ausgeschalteten und einmal mit eingeschalteten Leuchten. Daraus berechnet der Melder, wie er die Tageslichtsteuerung anpassen muss.",
        ],
        title_en: "Lux level at the work surface",
        paras_en: &[
            "The detector measures the brightness at the ceiling. On the desk it is usually a different brightness.",
            "Measure with a lux meter on the work surface, once with the luminaires off and once with them on. From this the detector calculates how to adjust the daylight control.",
        ],
    },
    Topic {
        key: "relay",
        title: "Relais",
        paras: &[
            "HLK schaltet Heizung, Lüftung oder Klima mit, solange jemand anwesend ist, meist mit längerer Nachlaufzeit als das Licht.",
            "Cut-Off trennt die Leuchten nach längerer Abwesenheit ganz vom Netz und spart so Standby-Strom.",
        ],
        title_en: "Relays",
        paras_en: &[
            "HVAC switches heating, ventilation or air conditioning along while someone is present, usually with a longer switch-off delay than the light.",
            "Cut-Off disconnects the luminaires from the mains completely after a long absence and so saves standby power.",
        ],
    },
    Topic {
        key: "night",
        title: "Nachtmodus",
        paras: &[
            "Im Nachtmodus schaltet der Melder das Licht nur gedimmt ein, damit niemand nachts geblendet wird.",
            "Den Nachtmodus schaltest du über einen Taster oder Schalter ein und aus.",
        ],
        title_en: "Night mode",
        paras_en: &[
            "In night mode the detector only switches the light on dimmed, so nobody is dazzled at night.",
            "You switch night mode on and off with a push button or switch.",
        ],
    },
    Topic {
        key: "scenes",
        title: "Lichtszenen",
        paras: &[
            "Eine Lichtszene speichert für mehrere Leuchten feste Helligkeiten, etwa „Besprechung“ oder „Präsentation“.",
            "Leuchten mit derselben Helligkeit fasst du zu einer Gruppe zusammen. Eine Szene rufst du über einen Taster ab.",
        ],
        title_en: "Light scenes",
        paras_en: &[
            "A light scene stores fixed brightness levels for several luminaires, such as “Meeting” or “Presentation”.",
            "You combine luminaires with the same brightness into a group. You recall a scene with a push button.",
        ],
    },
    Topic {
        key: "tw",
        title: "Tunable White / HCL",
        paras: &[
            "Tunable-White-Leuchten können ihre Farbtemperatur ändern: warmweiß (etwa 2700 K) bis kaltweiß (etwa 6500 K).",
            "HCL (Human Centric Lighting) folgt über den Tag einer Kurve: morgens kühler und heller, abends wärmer und gedämpfter.",
        ],
        title_en: "Tunable White / HCL",
        paras_en: &[
            "Tunable White luminaires can change their color temperature: from warm white (about 2700 K) to cool white (about 6500 K).",
            "HCL (Human Centric Lighting) follows a curve over the day: cooler and brighter in the morning, warmer and softer in the evening.",
        ],
    },
    Topic {
        key: "adjacent",
        title: "Angrenzende Bereiche",
        paras: &[
            "Benachbarte Melder können einander mitteilen, dass sie Bewegung erkannt haben.",
            "So bleibt zum Beispiel im Großraumbüro ein gedimmtes Grundlicht an, solange in einem Nachbarbereich jemand arbeitet.",
        ],
        title_en: "Adjacent areas",
        paras_en: &[
            "Neighboring detectors can tell each other that they have detected motion.",
            "This way, for example in an open-plan office, a dimmed base light stays on as long as someone is working in a neighboring area.",
        ],
    },
    Topic {
        key: "doors",
        title: "Falttüren",
        paras: &[
            "Zwei Räume mit einer Falt- oder Schiebewand können getrennt oder als ein Raum genutzt werden.",
            "Ist die Wand offen, arbeiten die Melder beider Räume zusammen. Ist sie geschlossen, steuert jeder Melder nur seinen Raum.",
        ],
        title_en: "Folding doors",
        paras_en: &[
            "Two rooms with a folding or sliding partition can be used separately or as one room.",
            "When the partition is open, the detectors of both rooms work together. When it is closed, each detector controls only its own room.",
        ],
    },
    Topic {
        key: "comm",
        title: "Master und Sekundär-Melder",
        paras: &[
            "In großen Räumen reicht ein Melder oft nicht aus. Sekundär-Melder erweitern den Erfassungsbereich und melden Bewegung an den Master.",
            "Nur der Master schaltet das Licht. Master und Sekundär-Melder mit derselben Kommunikations-ID gehören zusammen.",
        ],
        title_en: "Master and secondary detectors",
        paras_en: &[
            "In large rooms one detector is often not enough. Secondary detectors extend the detection area and report motion to the master.",
            "Only the master switches the light. A master and secondary detectors with the same communication ID belong together.",
        ],
    },
    Topic {
        key: "tools",
        title: "Werkzeuge",
        paras: &[
            "Hier findest du Gehtest, Kalibrierung, PIN-Schutz, Vorlagen und das Zurücksetzen auf Werkseinstellungen.",
            "Beim Zurücksetzen gehen alle Einstellungen des Melders verloren. Sichere sie vorher als Vorlage, wenn du sie noch brauchst.",
        ],
        title_en: "Tools",
        paras_en: &[
            "Here you find the walk test, calibration, PIN protection, templates and reset to factory settings.",
            "Resetting erases all settings of the detector. Save them as a template first if you still need them.",
        ],
    },
    Topic {
        key: "general",
        title: "Einstellungen",
        paras: &[
            "Ändere die Werte auf dieser Seite und tippe auf „Fertig“. Erst dann werden sie an den Melder übertragen.",
            "Mit dem Pfeil oben links verlässt du die Seite, ohne etwas zu ändern.",
        ],
        title_en: "Settings",
        paras_en: &[
            "Change the values on this page and tap “Done”. Only then are they sent to the detector.",
            "Use the arrow at the top left to leave the page without changing anything.",
        ],
    },
];

/// Manufacturer's customer service per country: name, e-mail, phone
/// (INFO_CUSTOMER_SERVICE_EMAIL / _PHONE in the original's translations).
/// The country name is German; show it with `country_name`.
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

/// Name of a `SUPPORT` country in the language shown right now.
pub fn country_name(de: &'static str) -> &'static str {
    tr(
        de,
        match de {
            "Deutschland" => "Germany",
            "Österreich" => "Austria",
            "Schweiz" => "Switzerland",
            "Belgien" => "Belgium",
            "Niederlande" => "Netherlands",
            "Frankreich" => "France",
            "Dänemark" => "Denmark",
            "Norwegen" => "Norway",
            "Schweden" => "Sweden",
            "Polen" => "Poland",
            "Slowakei" => "Slovakia",
            "International (anderes Land)" => "International (other country)",
            other => other,
        },
    )
}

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
    // German words first, the English equivalents of the titles after them
    if has(&["drehregler", "rotary"]) {
        "rotary"
    } else if has(&["taster", "schalter", "tastverzögerung", "eingang", "button", "input"]) {
        "buttons"
    } else if has(&["arbeitsfläche", "feinabstimmen", "work surface", "fine-tune"]) {
        "desk"
    } else if has(&["zone", "beleuchtungsmodus", "leuchten zuweisen", "multizone", "dali", "lighting mode", "assign luminaires"]) {
        "dali"
    } else if has(&["hlk", "cut-off", "230v-beleuchtung", "hvac", "230v lighting"]) {
        "relay"
    } else if has(&["nacht", "night"]) {
        "night"
    } else if has(&["lichtszene", "gruppe", "light scene", "group"]) {
        "scenes"
    } else if has(&["tunable", "kurve", "hcl", "tbw", "curve"]) {
        "tw"
    } else if has(&["angrenz", "adjacent"]) {
        "adjacent"
    } else if has(&["falttür", "folding door"]) {
        "doors"
    } else if has(&["sekundär", "kommunikation", "nebenmelder", "secondary", "communication"]) {
        "comm"
    } else if has(&["kanal", "nachlauf", "channel", "switch-off delay"]) {
        "channel"
    } else if has(&["luxwert", "helligkeit", "tageslicht", "lux level", "brightness", "daylight"]) {
        "lux"
    } else if has(&["empfindlich", "erfassung", "sektor", "sensitiv", "detection", "sector"]) {
        "sens"
    } else if has(&["pin", "werkseinst", "kalibr", "begeh", "vorlage", "zurücksetzen", "factory", "calibrat", "walk test", "template", "reset"]) {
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
    let resp = resp.on_hover_text(tr("Erklärung", "Explanation"));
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
                ui.label(title(t.title(), if phone { 21.0 } else { 24.0 }));
            });
            ui.add_space(10.0);
            egui::ScrollArea::vertical().max_height(ctx.screen_rect().height() * 0.6).show(ui, |ui| {
                for para in t.paras() {
                    ui.label(RichText::new(*para).size(if phone { 15.5 } else { 17.0 }));
                    ui.add_space(6.0);
                }
            });
            ui.add_space(10.0);
            if crate::widgets::done_button(ui, tr("Verstanden", "Got it"), true) {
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
        // English titles find the same topics
        assert_eq!(key_for_title("Lux level at work surface"), "desk");
        assert_eq!(key_for_title("Fine-tune zone 2"), "desk");
        assert_eq!(key_for_title("Zone 2"), "dali");
        assert_eq!(key_for_title("230V lighting"), "relay");
        assert_eq!(key_for_title("Push button T1"), "buttons");
        assert_eq!(key_for_title("Channel 1"), "channel");
    }

    #[test]
    fn topics_in_both_languages() {
        for t in TOPICS {
            assert!(!t.title_en.is_empty() && t.paras_en.len() == t.paras.len(), "{}", t.key);
        }
        assert_eq!(country_name("Schweiz"), "Schweiz");
    }

    #[test]
    fn contact_links() {
        assert_eq!(tel_link("+49 (0) 7623 966 97-0"), "tel:+497623966970");
        assert_eq!(mail_link("support.de@niko.eu", "Detector+ Frage"), "mailto:support.de@niko.eu?subject=Detector%2B%20Frage");
    }
}
