// Main window, laid out like the original "Detector tool":
// technology choice at start (LoginDetectorTypePage: Bluetooth / Infrared /
// I don't know), then a home with two tabs "Bluetooth®" and "IR"
// (HomePage -> BleDetectorsPage / IRDetectorsPage) and a menu with the
// current project, templates and info.

use crate::ble::{Ble, Cmd, Event};
use crate::detector::DetectorTool;
use crate::graphics;
use crate::ir::IrTool;
use crate::i18n::{Sprache, tr};
use crate::theme::*;
use eframe::egui::{self, Align2, Color32, FontId, RichText, Sense, Stroke, pos2, vec2};

#[derive(PartialEq, Clone, Copy)]
enum Page {
    Start,
    Bluetooth,
    Ir,
    Projects,
    Firmware,
    Cloud,
    Manuals,
    About,
}

/// Window presets ("Ansicht"). The layout itself follows the window width:
/// below `theme::PHONE_MAX_W` the smartphone layout is used.
#[derive(PartialEq, Clone, Copy, Debug)]
pub enum View {
    Phone,
    PhoneLandscape,
    Tablet,
    TabletPortrait,
}

impl View {
    pub fn from_arg(s: &str) -> Self {
        match s {
            "phone" | "smartphone" | "handy" => View::Phone,
            "phone-quer" | "handy-quer" | "landscape" => View::PhoneLandscape,
            "tablet-hoch" | "portrait" => View::TabletPortrait,
            _ => View::Tablet,
        }
    }
    pub fn size(self) -> [f32; 2] {
        match self {
            View::Phone => [400.0, 860.0],
            View::PhoneLandscape => [860.0, 400.0],
            View::Tablet => [1280.0, 800.0],
            View::TabletPortrait => [820.0, 1100.0],
        }
    }
    fn label(self) -> &'static str {
        match self {
            View::Phone => tr("Smartphone (hochkant)", "Smartphone (portrait)"),
            View::PhoneLandscape => tr("Smartphone (quer)", "Smartphone (landscape)"),
            View::Tablet => tr("Tablet (quer)", "Tablet (landscape)"),
            View::TabletPortrait => tr("Tablet (hochkant)", "Tablet (portrait)"),
        }
    }
    /// The same device turned by 90°.
    fn turned(self) -> Self {
        match self {
            View::Phone => View::PhoneLandscape,
            View::PhoneLandscape => View::Phone,
            View::Tablet => View::TabletPortrait,
            View::TabletPortrait => View::Tablet,
        }
    }
}

pub struct DetectorApp {
    page: Page,
    /// Pages visited before, for the back button.
    history: Vec<Page>,
    last_page: Page,
    view: View,
    detectors: DetectorTool,
    fw: crate::fwupdate::FwUpdate,
    cloud: crate::cloud::Cloud,
    manuals: crate::manuals::Manuals,
    ir: IrTool,
    ble: Option<Ble>,
    ble_state: String,
    project: String,
    projects: Vec<String>,
    new_project: String,
    screenshot: Option<std::path::PathBuf>,
    frame: u32,
    shot_requested: bool,
    /// customer service: chosen country (index into help::SUPPORT) and
    /// whether the phone page is open
    support_country: usize,
    support_phone: bool,
    /// explanation screen to open on the first frame (route "hilfe:<thema>")
    pending_help: Option<String>,
    /// side menu (slides in from the left)
    drawer_open: bool,
    /// time the current page was shown, for the gentle fade-in
    page_shown_at: f64,
    /// the light/dark choice is saved for the next start (not in screenshot runs)
    save_theme: bool,
    /// the language choice is saved for the next start (not in screenshot runs)
    save_lang: bool,
    /// updating the app itself (GitHub releases)
    update: crate::appupdate::AppUpdate,
    update_checked: bool,
}

impl DetectorApp {
    pub fn new(screenshot: Option<std::path::PathBuf>, start: Option<String>, view: View) -> Self {
        // light/dark: `--theme hell|dunkel|system` or DETECTOR_THEME for this run,
        // otherwise the saved choice; screenshot runs are light unless asked
        let asked = theme_from_args();
        let saved = if screenshot.is_none() { load_saved() } else { None };
        set_mode(asked.or(saved).unwrap_or(if screenshot.is_some() { Darstellung::Hell } else { Darstellung::System }));
        let save_theme = screenshot.is_none() && asked.is_none();
        // language: `--lang de|en|system` for this run, otherwise the saved
        // choice; the first start follows the system, screenshots are German
        let lang_asked = crate::i18n::from_args();
        let lang_saved = if screenshot.is_none() { crate::i18n::load_saved() } else { None };
        crate::i18n::set_choice(lang_asked.or(lang_saved).unwrap_or(if screenshot.is_some() { Sprache::Deutsch } else { Sprache::System }));
        let save_lang = screenshot.is_none() && lang_asked.is_none();
        let mut detectors = DetectorTool::new();
        let mut ir = IrTool::new();
        ir.persist = screenshot.is_none();
        // the screenshot run neither reads nor writes the saved firmware/list
        let mut fw = crate::fwupdate::FwUpdate::new(screenshot.is_none());
        let mut support_phone = false;
        let mut update = crate::appupdate::AppUpdate::new(screenshot.is_none());
        if screenshot.is_none() {
            // the old program file of the last update is not needed any more
            crate::appupdate::cleanup();
        }
        let drawer_open = start.as_deref() == Some("menu");
        let pending_help = start.as_deref().and_then(|s| s.strip_prefix("hilfe:")).map(str::to_string);
        let page = match start.as_deref() {
            Some("about") | Some("kundendienst") => Page::About,
            Some("kundendienst-telefon") => {
                support_phone = true;
                Page::About
            }
            Some(s) if s.starts_with("hilfe:") => match s {
                "hilfe:ir" => Page::Ir,
                "hilfe:firmware" => Page::Firmware,
                "hilfe:manuals" => Page::Manuals,
                _ => Page::Bluetooth,
            },
            Some("firmware") => Page::Firmware,
            // as if a newer version were published (screenshot check)
            Some("app-update") => {
                update.demo_available();
                Page::About
            }
            Some("start-update") => {
                update.demo_available();
                Page::Start
            }
            Some("cloud") => Page::Cloud,
            Some("handbuch") | Some("manuals") => Page::Manuals,
            Some("firmware-auto") => {
                fw.start_demo(crate::fwupdate::UpdateMode::All);
                Page::Firmware
            }
            Some("firmware-auswahl") => {
                fw.start_demo(crate::fwupdate::UpdateMode::Selected);
                Page::Firmware
            }
            // note about an internal error last time (screenshot check)
            Some("firmware-absturz") => {
                fw.crash_note = true;
                fw.log_line("10:B9:F7:30:00:11 353-600021: Update gestartet (230 V Master, Demo)");
                fw.log_line("Interner Fehler beim letzten Mal: Beispiel");
                Page::Firmware
            }
            Some("firmware-manuell") => {
                fw.start_demo(crate::fwupdate::UpdateMode::Manual);
                Page::Firmware
            }
            Some("melder") | Some("bluetooth") => Page::Bluetooth,
            Some("melder-unbekannt") => {
                detectors.open_unknown_list();
                Page::Bluetooth
            }
            Some("ir") => Page::Ir,
            Some("ir-suche") => {
                ir.open_demo_find();
                Page::Ir
            }
            Some("ir-settings") => {
                ir.open_demo_settings();
                Page::Ir
            }
            Some("projekte") => Page::Projects,
            Some("dashboard") => {
                detectors.open_first_dashboard(4);
                Page::Bluetooth
            }
            Some("fine") | Some("walk") | Some("info") | Some("channel") | Some("sens") => {
                detectors.open_tab(4, start.as_deref().unwrap_or(""));
                Page::Bluetooth
            }
            Some("functions") | Some("dali") => {
                detectors.open_tab(15, start.as_deref().unwrap_or(""));
                Page::Bluetooth
            }
            Some("start") | Some("menu") => Page::Start,
            Some("melder-auswahl") => {
                detectors.select_first();
                Page::Bluetooth
            }
            Some("demo") => {
                detectors.set_demo(true);
                Page::Bluetooth
            }
            Some(s) if ir.open_route(s) => Page::Ir,
            Some(s) if detectors.open_route(s) => Page::Bluetooth,
            // the app opens on its start page
            _ => Page::Start,
        };
        DetectorApp {
            page,
            history: Vec::new(),
            last_page: page,
            view,
            detectors,
            fw,
            cloud: crate::cloud::Cloud::new(),
            manuals: crate::manuals::Manuals::new(screenshot.is_none()),
            ir,
            ble: None,
            ble_state: String::new(),
            project: tr("Mein Projekt", "My project").into(),
            projects: vec![tr("Mein Projekt", "My project").into()],
            new_project: String::new(),
            screenshot,
            frame: 0,
            shot_requested: false,
            support_country: 0,
            support_phone,
            pending_help,
            drawer_open,
            page_shown_at: 0.0,
            save_theme,
            save_lang,
            update,
            update_checked: false,
        }
    }

    /// Bluetooth is started only when the person asks for real devices, so the
    /// screenshot check and demo use never touch the radio.
    fn ble_send(&mut self, ctx: &egui::Context, cmd: Cmd) {
        if self.ble.is_none() {
            self.ble = Some(Ble::start(ctx.clone(), None));
            self.ble_state = tr("Bluetooth wird gestartet…", "Starting Bluetooth…").into();
        }
        if let Some(b) = &self.ble {
            b.send(cmd);
        }
    }

    fn pump_ble(&mut self, ctx: &egui::Context) {
        let mut out: Vec<crate::ble::Cmd> = self.detectors.requests.drain(..).collect();
        out.extend(self.ir.take_requests());
        out.extend(self.fw.requests.drain(..));
        for c in out {
            self.ble_send(ctx, c);
        }
        let events = match &self.ble {
            Some(b) => b.poll(),
            None => return,
        };
        for e in events {
            match &e {
                Event::NoAdapter(m) => {
                    self.ble_state = m.clone();
                    self.detectors.real_status = m.clone();
                }
                Event::AdapterReady(info) => self.ble_state = trf!("Bluetooth bereit ({info})", "Bluetooth ready ({info})"),
                Event::Scanning(on) => {
                    self.detectors.real_status = if *on { tr("Suche läuft…", "Searching…").into() } else { tr("Suche beendet.", "Search finished.").into() };
                }
                Event::Device(f) => {
                    for list in [&mut self.detectors.real_found, &mut self.fw.real_found] {
                        if let Some(x) = list.iter_mut().find(|x| x.id == f.id) {
                            *x = crate::ble::merge_found(x, f);
                        } else {
                            list.push(f.clone());
                        }
                    }
                }
                Event::Error(m) => self.ble_state = m.clone(),
                Event::Det(d) => self.detectors.on_det_event(d, ctx.input(|i| i.time)),
                Event::Fw(f) => self.fw.on_event(f),
                _ => {}
            }
            self.ir.on_event(&e);
        }
    }

    /// Project title and the Bluetooth® / IR tabs, shown above the lists
    /// (HomePage: "Project name: …", tab with amber underline).
    fn list_header(&mut self, ui: &mut egui::Ui) {
        let landscape = landscape_ctx(ui.ctx());
        if !landscape {
            ui.label(crate::theme::title(trf!("Projektname: {}", "Project name: {}", self.project), title_size(ui, 30.0)).color(STRONG_GREY()));
            ui.add_space(if compact(ui) { 8.0 } else { 18.0 });
        }
        let fs = title_size(ui, 24.0);
        ui.horizontal(|ui| {
            if landscape {
                // smartphone sideways: project name next to the tabs to save height
                let p = trf!("Projekt: {}", "Project: {}", self.project);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(p).size(15.0).family(bold()).color(STRONG_GREY()));
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| self.list_tabs(ui, fs));
                });
            } else {
                self.list_tabs(ui, fs);
            }
        });
        ui.add_space(if landscape { 6.0 } else { 14.0 });
    }

    fn list_tabs(&mut self, ui: &mut egui::Ui, fs: f32) {
        let h = if landscape_ctx(ui.ctx()) { 40.0 } else { 48.0 };
        {
            for (p, name) in [(Page::Bluetooth, "Bluetooth®"), (Page::Ir, "IR")] {
                let sel = self.page == p;
                let g = ui.painter().layout_no_wrap(name.to_string(), crate::theme::bold_font(fs), TEXT());
                let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 40.0, h), Sense::click());
                let painter = ui.painter();
                let col = if sel { STRONG_GREY() } else { crate::widgets::LIGHT_GREY() };
                painter.text(r.center_top() + vec2(0.0, h * 0.375), Align2::CENTER_CENTER, name, crate::theme::bold_font(fs), col);
                if sel {
                    painter.rect_filled(egui::Rect::from_min_max(egui::pos2(r.left(), r.bottom() - 4.0), r.right_bottom()), 0.0, AMBER);
                }
                if resp.clicked() {
                    self.page = p;
                }
            }
        }
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.set_height(if landscape_ctx(ui.ctx()) { 42.0 } else { 56.0 });
            // plain hamburger like the original; opens the side menu
            let (r, resp) = ui.allocate_exact_size(vec2(44.0, 40.0), Sense::click());
            let hov = ui.ctx().animate_bool_with_time(resp.id.with("hover"), resp.hovered(), 0.12);
            for k in -1..=1 {
                let y = r.center().y + k as f32 * 8.0;
                // the lines spread a little under the pointer
                let half = 13.0 + if k == 0 { 0.0 } else { 2.0 * hov };
                ui.painter().line_segment([pos2(r.center().x - half, y), pos2(r.center().x + half, y)], Stroke::new(3.4_f32, TEXT()));
            }
            if resp.on_hover_text(tr("Menü", "Menu")).clicked() {
                self.drawer_open = !self.drawer_open;
            }
            // back arrow (also Esc and the mouse's back button)
            let can_back = self.can_go_back();
            let (r, resp) = ui.allocate_exact_size(vec2(40.0, 40.0), if can_back { Sense::click() } else { Sense::hover() });
            let col = if !can_back { DISABLED() } else if resp.hovered() { MUTED() } else { TEXT() };
            graphics::chevron(ui.painter(), r.center(), col, true);
            if can_back && resp.on_hover_text(tr("Zurück", "Back")).clicked() {
                self.go_back();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (r, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
                graphics::app_mark(ui.painter(), r);
                // explanation screen of the open overview page
                let key = match self.page {
                    Page::Ir => Some("ir"),
                    Page::Firmware => Some("firmware"),
                    Page::Cloud => Some("cloud"),
                    Page::Manuals => Some("manuals"),
                    Page::Projects => Some("projects"),
                    _ => None,
                };
                if let Some(k) = key {
                    crate::help::mark(ui, k);
                }
                if !compact(ui) {
                    ui.label(RichText::new("Detector+").color(MUTED()));
                }
                if !self.ble_state.is_empty() && !compact(ui) {
                    ui.add_space(16.0);
                    ui.label(RichText::new(&self.ble_state).small().color(MUTED()));
                }
            });
        });
    }

    fn can_go_back(&self) -> bool {
        !self.history.is_empty() || (self.page == Page::Bluetooth && !self.detectors.in_list()) || (self.page == Page::About && self.support_phone)
    }

    /// Back: first inside the open page (detector page, IR step), then to
    /// the page shown before.
    fn go_back(&mut self) {
        let inner = match self.page {
            Page::Bluetooth => self.detectors.back(),
            Page::Ir => self.ir.back(),
            Page::About if self.support_phone => {
                self.support_phone = false;
                true
            }
            _ => false,
        };
        if inner {
            return;
        }
        if let Some(p) = self.history.pop() {
            self.page = p;
            self.last_page = p;
        }
    }

    fn start(&mut self, ui: &mut egui::Ui) {
        // scrolls when the screen is low (smartphone turned sideways)
        egui::ScrollArea::vertical().id_salt("start_page").auto_shrink([false, false]).show(ui, |ui| self.start_body(ui));
    }

    /// Start page: app name, sign-in state and one white card per area
    /// (Bluetooth®, Universal RC, demo, firmware, manuals, sign-in, info).
    fn start_body(&mut self, ui: &mut egui::Ui) {
        let phone = compact(ui);
        let w = ui.available_width().min(760.0);
        let pad = ((ui.available_width() - w) / 2.0).max(0.0);
        let since = ui.input(|i| i.time) - self.page_shown_at;
        let mut pick: Option<u8> = None;
        ui.horizontal(|ui| {
            ui.add_space(pad);
            ui.vertical(|ui| {
                ui.set_width(w);
                ui.add_space(if phone { 6.0 } else { 26.0 });
                ui.label(title("Detector+", title_size(ui, 32.0)));
                ui.add_space(2.0);
                let state = if self.cloud.logged_in() { tr("Angemeldet · alle Funktionen", "Logged in · all features") } else { tr("Ohne Anmeldung · Bluetooth®- und Infrarot-Funktionen", "Not logged in · Bluetooth® and infrared features") };
                ui.label(RichText::new(state).size(if phone { 14.0 } else { 15.5 }).color(crate::widgets::GREY_TEXT()));
                ui.add_space(if phone { 10.0 } else { 18.0 });
                // a newer version of the app is out
                self.update.banner(ui);
                let items: [(graphics::Pic, &str, &str); 7] = [
                    (graphics::Pic::Dome, tr("Bluetooth®-Melder", "Bluetooth® detectors"), tr("Melder in der Nähe suchen, verbinden und einstellen", "Find, connect and set up nearby detectors")),
                    (graphics::Pic::Remote, tr("Universal RC Sender", "Universal RC transmitter"), tr("Infrarot-Melder über den BLE-IR-Adapter", "Infrared detectors via the BLE-IR adapter")),
                    (graphics::Pic::Flask, tr("Demo-Modus", "Demo mode"), tr("Ohne Gerät ausprobieren", "Try it without a device")),
                    (graphics::Pic::Sun, tr("Firmware-Update", "Firmware update"), tr("Firmware laden, Melder aktualisieren – auch offline", "Download firmware, update detectors – also offline")),
                    (graphics::Pic::Book, tr("Handbücher", "Manuals"), tr("Technische Handbücher, offline verfügbar", "Technical manuals, available offline")),
                    (graphics::Pic::Bulb, if self.cloud.logged_in() { tr("Konto", "Account") } else { tr("Anmelden", "Log in") }, tr("Projekte, Vorlagen & Einstellungen in der Cloud (Konto nötig)", "Projects, templates & settings in the cloud (account required)")),
                    (graphics::Pic::Info, tr("Info & Kundendienst", "Info & customer service"), tr("Version, Hilfe und Kontakt", "Version, help and contact")),
                ];
                for (k, (pic, t, sub)) in items.into_iter().enumerate() {
                    if start_card(ui, k, pic, t, sub, since) {
                        pick = Some(k as u8);
                    }
                    ui.add_space(if phone { 10.0 } else { 14.0 });
                }
            });
        });
        match pick {
            Some(0) => {
                self.detectors.set_demo(false);
                self.page = Page::Bluetooth;
            }
            Some(1) => self.page = Page::Ir,
            Some(2) => {
                self.detectors.set_demo(true);
                self.page = Page::Bluetooth;
            }
            Some(3) => self.page = Page::Firmware,
            Some(4) => self.page = Page::Manuals,
            Some(5) => self.page = Page::Cloud,
            Some(6) => self.page = Page::About,
            _ => {}
        }
    }

    /// The side menu: slides in from the left over a dimmed page. Entries
    /// with pictograms that grow under the finger or pointer.
    fn drawer(&mut self, ctx: &egui::Context) {
        let t = ctx.animate_bool_with_time(egui::Id::new("drawer_anim"), self.drawer_open, 0.22);
        if t <= 0.0 {
            return;
        }
        let ease = 1.0 - (1.0 - t).powi(3);
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("drawer_dim")).order(egui::Order::Middle).fixed_pos(screen.min).show(ctx, |ui| {
            let resp = ui.allocate_rect(screen, Sense::click());
            ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha((130.0 * ease) as u8));
            if resp.clicked() {
                self.drawer_open = false;
            }
        });
        let w = (screen.width() * 0.85).min(340.0);
        let x0 = screen.left() - w * (1.0 - ease);
        let rect = egui::Rect::from_min_size(pos2(x0, screen.top()), vec2(w, screen.height()));
        let mut go: Option<Page> = None;
        let mut view: Option<View> = None;
        let mut turn = false;
        let mut look: Option<Darstellung> = None;
        let mut lang: Option<Sprache> = None;
        egui::Area::new(egui::Id::new("drawer")).order(egui::Order::Foreground).fixed_pos(rect.min).show(ctx, |ui| {
            ui.painter().rect_filled(rect.translate(vec2(3.0, 0.0)), 0.0, Color32::from_black_alpha((30.0 * ease) as u8));
            ui.painter().rect_filled(rect, 0.0, BG());
            ui.set_clip_rect(rect);
            let inner = rect.shrink2(vec2(16.0, 14.0));
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner), |ui| {
                ui.set_width(inner.width());
                egui::ScrollArea::vertical().id_salt("drawer_scroll").show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
                        graphics::app_mark(ui.painter(), r);
                        ui.label(title("Detector+", 22.0));
                    });
                    ui.label(RichText::new(trf!("Projekt: {}", "Project: {}", self.project)).size(14.0).color(crate::widgets::GREY_TEXT()));
                    ui.add_space(10.0);
                    let entries: [(graphics::Pic, &str, Page); 8] = [
                        (graphics::Pic::Home, tr("Startseite", "Home"), Page::Start),
                        (graphics::Pic::Dome, tr("Bluetooth®-Melder", "Bluetooth® detectors"), Page::Bluetooth),
                        (graphics::Pic::Remote, tr("Infrarot-Melder", "Infrared detectors"), Page::Ir),
                        (graphics::Pic::DocT, tr("Projekte & Vorlagen", "Projects & templates"), Page::Projects),
                        (graphics::Pic::Sun, tr("Firmware-Update", "Firmware update"), Page::Firmware),
                        (graphics::Pic::Cloud, "Cloud", Page::Cloud),
                        (graphics::Pic::Book, tr("Handbücher", "Manuals"), Page::Manuals),
                        (graphics::Pic::Info, tr("Info & Kundendienst", "Info & customer service"), Page::About),
                    ];
                    for (k, (pic, name, page)) in entries.into_iter().enumerate() {
                        if drawer_entry(ui, k, pic, name, self.page == page, ease) {
                            go = Some(page);
                        }
                    }
                    ui.add_space(10.0);
                    ui.separator();
                    ui.label(RichText::new(tr("Ansicht", "View")).size(14.0).color(crate::widgets::GREY_TEXT()));
                    for v in [View::Phone, View::PhoneLandscape, View::Tablet, View::TabletPortrait] {
                        if ui.radio(self.view == v, v.label()).clicked() {
                            view = Some(v);
                        }
                    }
                    if ui.button(tr("Gerät drehen (hochkant ↔ quer)", "Rotate device (portrait ↔ landscape)")).clicked() {
                        turn = true;
                    }
                    ui.add_space(10.0);
                    ui.separator();
                    ui.label(RichText::new(tr("Darstellung", "Appearance")).size(14.0).color(crate::widgets::GREY_TEXT()));
                    for m in Darstellung::ALL {
                        if ui.radio(mode() == m, m.label()).clicked() {
                            look = Some(m);
                        }
                    }
                    ui.add_space(10.0);
                    ui.separator();
                    ui.label(RichText::new("Sprache / Language").size(14.0).color(crate::widgets::GREY_TEXT()));
                    for s in Sprache::ALL {
                        if ui.radio(crate::i18n::choice() == s, s.label()).clicked() {
                            lang = Some(s);
                        }
                    }
                });
            });
        });
        if let Some(p) = go {
            self.page = p;
            self.drawer_open = false;
        }
        if let Some(v) = view {
            self.view = v;
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(v.size().into()));
            self.drawer_open = false;
        }
        if let Some(m) = look {
            // the menu stays open, so the new look is seen at once
            self.set_look(ctx, m);
        }
        if let Some(s) = lang {
            self.set_lang(ctx, s);
        }
        if turn {
            self.view = self.view.turned();
            let s = screen.size();
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(s.y, s.x)));
            self.drawer_open = false;
        }
    }

    fn projects(&mut self, ui: &mut egui::Ui) {
        ui.heading(tr("Projekte & Vorlagen", "Projects & templates"));
        ui.add_space(8.0);
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(tr("Projekte", "Projects")).size(18.0).strong());
            for p in self.projects.clone() {
                ui.horizontal(|ui| {
                    let sel = p == self.project;
                    if ui.selectable_label(sel, &p).clicked() {
                        self.project = p.clone();
                    }
                    if sel {
                        ui.label(RichText::new(tr("aktiv", "active")).small().color(AMBER_TEXT()));
                    }
                });
            }
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.new_project).hint_text(tr("Neues Projekt", "New project")).desired_width(220.0));
                if ui.button(tr("+ Anlegen", "+ Create")).clicked() && !self.new_project.trim().is_empty() {
                    let n = self.new_project.trim().to_string();
                    self.projects.push(n.clone());
                    self.project = n;
                    self.new_project.clear();
                }
            });
        });
        ui.add_space(8.0);
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(tr("Eingestellte Melder", "Configured detectors")).size(18.0).strong());
            if self.detectors.configured.is_empty() {
                ui.label(RichText::new(tr("Noch keine Melder übertragen.", "No detectors transferred yet.")).color(MUTED()));
            }
            for n in &self.detectors.configured {
                ui.label(format!("✔ {n}"));
            }
        });
        ui.add_space(8.0);
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(tr("Meine Vorlagen", "My templates")).size(18.0).strong());
            if self.detectors.templates.is_empty() {
                ui.label(RichText::new(tr("Speichere bei einem Melder unter „Info“ eine Vorlage, um Einstellungen auf andere Melder derselben Technik zu übertragen.", "Save a template under \"Info\" on a detector to transfer settings to other detectors of the same technology.")).color(MUTED()));
            }
            let mut del = None;
            for (k, (n, kind, _)) in self.detectors.templates.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(n).strong());
                    ui.label(RichText::new(kind.label()).color(kind.color()));
                    if ui.small_button(tr("Löschen", "Delete")).clicked() {
                        del = Some(k);
                    }
                });
            }
            if let Some(k) = del {
                self.detectors.templates.remove(k);
            }
        });
    }

    fn about(&mut self, ui: &mut egui::Ui) {
        if self.support_phone {
            self.support_phone_ui(ui);
            return;
        }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.about_body(ui));
    }

    /// "Kontaktieren Sie uns": the phone number of the chosen country with a
    /// call button (MenuInfoCustomerServicePhoneViewModel).
    fn support_phone_ui(&mut self, ui: &mut egui::Ui) {
        let (country, _, phone) = crate::help::SUPPORT[self.support_country.min(crate::help::SUPPORT.len() - 1)];
        ui.horizontal(|ui| {
            let (r, resp) = ui.allocate_exact_size(vec2(36.0, 40.0), Sense::click());
            graphics::chevron(ui.painter(), r.center(), if resp.hovered() { MUTED() } else { TEXT() }, true);
            if resp.on_hover_text(tr("Zurück", "Back")).clicked() {
                self.support_phone = false;
            }
        });
        ui.add_space(8.0);
        ui.label(title(tr("Kontaktieren Sie uns", "Contact us"), title_size(ui, 30.0)));
        ui.add_space(6.0);
        ui.label(RichText::new(tr("Der Kundendienst ist während der Geschäftszeiten erreichbar.", "Customer service can be reached during business hours.")).size(17.0));
        ui.add_space(14.0);
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(crate::help::country_name(country)).size(15.0).color(crate::widgets::GREY_TEXT()));
            ui.label(RichText::new(phone).size(24.0).family(bold()));
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if crate::widgets::grey_button(ui, tr("Anrufen", "Call")) {
                    crate::cloud::open_url(&crate::help::tel_link(phone));
                }
                if crate::widgets::grey_button(ui, tr("Nummer kopieren", "Copy number")) {
                    crate::clip::copy(ui.ctx(), phone.to_string());
                }
            });
        });
    }

    fn about_body(&mut self, ui: &mut egui::Ui) {
        ui.label(title("Info", title_size(ui, 30.0)));
        ui.add_space(8.0);
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(format!("Detector+ {}", env!("CARGO_PKG_VERSION"))).size(18.0).family(bold()));
            ui.label(tr("Bluetooth®-Melder (230 V und DALI-2) einstellen, Firmware aktualisieren und Infrarot-Melder über einen BLE-IR-Adapter ansprechen.", "Set up Bluetooth® detectors (230 V and DALI-2), update firmware and control infrared detectors through a BLE-IR adapter."));
            ui.add_space(6.0);
            ui.label(RichText::new(tr("Bluetooth®-Melder: echte Verbindung, Demo-Melder zum Ausprobieren.", "Bluetooth® detectors: real connection, demo detectors to try out.")).color(MUTED()));
            ui.label(RichText::new(tr("Infrarot: echte Verbindung zum BLE-IR-Adapter, 41-400/41-700 und alle Universal-RC-Melder.", "Infrared: real connection to the BLE-IR adapter, 41-400/41-700 and all Universal RC detectors.")).color(MUTED()));
            ui.label(RichText::new(tr("Unabhängiges Projekt, nicht vom Hersteller der Melder.", "Independent project, not from the detector manufacturer.")).color(MUTED()));
        });
        // updating the app itself
        ui.add_space(18.0);
        ui.label(title(tr("App-Update", "App update"), title_size(ui, 26.0)));
        ui.add_space(4.0);
        self.update.card(ui);
        // light / dark look (also in the side menu)
        ui.add_space(18.0);
        ui.label(title(tr("Darstellung", "Appearance"), title_size(ui, 26.0)));
        ui.add_space(4.0);
        let mut look = None;
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                for m in Darstellung::ALL {
                    if ui.radio(mode() == m, m.label()).clicked() {
                        look = Some(m);
                    }
                    ui.add_space(12.0);
                }
            });
            ui.label(RichText::new(tr("„System“ folgt der Einstellung des Geräts (hell oder dunkel).", "“System” follows the device setting (light or dark).")).color(MUTED()));
        });
        if let Some(m) = look {
            self.set_look(ui.ctx(), m);
        }
        // language (also in the side menu)
        ui.add_space(18.0);
        ui.label(title("Sprache / Language", title_size(ui, 26.0)));
        ui.add_space(4.0);
        let mut lang = None;
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                for s in Sprache::ALL {
                    if ui.radio(crate::i18n::choice() == s, s.label()).clicked() {
                        lang = Some(s);
                    }
                    ui.add_space(12.0);
                }
            });
            ui.label(RichText::new(tr("„System“ folgt der Sprache des Geräts (Deutsch, sonst Englisch).", "“System” follows the device language (German, otherwise English).")).color(MUTED()));
        });
        if let Some(s) = lang {
            self.set_lang(ui.ctx(), s);
        }
        // customer service (MenuInfoCustomerServiceViewModel): contact,
        // e-mail and website of the detectors' manufacturer per country
        ui.add_space(18.0);
        ui.label(title(tr("Kundendienst", "Customer service"), title_size(ui, 26.0)));
        ui.add_space(4.0);
        ui.label(RichText::new(tr("Fragen zu den Meldern selbst beantwortet der Kundendienst des Herstellers. Wähle dein Land:", "Questions about the detectors themselves are answered by the manufacturer's customer service. Choose your country:")).size(16.0));
        ui.add_space(6.0);
        let support = crate::help::SUPPORT;
        let k = self.support_country.min(support.len() - 1);
        let w = ui.available_width().min(380.0);
        egui::ComboBox::from_id_salt("support_country")
            .width(w)
            .selected_text(RichText::new(crate::help::country_name(support[k].0)).size(16.0))
            .show_ui(ui, |ui| {
                for (j, (c, _, _)) in support.iter().enumerate() {
                    ui.selectable_value(&mut self.support_country, j, crate::help::country_name(c));
                }
            });
        ui.add_space(10.0);
        let (_, mail, phone) = support[self.support_country.min(support.len() - 1)];
        if crate::widgets::nav_card(ui, graphics::Icon::Phone, tr("Kontaktieren Sie uns", "Contact us"), &[phone.to_string()]) {
            self.support_phone = true;
        }
        ui.add_space(10.0);
        if crate::widgets::nav_card(ui, graphics::Icon::Mail, tr("E-Mail senden", "Send e-mail"), &[mail.to_string()]) {
            crate::cloud::open_url(&crate::help::mail_link(mail, tr("Frage zu einem Melder", "Question about a detector")));
        }
        ui.add_space(10.0);
        if crate::widgets::nav_card(ui, graphics::Icon::Globe, tr("Website besuchen", "Visit website"), &["www.niko.eu".to_string()]) {
            crate::cloud::open_url(crate::help::SUPPORT_WEBSITE);
        }
        ui.add_space(10.0);
    }

    /// Light / dark / system chosen: switch at once and remember it.
    fn set_look(&mut self, ctx: &egui::Context, m: Darstellung) {
        set_mode(m);
        if self.save_theme {
            save(m);
        }
        crate::theme::sync(ctx);
    }

    /// Deutsch / English / System chosen: switch at once and remember it.
    fn set_lang(&mut self, ctx: &egui::Context, s: Sprache) {
        crate::i18n::set_choice(s);
        if self.save_lang {
            crate::i18n::save(s);
        }
        ctx.request_repaint();
    }

    fn handle_screenshot(&mut self, ctx: &egui::Context) {
        let Some(path) = self.screenshot.clone() else { return };
        self.frame += 1;
        ctx.request_repaint();
        if self.frame >= 120 && !self.shot_requested {
            self.shot_requested = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
        let shot = ctx.input(|i| {
            i.raw.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(img) = shot {
            let [w, h] = img.size;
            let mut buf = Vec::with_capacity(w * h * 4);
            for p in &img.pixels {
                buf.extend_from_slice(&[p.r(), p.g(), p.b(), 255]);
            }
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Some(im) = image::RgbaImage::from_raw(w as u32, h as u32, buf) {
                if let Err(e) = im.save(&path) {
                    eprintln!("Bild konnte nicht gespeichert werden: {e}");
                }
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl eframe::App for DetectorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // light/dark follows the choice and (for "System") the system theme
        crate::theme::sync(ctx);
        self.handle_screenshot(ctx);
        if let Some(k) = self.pending_help.take() {
            crate::help::open(ctx, &k);
        }
        self.pump_ble(ctx);
        if !self.update_checked {
            self.update_checked = true;
            self.update.check_at_start(ctx);
        }
        self.update.poll(ctx);
        // the screen stays on while a firmware is transferred
        crate::awake::keep(self.fw.transferring());
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
        // Esc or the mouse's back button = back
        let back_key = ctx.input(|i| i.key_pressed(egui::Key::Escape) || i.pointer.button_pressed(egui::PointerButton::Extra1));
        if back_key && self.drawer_open {
            self.drawer_open = false;
        } else if back_key && ctx.memory(|m| m.focused().is_none()) && self.can_go_back() {
            self.go_back();
        }
        let phone = compact_ctx(ctx);
        let side: i8 = if phone { 12 } else { 40 };
        egui::TopBottomPanel::top("top")
            .frame(egui::Frame::new().fill(SIDEBAR()).inner_margin(egui::Margin::symmetric(if phone { 8 } else { 26 }, 4)))
            .show(ctx, |ui| self.top_bar(ui));
        // a new page fades in gently
        let fade = ((ctx.input(|i| i.time) - self.page_shown_at) / 0.22).clamp(0.0, 1.0) as f32;
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG()).inner_margin(egui::Margin { left: side, right: side, top: 10, bottom: if phone { 10 } else { 20 } }))
            .show(ctx, |ui| {
                ui.set_opacity(0.35 + 0.65 * fade);
                self.page_ui(ui)
            });
        crate::help::show(ctx);
        self.drawer(ctx);
        self.after_frame(ctx);
    }
}

impl DetectorApp {
    fn page_ui(&mut self, ui: &mut egui::Ui) {
        match self.page {
                Page::Start => self.start(ui),
                Page::Bluetooth => {
                    if self.detectors.in_list() {
                        self.list_header(ui);
                    }
                    self.detectors.ui(ui)
                }
                Page::Ir => {
                    self.list_header(ui);
                    self.ir.ui(ui)
                }
                Page::Projects => {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.projects(ui));
                }
                Page::Firmware => self.fw.ui(ui, &mut self.detectors),
                Page::Cloud => self.cloud.ui(ui),
                Page::Manuals => self.manuals.ui(ui),
                Page::About => self.about(ui),
        }
    }

    fn after_frame(&mut self, ctx: &egui::Context) {
        // requests from the detector pages (manual, firmware page …)
        self.detectors.logged_in = self.cloud.logged_in();
        for r in std::mem::take(&mut self.detectors.app_requests) {
            match r {
                crate::pages::AppRequest::Manual(sku) => {
                    self.manuals.open(ctx, &sku);
                    self.page = Page::Manuals;
                }
                crate::pages::AppRequest::Firmware => self.page = Page::Firmware,
                crate::pages::AppRequest::Cloud => self.page = Page::Cloud,
                crate::pages::AppRequest::WalkView => self.detectors.show_walk(),
            }
        }
        // remember the page before for the back button
        if self.page != self.last_page {
            self.history.push(self.last_page);
            if self.history.len() > 30 {
                self.history.remove(0);
            }
            self.last_page = self.page;
            self.page_shown_at = ctx.input(|i| i.time);
            self.drawer_open = false;
        }
        // the automatic update keeps running while other pages are open
        if self.page != Page::Firmware && self.fw.auto {
            let now = ctx.input(|i| i.time);
            self.fw.tick(now, &mut self.detectors);
        }
    }
}

/// Look asked for at start: `--theme hell|dunkel|system` on the command line
/// or the environment variable DETECTOR_THEME (for screenshots and tests).
fn theme_from_args() -> Option<Darstellung> {
    let args: Vec<String> = std::env::args().collect();
    let arg = args.iter().position(|a| a == "--theme").and_then(|i| args.get(i + 1)).and_then(|s| Darstellung::from_key(s));
    arg.or_else(|| std::env::var("DETECTOR_THEME").ok().and_then(|s| Darstellung::from_key(&s)))
}

/// One white card of the start page: pictogram, bold title, grey line and a
/// small arrow. Cards slide in one after the other when the page opens; under
/// the pointer the pictogram grows and the card lifts a little.
fn start_card(ui: &mut egui::Ui, k: usize, pic: graphics::Pic, title_text: &str, sub: &str, since: f64) -> bool {
    let phone = compact(ui);
    let w = ui.available_width();
    let (ix, tx, f1, f2) = if phone { (34.0, 70.0, 16.5, 13.0) } else { (48.0, 92.0, 18.0, 14.5) };
    let wrap = (w - tx - 40.0).max(80.0);
    let g1 = ui.painter().layout(title_text.to_string(), FontId::new(f1, bold()), TEXT(), wrap);
    let g2 = ui.painter().layout(sub.to_string(), FontId::proportional(f2), crate::widgets::GREY_TEXT(), wrap);
    let h = (g1.size().y + g2.size().y + if phone { 30.0 } else { 40.0 }).max(if phone { 66.0 } else { 82.0 });
    let (r, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    // entrance: fade and slide up, one card after the other
    let a = (((since - 0.05 * k as f64) / 0.32).clamp(0.0, 1.0)) as f32;
    let ease = 1.0 - (1.0 - a).powi(3);
    let r = r.translate(vec2(0.0, 14.0 * (1.0 - ease)));
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("hover"), resp.hovered(), 0.15);
    let p = ui.painter();
    p.rect_filled(r.translate(vec2(0.0, 2.0 + 2.0 * hov)), 18.0, Color32::from_black_alpha(((8.0 + 16.0 * hov) * ease) as u8));
    p.rect_filled(r, 18.0, CARD().gamma_multiply(ease));
    let ic = pos2(r.left() + ix, r.center().y);
    if hov > 0.0 {
        p.circle_filled(ic, 22.0 * hov, AMBER.gamma_multiply(0.25 * hov * ease));
    }
    graphics::pictogram(p, ic, pic, TEXT().gamma_multiply(ease), 1.05 * (1.0 + 0.22 * hov));
    let ty = r.center().y - (g1.size().y + 4.0 + g2.size().y) / 2.0;
    let g1h = g1.size().y;
    p.galley(pos2(r.left() + tx, ty), g1, TEXT().gamma_multiply(ease));
    p.galley(pos2(r.left() + tx, ty + g1h + 4.0), g2, crate::widgets::GREY_TEXT().gamma_multiply(ease));
    // small arrow, moves right under the pointer
    let cx = r.right() - 24.0 + 4.0 * hov;
    let s = Stroke::new(1.4_f32, crate::widgets::GREY_TEXT().gamma_multiply(ease));
    p.line_segment([pos2(cx - 3.0, r.center().y - 6.0), pos2(cx + 2.0, r.center().y)], s);
    p.line_segment([pos2(cx + 2.0, r.center().y), pos2(cx - 3.0, r.center().y + 6.0)], s);
    resp.clicked()
}

/// One entry of the side menu; the pictogram grows under the pointer and
/// the chosen page is marked with an amber bar.
fn drawer_entry(ui: &mut egui::Ui, k: usize, pic: graphics::Pic, name: &str, active: bool, open: f32) -> bool {
    let w = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(vec2(w, 50.0), Sense::click());
    // entries follow the sliding menu with a small delay each
    let a = ((open - 0.04 * k as f32) / (1.0 - 0.3)).clamp(0.0, 1.0);
    let r = r.translate(vec2(-24.0 * (1.0 - a), 0.0));
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("hover"), resp.hovered(), 0.12);
    let p = ui.painter();
    if active || hov > 0.0 {
        p.rect_filled(r, 12.0, if active { CARD() } else { CARD().gamma_multiply(hov) });
    }
    if active {
        p.rect_filled(egui::Rect::from_min_size(r.left_top() + vec2(0.0, 10.0), vec2(4.0, r.height() - 20.0)), 2.0, AMBER);
    }
    let ic = pos2(r.left() + 30.0, r.center().y);
    p.circle_filled(ic, 19.0 * (1.0 + 0.15 * hov), if active { AMBER } else { AMBER.gamma_multiply(0.18 + 0.5 * hov) });
    graphics::pictogram(p, ic, pic, (if active { ON_AMBER } else { TEXT() }).gamma_multiply(a), 0.8 * (1.0 + 0.25 * hov));
    p.text(pos2(r.left() + 62.0 + 3.0 * hov, r.center().y), Align2::LEFT_CENTER, name, FontId::new(16.5, if active { bold() } else { egui::FontFamily::Proportional }), TEXT().gamma_multiply(a));
    resp.clicked()
}
