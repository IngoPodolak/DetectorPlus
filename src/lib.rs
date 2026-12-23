// Detector+: Bluetooth detectors and infrared detectors through a BLE-IR
// adapter. The desktop program (main.rs) and the Android app (android/) both
// start from here.

/// Desktop app ID (Linux window class, Flatpak, macOS bundle): neutral, no
/// personal name.
pub const APP_ID: &str = "app.detectorplus.DetectorPlus";

#[macro_use]
mod i18n;
mod app;
mod appupdate;
mod awake;
mod ble;
mod bootloader;
mod clip;
mod crash;
mod catalog;
mod niko;
mod cloud;
mod cyacd;
mod detble;
mod detector;
mod files;
mod flows;
mod fwupdate;
mod help;
mod page_buttons;
mod page_dali;
mod page_functions;
mod page_tools;
mod pages;
mod sensor;
mod widgets;
mod graphics;
mod ir;
mod manuals;
mod protocol;
mod theme;
mod urc;
mod urc_ui;

use eframe::egui;

/// Desktop start with the command line arguments.
#[cfg(not(target_os = "android"))]
pub fn run_desktop() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let mut screenshot: Option<std::path::PathBuf> = None;
    let mut start_page: Option<String> = None;
    let mut view = app::View::Tablet;
    let mut size: Option<[f32; 2]> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--screenshot" if i + 1 < args.len() => {
                screenshot = Some(args[i + 1].clone().into());
                i += 1;
            }
            "--page" if i + 1 < args.len() => {
                start_page = Some(args[i + 1].clone());
                i += 1;
            }
            "--view" if i + 1 < args.len() => {
                view = app::View::from_arg(&args[i + 1]);
                i += 1;
            }
            // `--size 456x900`: exact window size in points (checks for phones)
            "--size" if i + 1 < args.len() => {
                if let Some((w, h)) = args[i + 1].split_once('x').and_then(|(w, h)| Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?))) {
                    size = Some([w, h]);
                }
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }

    // `--write-icon <file.png> <size>`: draws the app icon (for the packages)
    if let Some(i) = args.iter().position(|a| a == "--write-icon") {
        let file = args.get(i + 1).cloned().unwrap_or_else(|| "icon.png".into());
        let size = args.get(i + 2).and_then(|s| s.parse().ok()).unwrap_or(256);
        if let Err(e) = graphics::app_icon(size).save(&file) {
            eprintln!("{e}");
        }
        return Ok(());
    }

    // `--ble-scan`: list nearby Bluetooth LE devices for 8 s and exit
    // (diagnostics for the BLE-IR adapter, no window).
    if args.iter().any(|a| a == "--ble-scan") {
        let b = ble::Ble::start(egui::Context::default(), None);
        b.send(ble::Cmd::StartScan);
        let t0 = std::time::Instant::now();
        let mut seen = std::collections::HashMap::new();
        while t0.elapsed().as_secs() < 8 {
            for e in b.poll() {
                match e {
                    ble::Event::Device(f) => {
                        seen.insert(f.address.clone(), f);
                    }
                    ble::Event::NoAdapter(m) | ble::Event::Error(m) => println!("{m}"),
                    ble::Event::AdapterReady(i) => println!("Adapter: {i}"),
                    _ => {}
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        for f in seen.values() {
            println!("{}  {:>4} dBm  {:<24} services={:?}", f.address, f.rssi.unwrap_or(0), f.name, f.services);
        }
        println!("{} Geräte gefunden", seen.len());
        return Ok(());
    }

    if screenshot.is_none() {
        crash::install();
    }
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Detector+")
        .with_app_id(APP_ID)
        .with_icon(egui::IconData { rgba: graphics::app_icon(64).into_raw(), width: 64, height: 64 })
        .with_inner_size(size.unwrap_or(view.size()))
        .with_min_inner_size([340.0, 520.0]);
    if screenshot.is_some() {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }

    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    #[cfg(target_os = "macos")]
    if screenshot.is_some() {
        use winit::platform::macos::EventLoopBuilderExtMacOS;
        options.event_loop_builder = Some(Box::new(|b| {
            b.with_activate_ignoring_other_apps(false);
        }));
    }

    eframe::run_native(
        "Detector+",
        options,
        Box::new(move |cc| {
            theme::apply(&cc.egui_ctx);
            Ok(Box::new(app::DetectorApp::new(screenshot, start_page, view)))
        }),
    )
}

/// Android start: full screen in the phone view, data in the app's own folder.
#[cfg(target_os = "android")]
pub fn run_android(android: winit::platform::android::activity::AndroidApp) -> eframe::Result<()> {
    if let Some(dir) = android.internal_data_path() {
        let _ = fwupdate::APP_DIR.set(dir);
    }
    crash::install();
    // wgpu (Vulkan): the OpenGL path drew broken letters on some phones
    let options = eframe::NativeOptions {
        android_app: Some(android),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native(
        "Detector+",
        options,
        Box::new(|cc| {
            theme::apply(&cc.egui_ctx);
            Ok(Box::new(SafeArea(app::DetectorApp::new(None, None, app::View::Phone))))
        }),
    )
}

/// Space taken by the status bar, navigation bar and keyboard on Android, in
/// screen pixels (top, bottom, left, right). The Java part of the app reports
/// it whenever it changes.
#[cfg(target_os = "android")]
static INSETS: [std::sync::atomic::AtomicU32; 4] = [const { std::sync::atomic::AtomicU32::new(0) }; 4];

/// Called by the Android shell (MainActivity) with the current system bar /
/// keyboard sizes in pixels.
#[cfg(target_os = "android")]
pub fn set_insets(top: i32, bottom: i32, left: i32, right: i32) {
    use std::sync::atomic::Ordering::Relaxed;
    for (slot, v) in INSETS.iter().zip([top, bottom, left, right]) {
        slot.store(v.max(0) as u32, Relaxed);
    }
}

/// Android: function that makes a Bluetooth thread known to Java.
#[cfg(target_os = "android")]
pub fn set_ble_thread_start(f: fn()) {
    let _ = ble::THREAD_START.set(f);
}

/// Android: function that hands a downloaded APK to the system installer
/// (app update); Ok(false) = installing from this app must be allowed first.
#[cfg(target_os = "android")]
pub fn set_apk_installer(f: fn(&str) -> Result<bool, String>) {
    let _ = appupdate::APK_INSTALLER.set(f);
}

/// Android: function that keeps the screen on (firmware transfer).
#[cfg(target_os = "android")]
pub fn set_keep_screen_on(f: fn(bool)) {
    let _ = awake::HOOK.set(f);
}

/// Android: function that puts text on the system clipboard ("Kopieren").
#[cfg(target_os = "android")]
pub fn set_clipboard(f: fn(&str)) {
    let _ = clip::HOOK.set(f);
}

/// Android: function that opens links and saved files (manual PDFs) in a fitting app.
#[cfg(target_os = "android")]
pub fn set_opener(f: fn(&str)) {
    let _ = cloud::OPENER.set(f);
}

/// Android: the phone's language ("de-DE", "en-US" …) for "Sprache: System".
#[cfg(target_os = "android")]
pub fn set_system_language(tag: &str) {
    i18n::set_system_language(tag);
}

/// Called by the Android shell when the phone switches between light and dark.
#[cfg(target_os = "android")]
pub fn set_system_dark(dark: bool) {
    theme::set_system_dark_hint(Some(dark));
}

/// Keeps the app out from under the status bar, the navigation bar and the
/// on-screen keyboard.
#[cfg(target_os = "android")]
struct SafeArea(app::DetectorApp);

#[cfg(target_os = "android")]
impl eframe::App for SafeArea {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        use std::sync::atomic::Ordering::Relaxed;
        let ppp = ctx.pixels_per_point();
        let [t, b, l, r] = [0, 1, 2, 3].map(|i| INSETS[i].load(Relaxed) as f32 / ppp);
        let fill = ctx.style().visuals.panel_fill;
        let empty = egui::Frame::NONE.fill(fill);
        if t > 0.5 {
            egui::TopBottomPanel::top("safe_top").exact_height(t).show_separator_line(false).frame(empty).show(ctx, |_| {});
        }
        if b > 0.5 {
            egui::TopBottomPanel::bottom("safe_bottom").exact_height(b).show_separator_line(false).frame(empty).show(ctx, |_| {});
        }
        if l > 0.5 {
            egui::SidePanel::left("safe_left").exact_width(l).resizable(false).show_separator_line(false).frame(empty).show(ctx, |_| {});
        }
        if r > 0.5 {
            egui::SidePanel::right("safe_right").exact_width(r).resizable(false).show_separator_line(false).frame(empty).show(ctx, |_| {});
        }
        self.0.update(ctx, frame);
    }
}
