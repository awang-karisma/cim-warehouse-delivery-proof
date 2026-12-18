//! Start Bukti Kirim hidden with the computer.

use std::path::PathBuf;

const ENTRY_NAME: &str = "Bukti Kirim";
pub const START_HIDDEN_FLAG: &str = "--start-hidden";

pub trait StartOnBoot: Send + Sync {
    fn set_enabled(&self, enabled: bool) -> Result<(), String>;
}

pub fn system() -> Result<Box<dyn StartOnBoot>, String> {
    let executable = current_executable()?;
    #[cfg(windows)]
    {
        return Ok(Box::new(WindowsRunKey { executable }));
    }
    #[cfg(not(windows))]
    {
        let directory = dirs::config_dir()
            .ok_or_else(|| "no OS config folder".to_owned())?
            .join("autostart");
        Ok(Box::new(XdgAutostart::new(directory, executable)))
    }
}

fn current_executable() -> Result<PathBuf, String> {
    if let Some(appimage) = std::env::var_os("APPIMAGE") {
        return Ok(appimage.into());
    }
    std::env::current_exe().map_err(|error| error.to_string())
}

#[cfg(not(windows))]
pub struct XdgAutostart {
    directory: PathBuf,
    executable: PathBuf,
}

#[cfg(not(windows))]
impl XdgAutostart {
    pub fn new(directory: impl Into<PathBuf>, executable: impl Into<PathBuf>) -> Self {
        Self {
            directory: directory.into(),
            executable: executable.into(),
        }
    }

    fn path(&self) -> PathBuf {
        self.directory.join("warehouse-delivery-proof.desktop")
    }
}

#[cfg(not(windows))]
impl StartOnBoot for XdgAutostart {
    fn set_enabled(&self, enabled: bool) -> Result<(), String> {
        let path = self.path();
        if enabled {
            std::fs::create_dir_all(&self.directory).map_err(|error| error.to_string())?;
            let executable = self.executable.to_string_lossy().replace('"', "\\\"");
            let content = format!(
                "[Desktop Entry]\nType=Application\nName={ENTRY_NAME}\nExec=\"{executable}\" {START_HIDDEN_FLAG}\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"
            );
            std::fs::write(path, content).map_err(|error| error.to_string())
        } else {
            match std::fs::remove_file(path) {
                Ok(()) => Ok(()),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(error) => Err(error.to_string()),
            }
        }
    }
}

#[cfg(windows)]
struct WindowsRunKey {
    executable: PathBuf,
}

#[cfg(windows)]
impl StartOnBoot for WindowsRunKey {
    fn set_enabled(&self, enabled: bool) -> Result<(), String> {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;
        let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
            .create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")
            .map_err(|error| error.to_string())?;
        if enabled {
            key.set_value(
                ENTRY_NAME,
                &format!("\"{}\" {START_HIDDEN_FLAG}", self.executable.display()),
            )
            .map_err(|error| error.to_string())
        } else {
            match key.delete_value(ENTRY_NAME) {
                Ok(()) => Ok(()),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(error) => Err(error.to_string()),
            }
        }
    }
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;

    #[test]
    fn xdg_autostart_can_register_and_unregister() {
        let temp = tempfile::tempdir().unwrap();
        let boot = XdgAutostart::new(temp.path(), "/opt/Bukti Kirim/warehouse.exe");
        boot.set_enabled(true).unwrap();
        let entry = std::fs::read_to_string(boot.path()).unwrap();
        assert!(entry.contains("Exec=\"/opt/Bukti Kirim/warehouse.exe\" --start-hidden"));
        boot.set_enabled(false).unwrap();
        assert!(!boot.path().exists());
    }
}
