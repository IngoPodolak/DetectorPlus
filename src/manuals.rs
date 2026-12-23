// Detector manuals ("Melderhandbuch"). The original only opens
// cdn.niko.eu/article/{Sku}_{language}_manualtechnical.pdf in the browser
// (ToolsViewModel::DetectorManualAction). Here every manual can also be
// downloaded once and opened later without internet. See MECHANICS.md.

use crate::cloud::{open_url, Task};
use crate::i18n::tr;
use crate::theme::*;
use eframe::egui::{self, RichText};
use std::path::PathBuf;
use std::sync::mpsc;

pub const CDN: &str = "https://cdn.niko.eu/article/";

/// Languages of the original (MenuInfoLanguageViewModel::CreateLanguageItems).
pub const LANGS: [(&str, &str); 10] = [
    ("de-DE", "Deutsch"),
    ("en-GB", "Englisch"),
    ("nl-NL", "Niederländisch"),
    ("fr-FR", "Französisch"),
    ("it-IT", "Italienisch"),
    ("da-DK", "Dänisch"),
    ("nb-NO", "Norwegisch"),
    ("sv-SE", "Schwedisch"),
    ("pl-PL", "Polnisch"),
    ("sk-SK", "Slowakisch"),
];

/// Infrared detectors named in the original (IR detector picker). The
/// original never builds a manual address for them; the same pattern is tried.
pub const IR_ARTICLES: [&str; 31] = [
    "41-100", "41-400", "41-600", "41-601", "41-620", "41-650ALL", "41-657", "41-680ALL", "41-686", "41-687", "41-700", "41-701", "41-720", "41-721", "41-750", "41-751", "41-752", "41-753", "41-760", "41-761", "41-762", "41-763", "41-770", "41-771", "41-773", "41-774", "41-775", "41-780", "41-781", "41-784", "41-785",
];

/// Name of a manual language as shown in the language list.
fn lang_name(code: &str, de: &'static str) -> &'static str {
    match code {
        "de-DE" => tr("Deutsch", "German"),
        "en-GB" => tr("Englisch", "English"),
        "nl-NL" => tr("Niederländisch", "Dutch"),
        "fr-FR" => tr("Französisch", "French"),
        "it-IT" => tr("Italienisch", "Italian"),
        "da-DK" => tr("Dänisch", "Danish"),
        "nb-NO" => tr("Norwegisch", "Norwegian"),
        "sv-SE" => tr("Schwedisch", "Swedish"),
        "pl-PL" => tr("Polnisch", "Polish"),
        "sk-SK" => tr("Slowakisch", "Slovak"),
        _ => de,
    }
}

pub fn url(sku: &str, lang: &str) -> String {
    format!("{CDN}{sku}_{lang}_manualtechnical.pdf")
}

pub fn dir(lang: &str) -> PathBuf {
    crate::fwupdate::data_dir().join("handbuecher").join(lang)
}

pub fn file(sku: &str, lang: &str) -> PathBuf {
    dir(lang).join(format!("{sku}_{lang}_manualtechnical.pdf"))
}

/// Marker for manuals the server does not have, so they are not asked again.
fn missing_file(lang: &str) -> PathBuf {
    // "_v2": markers written by the old address only (all 404) are not used any more
    dir(lang).join("nicht_vorhanden_v2.txt")
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Unknown,
    Saved,
    Missing,
    Loading,
    Failed,
}

/// Product page of an article on the manufacturer's site; its "Downloads"
/// list links the installation manual (a PDF on dam.nikocdn.eu).
pub const PRODUCT_PAGE: &str = "https://products.niko.eu/";

/// "de-DE" → "de-de"; the product site has no Italian or Norwegian pages.
pub fn page_langs(lang: &str) -> Vec<String> {
    let l = lang.to_lowercase();
    let mut v = Vec::new();
    if !matches!(l.as_str(), "it-it" | "nb-no") {
        v.push(l);
    }
    if !v.iter().any(|x| x == "en-gb") {
        v.push("en-gb".into());
    }
    v
}

pub fn product_page(sku: &str, lang: &str) -> String {
    format!("{PRODUCT_PAGE}{}/article/{sku}", page_langs(lang)[0])
}

/// Manual PDFs linked on a product page (JSON-escaped "\/" allowed). Detector
/// manuals ("…/Manuals/…/Detectors/…") come first.
pub fn manual_links(html: &str) -> Vec<String> {
    let text = html.replace("\\/", "/");
    let mut v: Vec<String> = Vec::new();
    let key = "https://dam.nikocdn.eu/assets/Niko/Documents/Manuals/";
    let mut rest = text.as_str();
    while let Some(i) = rest.find(key) {
        let tail = &rest[i..];
        let end = tail.find(|c: char| c == '"' || c == '\'' || c == '<' || c == '>' || c.is_whitespace()).unwrap_or(tail.len());
        let u = &tail[..end];
        if u.to_lowercase().ends_with(".pdf") && !v.iter().any(|x| x == u) {
            v.push(u.to_string());
        }
        rest = &tail[end.max(1)..];
    }
    v.sort_by_key(|u| if u.contains("/Detectors/") { 0 } else { 1 });
    v
}

fn get_bytes(agent: &ureq::Agent, u: &str) -> Result<Option<Vec<u8>>, String> {
    match agent.get(u).call() {
        Ok(r) => {
            let mut bytes = Vec::new();
            std::io::Read::read_to_end(&mut r.into_reader(), &mut bytes).map_err(|e| e.to_string())?;
            Ok(Some(bytes))
        }
        Err(ureq::Error::Status(403 | 404 | 410, _)) => Ok(None),
        Err(ureq::Error::Status(c, _)) => Err(trf!("Server antwortet mit Fehler {c}.", "Server returned error {c}.")),
        Err(ureq::Error::Transport(t)) => Err(trf!("Keine Internetverbindung: {t}", "No internet connection: {t}")),
    }
}

/// Download one manual. Ok(true) = saved, Ok(false) = not on the server.
/// 1. the article's product page → linked manual PDF (several articles share
///    one manual, so each PDF is loaded once into `_quellen/`),
/// 2. the original's address (cdn.niko.eu/article/…_manualtechnical.pdf).
pub fn download(sku: &str, lang: &str) -> Result<bool, String> {
    let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(60)).user_agent("Mozilla/5.0 (Detector+)").build();
    let save = |bytes: &[u8]| -> Result<bool, String> {
        std::fs::create_dir_all(dir(lang)).map_err(|e| e.to_string())?;
        std::fs::write(file(sku, lang), bytes).map_err(|e| e.to_string())?;
        Ok(true)
    };
    for pl in page_langs(lang) {
        let Some(page) = get_bytes(&agent, &format!("{PRODUCT_PAGE}{pl}/article/{sku}"))? else { continue };
        for link in manual_links(&String::from_utf8_lossy(&page)) {
            let name = link.rsplit('/').next().unwrap_or("handbuch.pdf").replace("%20", " ");
            let cache = dir(lang).join("_quellen").join(&name);
            if let Ok(b) = std::fs::read(&cache) {
                if b.starts_with(b"%PDF") {
                    return save(&b);
                }
            }
            if let Some(b) = get_bytes(&agent, &link)? {
                if b.starts_with(b"%PDF") {
                    if let Some(d) = cache.parent() {
                        let _ = std::fs::create_dir_all(d);
                    }
                    let _ = std::fs::write(&cache, &b);
                    return save(&b);
                }
            }
        }
        break;
    }
    match get_bytes(&agent, &url(sku, lang))? {
        Some(b) if b.starts_with(b"%PDF") => save(&b),
        _ => Ok(false),
    }
}

pub struct Product {
    pub sku: String,
    pub label: String,
    pub ir: bool,
}

pub fn products() -> Vec<Product> {
    let mut v: Vec<Product> = crate::catalog::all()
        .into_iter()
        .map(|m| Product { sku: m.article.to_string(), label: format!("{} · {} · {}", m.short, m.kind.label(), crate::catalog::mount_text(m.mount)), ir: false })
        .collect();
    v.sort_by(|a, b| a.sku.cmp(&b.sku));
    v.extend(IR_ARTICLES.iter().map(|a| Product { sku: a.to_string(), label: "Infrarot-Melder".into(), ir: true }));
    v
}

pub struct Manuals {
    pub lang: String,
    products: Vec<Product>,
    state: std::collections::HashMap<(String, String), State>,
    single: Vec<(String, String, bool, Task<Result<bool, String>>)>,
    bulk: Option<(mpsc::Receiver<(String, Result<bool, String>)>, usize, usize)>,
    msg: Option<(String, bool)>,
    filter: String,
    show_ir: bool,
    pub persist: bool,
}

fn lang_file() -> PathBuf {
    crate::fwupdate::data_dir().join("sprache.txt")
}

/// System language mapped onto the supported list, English otherwise
/// (AppLanguageProvider::GetCurrentSupportedLanguage).
fn default_lang() -> String {
    let sys = std::env::var("LANG").ok().or_else(|| std::env::var("LC_ALL").ok()).unwrap_or_default().to_lowercase();
    let two = sys.get(0..2).unwrap_or("");
    LANGS.iter().find(|(c, _)| c[..2] == *two).map(|(c, _)| c.to_string()).unwrap_or_else(|| "de-DE".into())
}

impl Manuals {
    pub fn new(persist: bool) -> Self {
        let lang = if persist { std::fs::read_to_string(lang_file()).ok().map(|s| s.trim().to_string()).filter(|s| LANGS.iter().any(|(c, _)| c == s)) } else { None }.unwrap_or_else(default_lang);
        let mut m = Manuals { lang, products: products(), state: Default::default(), single: Vec::new(), bulk: None, msg: None, filter: String::new(), show_ir: true, persist };
        m.rescan();
        m
    }

    fn rescan(&mut self) {
        let missing: Vec<String> = std::fs::read_to_string(missing_file(&self.lang)).unwrap_or_default().lines().map(|s| s.trim().to_string()).collect();
        for p in &self.products {
            let k = (self.lang.clone(), p.sku.clone());
            let s = if file(&p.sku, &self.lang).exists() {
                State::Saved
            } else if missing.contains(&p.sku) {
                State::Missing
            } else {
                State::Unknown
            };
            if self.state.get(&k) != Some(&State::Loading) {
                self.state.insert(k, s);
            }
        }
    }

    fn state(&self, sku: &str) -> State {
        self.state.get(&(self.lang.clone(), sku.to_string())).copied().unwrap_or(State::Unknown)
    }

    fn mark_missing(&self, sku: &str) {
        if !self.persist {
            return;
        }
        let _ = std::fs::create_dir_all(dir(&self.lang));
        let mut s = std::fs::read_to_string(missing_file(&self.lang)).unwrap_or_default();
        if !s.lines().any(|l| l.trim() == sku) {
            s.push_str(sku);
            s.push('\n');
            let _ = std::fs::write(missing_file(&self.lang), s);
        }
    }

    /// Open a manual: the saved copy, or download it first (then keep it).
    pub fn open(&mut self, ctx: &egui::Context, sku: &str) {
        let f = file(sku, &self.lang);
        if f.exists() {
            open_url(&f.to_string_lossy());
            return;
        }
        self.fetch(ctx, sku, true);
    }

    fn fetch(&mut self, ctx: &egui::Context, sku: &str, open: bool) {
        let (s, l) = (sku.to_string(), self.lang.clone());
        self.state.insert((l.clone(), s.clone()), State::Loading);
        let (s2, l2) = (s.clone(), l.clone());
        self.single.push((s, l, open, Task::spawn(ctx, move || download(&s2, &l2))));
    }

    fn download_all(&mut self, ctx: &egui::Context) {
        let todo: Vec<String> = self.products.iter().filter(|p| self.show_ir || !p.ir).filter(|p| matches!(self.state(&p.sku), State::Unknown | State::Failed)).map(|p| p.sku.clone()).collect();
        if todo.is_empty() {
            self.msg = Some((tr("Alle Handbücher dieser Sprache sind schon gespeichert.", "All manuals in this language are already saved.").into(), true));
            return;
        }
        for s in &todo {
            self.state.insert((self.lang.clone(), s.clone()), State::Loading);
        }
        let (tx, rx) = mpsc::channel();
        let lang = self.lang.clone();
        let ctx = ctx.clone();
        let n = todo.len();
        std::thread::spawn(move || {
            for s in todo {
                let r = download(&s, &lang);
                let offline = matches!(&r, Err(e) if (e.starts_with("Keine Internetverbindung") || e.starts_with("No internet connection")));
                if tx.send((s, r)).is_err() {
                    return;
                }
                ctx.request_repaint();
                if offline {
                    return;
                }
            }
        });
        self.bulk = Some((rx, 0, n));
        self.msg = None;
    }

    fn poll(&mut self) {
        let mut done = Vec::new();
        self.single.retain(|(s, l, open, t)| match t.poll() {
            Some(r) => {
                done.push((s.clone(), l.clone(), *open, r));
                false
            }
            None => true,
        });
        for (s, l, open, r) in done {
            self.result(&s, &l, r.clone());
            match r {
                Ok(true) if open => open_url(&file(&s, &l).to_string_lossy()),
                Ok(false) if open => self.msg = Some((trf!("Für {s} gibt es kein Handbuch in dieser Sprache.", "There is no manual for {s} in this language."), false)),
                Err(e) => self.msg = Some((e, false)),
                _ => {}
            }
        }
        let mut finished = false;
        let mut results = Vec::new();
        if let Some((rx, got, n)) = &mut self.bulk {
            loop {
                match rx.try_recv() {
                    Ok(x) => {
                        *got += 1;
                        results.push(x);
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        finished = true;
                        break;
                    }
                }
            }
            if *got >= *n {
                finished = true;
            }
        }
        let lang = self.lang.clone();
        for (s, r) in results {
            if let Err(e) = &r {
                self.msg = Some((e.clone(), false));
            }
            self.result(&s, &lang, r);
        }
        if finished {
            self.bulk = None;
            // anything still marked as loading was not reached (no internet)
            for v in self.state.values_mut() {
                if *v == State::Loading {
                    *v = State::Failed;
                }
            }
            if self.msg.is_none() {
                let saved = self.products.iter().filter(|p| self.state(&p.sku) == State::Saved).count();
                self.msg = Some((trf!("Fertig: {saved} Handbücher sind offline verfügbar.", "Done: {saved} manuals are available offline."), true));
            }
        }
    }

    fn result(&mut self, sku: &str, lang: &str, r: Result<bool, String>) {
        let s = match r {
            Ok(true) => State::Saved,
            Ok(false) => {
                if lang == self.lang {
                    self.mark_missing(sku);
                }
                State::Missing
            }
            Err(_) => State::Failed,
        };
        self.state.insert((lang.to_string(), sku.to_string()), s);
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        self.poll();
        if compact(ui) {
            // smartphone (upright or sideways): the whole page scrolls as one
            egui::ScrollArea::vertical().id_salt("man_page").auto_shrink([false, false]).show(ui, |ui| self.page_ui(ui, true));
        } else {
            self.page_ui(ui, false);
        }
    }

    fn page_ui(&mut self, ui: &mut egui::Ui, phone: bool) {
        let ctx = ui.ctx().clone();
        ui.label(title(tr("Handbücher", "Manuals"), title_size(ui, 32.0)));
        ui.add_space(4.0);
        ui.label(RichText::new(tr("Technische Handbücher der Melder. Einmal herunterladen, danach ohne Internet öffnen.", "Technical manuals for the detectors. Download once, then open without internet.")).size(if phone { 15.5 } else { 17.0 }));
        ui.add_space(if phone { 8.0 } else { 14.0 });
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(tr("Sprache", "Language")).size(16.0));
                let cur = LANGS.iter().find(|(c, _)| *c == self.lang).map(|(c, n)| lang_name(c, n)).unwrap_or("");
                egui::ComboBox::from_id_salt("man_lang").selected_text(cur).show_ui(ui, |ui| {
                    for (c, n) in LANGS {
                        if ui.selectable_label(self.lang == c, lang_name(c, n)).clicked() && self.lang != c {
                            self.lang = c.to_string();
                            if self.persist {
                                let _ = std::fs::create_dir_all(crate::fwupdate::data_dir());
                                let _ = std::fs::write(lang_file(), c);
                            }
                            self.rescan();
                        }
                    }
                });
                ui.checkbox(&mut self.show_ir, tr("Infrarot-Melder einbeziehen", "Include infrared detectors"));
            });
            ui.add_space(4.0);
            // buttons: right-aligned on a wide screen, below each other on a phone
            let busy = self.bulk.is_some();
            let bw = if phone { ui.available_width().min(if ui.available_width() < 560.0 { 320.0 } else { 240.0 }) } else { 200.0 };
            let all = egui::Button::new(RichText::new(if busy { tr("Lädt…", "Loading…") } else { tr("Alle herunterladen", "Download all") }).size(16.0).color(ON_AMBER)).fill(AMBER).corner_radius(24.0).min_size(egui::vec2(bw, 42.0));
            let folder = if phone { pill(tr("Ordner öffnen", "Open folder")).min_size(egui::vec2(bw, 42.0)) } else { pill(tr("Ordner öffnen", "Open folder")) };
            let (mut do_all, mut do_folder) = (false, false);
            // Android has no file manager to show a folder in; a PDF opens directly
            let can_folder = !cfg!(target_os = "android");
            if phone && ui.available_width() < 560.0 {
                do_all = ui.add_enabled(!busy, all).clicked();
                if can_folder {
                    do_folder = ui.add(folder).clicked();
                }
            } else if phone {
                // smartphone sideways: side by side
                ui.horizontal(|ui| {
                    do_all = ui.add_enabled(!busy, all).clicked();
                    if can_folder {
                        do_folder = ui.add(folder).clicked();
                    }
                });
            } else {
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if can_folder {
                            do_folder = ui.add(folder).clicked();
                        }
                        do_all = ui.add_enabled(!busy, all).clicked();
                    });
                });
            }
            if do_folder {
                let _ = std::fs::create_dir_all(dir(&self.lang));
                open_url(&dir(&self.lang).to_string_lossy());
            }
            if do_all {
                self.download_all(&ctx);
            }
            let n = self.products.iter().filter(|p| self.show_ir || !p.ir).count();
            let saved = self.products.iter().filter(|p| (self.show_ir || !p.ir) && self.state(&p.sku) == State::Saved).count();
            let missing = self.products.iter().filter(|p| (self.show_ir || !p.ir) && self.state(&p.sku) == State::Missing).count();
            ui.add_space(6.0);
            if let Some((_, got, total)) = &self.bulk {
                ui.add(egui::ProgressBar::new(*got as f32 / (*total).max(1) as f32).text(trf!("{got} von {total}", "{got} of {total}")).fill(AMBER_BAR()));
            }
            ui.label(RichText::new(trf!("{saved} von {n} gespeichert · {missing} gibt es in dieser Sprache nicht", "{saved} of {n} saved · {missing} not available in this language")).color(MUTED()));
            // no folder path on screen: it holds the user or app name
            ui.label(RichText::new(tr("Die Handbücher kommen direkt von der Niko-Website und bleiben auf dem Gerät gespeichert.", "The manuals come straight from the Niko website and stay stored on the device.")).color(MUTED()));
            if let Some((m, ok)) = &self.msg {
                ui.label(RichText::new(m).color(if *ok { GREEN } else { CORAL }));
            }
        });
        ui.add_space(if phone { 8.0 } else { 12.0 });
        ui.horizontal(|ui| {
            if !phone {
                ui.label(tr("Suchen", "Search"));
            }
            let w = if phone { ui.available_width() } else { 280.0 };
            ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text(tr("🔍 Artikelnummer oder Typ suchen", "🔍 Search article number or type")).background_color(CARD_HI()).margin(egui::vec2(10.0, 8.0)).desired_width(w));
        });
        ui.add_space(8.0);
        let f = self.filter.to_lowercase();
        let rows: Vec<(String, String)> = self
            .products
            .iter()
            .filter(|p| self.show_ir || !p.ir)
            .map(|p| (p.sku.clone(), if p.ir { tr("Infrarot-Melder", "Infrared detector").to_string() } else { p.label.clone() }))
            .filter(|(sku, label)| f.is_empty() || sku.to_lowercase().contains(&f) || label.to_lowercase().contains(&f))
            .collect();
        let mut open = None;
        let mut fetch = None;
        let mut assign: Option<String> = None;
        let lang = self.lang.clone();
        // cards instead of the wide table on phones and upright tablets
        let use_cards = phone || ui.available_width() < 1000.0;
        // the buttons of one manual; small pills in the cards so they wrap nicely
        let buttons = |ui: &mut egui::Ui, sku: &String, st: State, open: &mut Option<String>, fetch: &mut Option<String>, assign: &mut Option<String>| {
            let p = |t: &str| if use_cards { egui::Button::new(RichText::new(t).size(15.0).color(ON_AMBER)).fill(AMBER).corner_radius(18.0).min_size(egui::vec2(0.0, 34.0)) } else { pill(t) };
            let g = |t: &str| egui::Button::new(RichText::new(t).size(if use_cards { 15.0 } else { 16.0 })).fill(CARD_HI()).corner_radius(18.0).min_size(egui::vec2(0.0, if use_cards { 34.0 } else { 42.0 }));
            if st == State::Saved {
                if ui.add(p(tr("Öffnen", "Open"))).clicked() {
                    *open = Some(sku.clone());
                }
            } else if st != State::Loading && st != State::Missing && ui.add(p(tr("Herunterladen", "Download"))).clicked() {
                *fetch = Some(sku.clone());
            }
            if st == State::Missing && ui.add(p(tr("Erneut versuchen", "Try again"))).clicked() {
                *fetch = Some(sku.clone());
            }
            if matches!(st, State::Missing | State::Failed) && ui.add(g(tr("Online ansehen", "View online"))).on_hover_text(tr("Produktseite mit Downloads im Browser öffnen", "Open the product page with downloads in the browser")).clicked() {
                open_url(&product_page(sku, &lang));
            }
            if st != State::Saved && st != State::Loading && ui.add(g(tr("PDF zuordnen…", "Assign PDF…"))).on_hover_text(tr("Ein selbst heruntergeladenes Handbuch für diesen Melder speichern", "Save a manual you downloaded yourself for this detector")).clicked() {
                *assign = Some(sku.clone());
            }
        };
        let state_text = |st: State| match st {
            State::Saved => (tr("offline verfügbar", "available offline"), GREEN),
            State::Missing => (tr("nicht vorhanden", "not available"), MUTED()),
            State::Loading => (tr("lädt…", "loading…"), AMBER_TEXT()),
            State::Failed => (tr("Fehler", "Error"), CORAL),
            State::Unknown => (tr("nicht geladen", "not downloaded"), MUTED()),
        };
        if use_cards {
            // one small card per manual
            let mut list = |ui: &mut egui::Ui| {
                for (sku, label) in &rows {
                    let st = self.state(sku);
                    let (t, c) = state_text(st);
                    card_frame().inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(sku).size(16.0).family(bold()));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(RichText::new(t).size(13.5).color(c)));
                        });
                        ui.label(RichText::new(label).size(14.0).color(MUTED()));
                        ui.horizontal_wrapped(|ui| buttons(ui, sku, st, &mut open, &mut fetch, &mut assign));
                    });
                    ui.add_space(8.0);
                }
            };
            if phone {
                // the page itself scrolls
                list(ui);
            } else {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| list(ui));
            }
        } else {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                card_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    egui::Grid::new("manuals").num_columns(4).striped(true).spacing([24.0, 10.0]).show(ui, |ui| {
                        for (sku, label) in &rows {
                            ui.label(RichText::new(sku).strong());
                            ui.label(RichText::new(label).color(MUTED()));
                            let st = self.state(sku);
                            let (t, c) = state_text(st);
                            ui.label(RichText::new(t).color(c));
                            ui.horizontal(|ui| buttons(ui, sku, st, &mut open, &mut fetch, &mut assign));
                            ui.end_row();
                        }
                    });
                });
            });
        }
        if let Some(s) = open {
            self.open(&ctx, &s);
        }
        if let Some(s) = fetch {
            self.fetch(&ctx, &s, false);
        }
        if let Some(s) = assign {
            if let Some(src) = crate::files::pick(Some(&trf!("Handbuch für {s}", "Manual for {s}")), "PDF", &["pdf"]) {
                let r = std::fs::create_dir_all(dir(&self.lang)).and_then(|_| std::fs::copy(&src, file(&s, &self.lang)));
                match r {
                    Ok(_) => {
                        self.state.insert((self.lang.clone(), s.clone()), State::Saved);
                        self.msg = Some((trf!("Handbuch für {s} gespeichert.", "Manual for {s} saved."), true));
                    }
                    Err(e) => self.msg = Some((trf!("Konnte die Datei nicht speichern: {e}", "Could not save the file: {e}"), false)),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_address() {
        assert_eq!(url("353-750321", "de-DE"), "https://cdn.niko.eu/article/353-750321_de-DE_manualtechnical.pdf");
        assert_eq!(products().iter().filter(|p| !p.ir).count(), 49);
        assert_eq!(product_page("353-652421", "de-DE"), "https://products.niko.eu/de-de/article/353-652421");
        assert_eq!(page_langs("it-IT"), vec!["en-gb".to_string()]);
    }

    /// Needs internet: `cargo test live_manual -- --ignored`.
    #[test]
    #[ignore]
    fn live_manual() {
        assert_eq!(download("353-652421", "de-DE"), Ok(true));
        assert!(std::fs::read(file("353-652421", "de-DE")).unwrap().starts_with(b"%PDF"));
    }

    #[test]
    fn links_from_product_page() {
        let html = r#"{"a":"https:\/\/dam.nikocdn.eu\/assets\/Niko\/Documents\/Datasheets\/PD353-652421_dede.pdf","b":"https:\/\/dam.nikocdn.eu\/assets\/Niko\/Documents\/Manuals\/Wygwam\/Drift%20og%20vedligehold.pdf","c":"https:\/\/dam.nikocdn.eu\/assets\/Niko\/Documents\/Manuals\/Wygwam\/Detectors\/PM353-P4XM4X-SM.pdf"}"#;
        let l = manual_links(html);
        assert_eq!(l[0], "https://dam.nikocdn.eu/assets/Niko/Documents/Manuals/Wygwam/Detectors/PM353-P4XM4X-SM.pdf");
        assert_eq!(l.len(), 2);
    }
}
