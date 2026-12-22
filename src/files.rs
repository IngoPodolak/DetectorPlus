// File open/save dialogs. Desktop: the system dialog (rfd). Android has no
// such dialog in this build yet, so the functions return None there.

use std::path::PathBuf;

/// Lets the person pick an existing file.
#[allow(unused_variables)]
pub fn pick(title: Option<&str>, filter: &str, exts: &[&str]) -> Option<PathBuf> {
    #[cfg(not(target_os = "android"))]
    {
        let mut d = rfd::FileDialog::new().add_filter(filter, exts);
        if let Some(t) = title {
            d = d.set_title(t);
        }
        d.pick_file()
    }
    #[cfg(target_os = "android")]
    {
        None
    }
}

/// Lets the person choose where to save a file.
#[allow(unused_variables)]
pub fn save(name: &str, filter: &str, exts: &[&str]) -> Option<PathBuf> {
    #[cfg(not(target_os = "android"))]
    {
        rfd::FileDialog::new().set_file_name(name).add_filter(filter, exts).save_file()
    }
    #[cfg(target_os = "android")]
    {
        None
    }
}
