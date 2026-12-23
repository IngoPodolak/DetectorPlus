// Crash notes: when the program runs into an internal error, what happened
// and where is written to `absturz.txt` in the app's data folder (the Android
// shell writes Java errors to the same file). At the next start the note goes
// into the update log and the file is removed.

use crate::i18n::tr;
use std::io::Write;
use std::path::PathBuf;

pub fn file() -> PathBuf {
    crate::fwupdate::data_dir().join("absturz.txt")
}

/// Record internal errors (panics) of every thread, then carry on as before.
pub fn install() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let what = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| tr("unbekannt", "unknown").into());
        let place = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let thread = std::thread::current().name().unwrap_or(tr("ohne Namen", "unnamed")).to_string();
        let stamp = chrono::Local::now().format("%d.%m.%Y %H:%M:%S");
        let line = trf!("{stamp} Detector+ {} – Fehler im Ablauf „{thread}“: {what} ({place})", "{stamp} Detector+ {} – Error in thread \"{thread}\": {what} ({place})", env!("CARGO_PKG_VERSION"));
        let _ = std::fs::create_dir_all(crate::fwupdate::data_dir());
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file()) {
            let _ = writeln!(f, "{line}");
        }
        before(info);
    }));
}

/// The notes of the last run (and removes them).
pub fn take() -> Vec<String> {
    let text = std::fs::read_to_string(file()).unwrap_or_default();
    let _ = std::fs::remove_file(file());
    text.lines().filter(|l| !l.trim().is_empty()).map(|l| l.chars().take(600).collect()).collect()
}
