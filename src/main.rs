// Desktop rebuild of the Android "Detector tool" 2.02: Bluetooth detectors and
// infrared detectors through a BLE-IR adapter.

mod app;
mod ble;
mod bootloader;
mod catalog;
mod niko;
mod cloud;
mod cyacd;
mod detble;
mod detector;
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

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let mut screenshot: Option<std::path::PathBuf> = None;
    let mut start_page: Option<String> = None;
    let mut view = app::View::Tablet;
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
            _ => {}
        }
        i += 1;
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

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Detector+")
        .with_inner_size(view.size())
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
        use eframe::egui_winit::winit::platform::macos::EventLoopBuilderExtMacOS;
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
