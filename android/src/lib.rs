// Native part of the Android app: the window loop (android_main) and the
// functions the Java shell (MainActivity) calls.

use jni::JNIEnv;
use jni::objects::JClass;
use jni::sys::{jboolean, jint};
use winit::platform::android::activity::AndroidApp;

static JVM: std::sync::OnceLock<jni::JavaVM> = std::sync::OnceLock::new();
/// MainActivity's class (found once on the Java main thread; other threads
/// cannot look up the app's own classes).
static ACTIVITY_CLASS: std::sync::OnceLock<jni::objects::GlobalRef> = std::sync::OnceLock::new();

/// Screen stays on while a firmware is transferred: MainActivity.keepScreenOn(on).
fn keep_screen_on(on: bool) {
    let (Some(vm), Some(class)) = (JVM.get(), ACTIVITY_CLASS.get()) else { return };
    let Ok(env) = vm.attach_current_thread_permanently() else { return };
    if env.call_static_method(JClass::from(class.as_obj()), "keepScreenOn", "(Z)V", &[jni::objects::JValue::Bool(on as jboolean)]).is_err() {
        let _ = env.exception_clear();
    }
}

/// "Kopieren": MainActivity.copyText(text) puts the text on the Android clipboard.
fn copy_text(text: &str) {
    let (Some(vm), Some(class)) = (JVM.get(), ACTIVITY_CLASS.get()) else { return };
    let Ok(env) = vm.attach_current_thread_permanently() else { return };
    let Ok(jtext) = env.new_string(text) else { return };
    if env.call_static_method(JClass::from(class.as_obj()), "copyText", "(Ljava/lang/String;)V", &[jni::objects::JValue::Object(jtext.into())]).is_err() {
        let _ = env.exception_clear();
    }
}

/// Links and saved files (manual PDFs): MainActivity.openUrl(target).
fn open_url(target: &str) {
    let (Some(vm), Some(class)) = (JVM.get(), ACTIVITY_CLASS.get()) else { return };
    let Ok(env) = vm.attach_current_thread_permanently() else { return };
    let Ok(jtext) = env.new_string(target) else { return };
    if env.call_static_method(JClass::from(class.as_obj()), "openUrl", "(Ljava/lang/String;)V", &[jni::objects::JValue::Object(jtext.into())]).is_err() {
        let _ = env.exception_clear();
    }
}

/// App update: MainActivity.installApk(path) -> 1 installer open, 0 allow first.
fn install_apk(path: &str) -> Result<bool, String> {
    let vm = JVM.get().ok_or("Java nicht bereit")?;
    let class = ACTIVITY_CLASS.get().ok_or("Java nicht bereit")?;
    let env = vm.attach_current_thread_permanently().map_err(|e| e.to_string())?;
    let jpath = env.new_string(path).map_err(|e| e.to_string())?;
    let r = env
        .call_static_method(JClass::from(class.as_obj()), "installApk", "(Ljava/lang/String;)I", &[jni::objects::JValue::Object(jpath.into())])
        .and_then(|v| v.i())
        .map_err(|e| e.to_string())?;
    match r {
        1 => Ok(true),
        0 => Ok(false),
        _ => Err("Das Android-Installationsprogramm ließ sich nicht öffnen.".into()),
    }
}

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
pub extern "system" fn Java_app_detectorplus_MainActivity_nativeInit(env: JNIEnv, class: JClass) {
    if let Ok(vm) = env.get_java_vm() {
        let _ = JVM.set(vm);
        detector_tool::set_ble_thread_start(attach_thread);
    }
    if let Ok(g) = env.new_global_ref(class) {
        let _ = ACTIVITY_CLASS.set(g);
        detector_tool::set_apk_installer(install_apk);
        detector_tool::set_keep_screen_on(keep_screen_on);
        detector_tool::set_clipboard(copy_text);
        detector_tool::set_opener(open_url);
    }
    if let Err(e) = jni_utils::init(&env) {
        eprintln!("Java-Hilfen fehlgeschlagen: {e}");
        return;
    }
    if let Err(e) = btleplug::platform::init(&env) {
        eprintln!("Bluetooth-Start fehlgeschlagen: {e}");
    }
}

/// The phone's language ("de-DE", "en-US" …).
#[unsafe(no_mangle)]
pub extern "system" fn Java_app_detectorplus_MainActivity_nativeLanguage(env: JNIEnv, _class: JClass, tag: jni::objects::JString) {
    if let Ok(s) = env.get_string(tag) {
        detector_tool::set_system_language(&String::from(s));
    }
}

/// Status bar, navigation bar and keyboard sizes in pixels.
#[unsafe(no_mangle)]
pub extern "system" fn Java_app_detectorplus_MainActivity_nativeInsets(_env: JNIEnv, _class: JClass, top: jint, bottom: jint, left: jint, right: jint) {
    detector_tool::set_insets(top, bottom, left, right);
}

/// The phone switched between light and dark.
#[unsafe(no_mangle)]
pub extern "system" fn Java_app_detectorplus_MainActivity_nativeNight(_env: JNIEnv, _class: JClass, night: jboolean) {
    detector_tool::set_system_dark(night != 0);
}
