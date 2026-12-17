//! Where the app keeps and finds its files on this computer.
//!
//! Never use `env!("CARGO_MANIFEST_DIR")` at runtime: it is the build machine's
//! path. Files shipped with the app are found next to the executable.

use std::path::PathBuf;

/// Folder name under the OS config and data folders.
const APP_FOLDER: &str = env!("CARGO_PKG_NAME");

/// The app's config folder, e.g. `%APPDATA%\warehouse-delivery-proof` or
/// `~/.config/warehouse-delivery-proof`. `None` if the OS reports no config folder.
pub fn config_dir() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join(APP_FOLDER))
}

/// The folder holding the executable, where bundled files ship.
#[allow(
    dead_code,
    reason = "the first bundled file arrives with the HEIC sample (ticket 02)"
)]
pub fn bundle_dir() -> std::io::Result<PathBuf> {
    let exe = std::env::current_exe()?;
    Ok(exe
        .parent()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(".")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundle_dir_is_the_running_executables_folder() {
        let exe = std::env::current_exe().unwrap();
        assert_eq!(bundle_dir().unwrap(), exe.parent().unwrap());
    }

    #[test]
    fn config_dir_is_named_after_the_crate() {
        if let Some(dir) = config_dir() {
            assert!(dir.ends_with("warehouse-delivery-proof"), "{dir:?}");
        }
    }
}
