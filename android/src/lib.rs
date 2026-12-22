// Native part of the Android app: the window loop (android_main) and the
// functions the Java shell (MainActivity) calls.

use jni::JNIEnv;
use jni::objects::JClass;
use jni::sys::{jboolean, jint};
use winit::platform::android::activity::AndroidApp;

static JVM: std::sync::OnceLock<jni::JavaVM> = std::sync::OnceLock::new();

/// Bluetooth threads talk to Java, so each one is attached to the Java VM.
fn attach_thread() {
    if let Some(vm) = JVM.get() {
        let _ = vm.attach_current_thread_permanently();
    }
}

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    if let Err(e) = detector_tool::run_android(app) {
        eprintln!("Detector+ beendet: {e}");
    }
}

/// Called once from MainActivity.onCreate on the Java main thread, so the
/// Bluetooth bridge finds the app's Java classes.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_ingopodolak_detectorplus_MainActivity_nativeInit(env: JNIEnv, _class: JClass) {
    if let Ok(vm) = env.get_java_vm() {
        let _ = JVM.set(vm);
        detector_tool::set_ble_thread_start(attach_thread);
    }
    if let Err(e) = jni_utils::init(&env) {
        eprintln!("Java-Hilfen fehlgeschlagen: {e}");
        return;
    }
    if let Err(e) = btleplug::platform::init(&env) {
        eprintln!("Bluetooth-Start fehlgeschlagen: {e}");
    }
}

/// Status bar, navigation bar and keyboard sizes in pixels.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_ingopodolak_detectorplus_MainActivity_nativeInsets(_env: JNIEnv, _class: JClass, top: jint, bottom: jint, left: jint, right: jint) {
    detector_tool::set_insets(top, bottom, left, right);
}

/// The phone switched between light and dark.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_ingopodolak_detectorplus_MainActivity_nativeNight(_env: JNIEnv, _class: JClass, night: jboolean) {
    detector_tool::set_system_dark(night != 0);
}
