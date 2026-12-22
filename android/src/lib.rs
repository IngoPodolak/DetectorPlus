// Entry point Android calls when the app starts.

use winit::platform::android::activity::AndroidApp;

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    if let Err(e) = detector_tool::run_android(app) {
        eprintln!("Detector+ beendet: {e}");
    }
}
