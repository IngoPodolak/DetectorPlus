// Keeps the screen on (and the computer awake) while a firmware is being
// transferred: a phone or laptop going to sleep breaks the Bluetooth
// transfer off. Android: window flag through the Java shell; Windows:
// SetThreadExecutionState; elsewhere nothing.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

static ON: AtomicBool = AtomicBool::new(false);

/// Android: MainActivity.keepScreenOn, set by the Android part.
pub static HOOK: std::sync::OnceLock<fn(bool)> = std::sync::OnceLock::new();

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn SetThreadExecutionState(flags: u32) -> u32;
}

/// Asked for every frame; only a change is passed on.
pub fn keep(on: bool) {
    if ON.swap(on, Relaxed) == on {
        return;
    }
    if let Some(f) = HOOK.get() {
        f(on);
    }
    #[cfg(windows)]
    {
        const ES_CONTINUOUS: u32 = 0x8000_0000;
        const ES_SYSTEM_REQUIRED: u32 = 0x0000_0001;
        const ES_DISPLAY_REQUIRED: u32 = 0x0000_0002;
        // SAFETY: plain Windows call without pointers
        unsafe {
            SetThreadExecutionState(if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED } else { ES_CONTINUOUS });
        }
    }
}
