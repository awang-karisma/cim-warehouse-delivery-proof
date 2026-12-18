//! The maintainer's log file: upload passes, uploads, retries and errors, in
//! English, in the app's data folder. Code logs through the `log` macros;
//! [`install`] sends those records here.
//!
//! - **Bounded:** when the file would grow past its limit it is renamed to
//!   `<name>.old` (replacing the previous one) and a new file is started, so
//!   the two together never exceed twice the limit.
//! - **No secrets:** every string passed to [`redact`] (the bot token) is
//!   replaced with `[redacted]` before a line is written.
//! - Records from this crate are kept from `Info` up; other crates' (GPUI,
//!   HTTP) only from `Warn` up.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use jiff::Timestamp;
use jiff::tz::TimeZone;
use log::{Level, LevelFilter, Log, Metadata, Record};

/// The default size limit of one log file.
pub const MAX_BYTES: u64 = 1024 * 1024;

const APP_FOLDER: &str = env!("CARGO_PKG_NAME");
const REDACTED: &str = "[redacted]";

/// `<data folder>/warehouse-delivery-proof/warehouse-delivery-proof.log`.
pub fn default_path() -> Option<PathBuf> {
    dirs::data_dir().map(|dir| dir.join(APP_FOLDER).join(format!("{APP_FOLDER}.log")))
}

/// A size-bounded, secret-redacting log file.
pub struct LogFile {
    path: PathBuf,
    max_bytes: u64,
    secrets: Mutex<Vec<String>>,
    file: Mutex<Option<(File, u64)>>,
}

impl LogFile {
    /// Opens (creating folders as needed) `path` for appending; it is rotated
    /// once it would grow past `max_bytes`.
    pub fn open(path: impl Into<PathBuf>, max_bytes: u64) -> io::Result<Self> {
        let log = Self {
            path: path.into(),
            max_bytes,
            secrets: Mutex::new(Vec::new()),
            file: Mutex::new(None),
        };
        *log.file.lock().unwrap_or_else(|e| e.into_inner()) = Some(log.open_file()?);
        Ok(log)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Where the previous file goes when the log is rotated.
    pub fn old_path(&self) -> PathBuf {
        let mut name = self.path.file_name().unwrap_or_default().to_owned();
        name.push(".old");
        self.path.with_file_name(name)
    }

    /// Never writes `secret` (e.g. the bot token) to the file from now on.
    pub fn redact(&self, secret: &str) {
        let secret = secret.trim();
        // Short strings would blank out ordinary words.
        if secret.len() >= 8 {
            let mut secrets = self.secrets.lock().unwrap_or_else(|e| e.into_inner());
            if !secrets.iter().any(|s| s == secret) {
                secrets.push(secret.to_owned());
            }
        }
    }

    /// Writes one line: local time, level, message. Line breaks in the
    /// message become spaces, so every record is one line.
    pub fn write(&self, level: Level, message: &str) {
        let mut text = message.replace(['\r', '\n'], " ");
        for secret in self
            .secrets
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
        {
            text = text.replace(secret.as_str(), REDACTED);
        }
        let time = Timestamp::now()
            .to_zoned_datetime(TimeZone::system())
            .strftime("%Y-%m-%d %H:%M:%S %:z");
        let line = format!("{time} {level:<5} {text}\n");
        let mut file = self.file.lock().unwrap_or_else(|e| e.into_inner());
        // A failing log must never stop an upload: errors are dropped.
        let _ = self.append(&mut file, line.as_bytes());
    }

    fn append(&self, file: &mut Option<(File, u64)>, line: &[u8]) -> io::Result<()> {
        let len = line.len() as u64;
        let size = file.as_ref().map_or(0, |(_, size)| *size);
        if file.is_none() || (size > 0 && size + len > self.max_bytes) {
            *file = None;
            if size > 0 {
                fs::rename(&self.path, self.old_path())?;
            }
            *file = Some(self.open_file()?);
        }
        let (handle, size) = file.as_mut().expect("opened above");
        // A single line longer than the limit is cut to fit.
        let line = &line[..line.len().min(self.max_bytes as usize)];
        handle.write_all(line)?;
        *size += line.len() as u64;
        Ok(())
    }

    fn open_file(&self) -> io::Result<(File, u64)> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        let size = file.metadata()?.len();
        Ok((file, size))
    }
}

impl Log for LogFile {
    fn enabled(&self, metadata: &Metadata) -> bool {
        let ours = metadata.target().starts_with(env!("CARGO_CRATE_NAME"));
        metadata.level() <= if ours { Level::Info } else { Level::Warn }
    }

    fn log(&self, record: &Record) {
        if self.enabled(record.metadata()) {
            self.write(record.level(), &record.args().to_string());
        }
    }

    fn flush(&self) {
        if let Some((file, _)) = self.file.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            let _ = file.flush();
        }
    }
}

static INSTALLED: OnceLock<LogFile> = OnceLock::new();

/// Sends this process's `log` records to `path`, bounded to `max_bytes` per
/// file. Once per process; a second call is an error.
pub fn install(path: impl Into<PathBuf>, max_bytes: u64) -> io::Result<()> {
    let log = LogFile::open(path, max_bytes)?;
    INSTALLED
        .set(log)
        .map_err(|_| io::Error::other("a log file is already installed"))?;
    let log = INSTALLED.get().expect("set above");
    log::set_logger(log).map_err(|e| io::Error::other(e.to_string()))?;
    log::set_max_level(LevelFilter::Info);
    Ok(())
}

/// Keeps `secret` out of the installed log file. Does nothing when no log
/// file is installed.
pub fn redact(secret: &str) {
    if let Some(log) = INSTALLED.get() {
        log.redact(secret);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(path: &Path) -> String {
        fs::read_to_string(path).unwrap_or_default()
    }

    #[test]
    fn writes_one_timestamped_line_per_record() {
        let dir = tempfile::tempdir().unwrap();
        let log = LogFile::open(dir.path().join("sub/app.log"), MAX_BYTES).unwrap();

        log.write(Level::Info, "upload pass started");
        log.write(Level::Error, "two\nlines");

        let text = read(log.path());
        let lines: Vec<_> = text.lines().collect();
        assert_eq!(lines.len(), 2, "{text}");
        assert!(lines[0].ends_with(" INFO  upload pass started"), "{text}");
        assert!(lines[1].ends_with(" ERROR two lines"), "{text}");
        assert!(lines[0].starts_with("20"), "starts with the date: {text}");
    }

    #[test]
    fn never_writes_a_redacted_secret() {
        let dir = tempfile::tempdir().unwrap();
        let log = LogFile::open(dir.path().join("app.log"), MAX_BYTES).unwrap();
        let token = "MTIz.GabcDE.secret-token-value";

        log.redact(&format!(" {token}\n"));
        log.write(Level::Warn, &format!("Authorization: Bot {token} failed"));

        let text = read(log.path());
        assert!(!text.contains(token), "{text}");
        assert!(
            text.contains("Authorization: Bot [redacted] failed"),
            "{text}"
        );
    }

    #[test]
    fn stays_bounded_by_rotating_into_one_old_file() {
        let dir = tempfile::tempdir().unwrap();
        let log = LogFile::open(dir.path().join("app.log"), 1000).unwrap();

        for i in 0..500 {
            log.write(Level::Info, &format!("uploaded photo number {i}"));
        }

        let current = fs::metadata(log.path()).unwrap().len();
        let old = fs::metadata(log.old_path()).unwrap().len();
        assert!(current <= 1000 && old <= 1000, "{current} {old}");
        assert!(read(log.path()).contains("uploaded photo number 499"));
        let files = fs::read_dir(dir.path()).unwrap().count();
        assert_eq!(files, 2, "only the log and one old file");
    }

    #[test]
    fn keeps_appending_to_an_existing_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.log");
        LogFile::open(&path, MAX_BYTES)
            .unwrap()
            .write(Level::Info, "first run");
        LogFile::open(&path, MAX_BYTES)
            .unwrap()
            .write(Level::Info, "second run");

        let text = read(&path);
        assert!(text.contains("first run") && text.contains("second run"));
    }

    #[test]
    fn keeps_this_crates_info_and_only_warnings_from_others() {
        let dir = tempfile::tempdir().unwrap();
        let log = LogFile::open(dir.path().join("app.log"), MAX_BYTES).unwrap();
        let enabled = |target: &str, level| {
            log.enabled(&Metadata::builder().target(target).level(level).build())
        };

        assert!(enabled(
            "warehouse_delivery_proof::upload_engine",
            Level::Info
        ));
        assert!(!enabled(
            "warehouse_delivery_proof::upload_engine",
            Level::Debug
        ));
        assert!(!enabled("ureq::unversioned", Level::Info));
        assert!(enabled("gpui", Level::Warn));
    }

    #[test]
    fn the_default_path_is_in_the_data_folder() {
        if let (Some(path), Some(data)) = (default_path(), dirs::data_dir()) {
            assert!(
                path.starts_with(data.join("warehouse-delivery-proof")),
                "{path:?}"
            );
            assert_eq!(path.extension().unwrap(), "log");
        }
    }
}
