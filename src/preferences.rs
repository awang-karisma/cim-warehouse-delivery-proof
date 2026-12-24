//! Staff's display preferences, kept in `preferences.toml` in the app's config
//! folder: the language and the main window's size, position and maximised
//! state. A missing or unreadable file means "no choice made yet", so the app
//! falls back to the computer's language and opens the window maximised.

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::i18n::{Language, Message};

const FILE_NAME: &str = "preferences.toml";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    /// The language staff chose; `None` until they choose one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<Language>,
    /// How the main window was left; `None` until it has been open once.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window: Option<WindowState>,
}

/// A rectangle in the window system's logical pixels: a window or a screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl WindowRect {
    /// Whether `self` lies on `screen`, allowing for the few pixels of
    /// invisible border Windows puts outside a window snapped to an edge.
    fn fits_on(&self, screen: &WindowRect) -> bool {
        const SLACK: f32 = 16.;
        self.x >= screen.x - SLACK
            && self.y >= screen.y - SLACK
            && self.x + self.width <= screen.x + screen.width + SLACK
            && self.y + self.height <= screen.y + screen.height + SLACK
    }
}

/// The main window as staff left it. When maximised, the rectangle is the
/// size and position it returns to when un-maximised.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowState {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub maximized: bool,
}

/// How to open the main window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WindowPlacement {
    /// A normal window at this rectangle.
    Windowed(WindowRect),
    /// Maximised; un-maximising returns to the rectangle, or to a default
    /// size if there is none.
    Maximized(Option<WindowRect>),
}

impl WindowState {
    /// Smaller than this is not a size anyone chose; it is a broken file.
    const MIN_SIZE: f32 = 200.;

    pub fn rect(&self) -> WindowRect {
        WindowRect {
            x: self.x,
            y: self.y,
            width: self.width,
            height: self.height,
        }
    }

    /// Where to open the window, given how it was left and the screens there
    /// are now. The first start, and a saved rectangle that no longer fits on
    /// any screen (a monitor unplugged, a lower resolution), open maximised.
    pub fn placement(saved: Option<&WindowState>, screens: &[WindowRect]) -> WindowPlacement {
        let Some(saved) = saved else {
            return WindowPlacement::Maximized(None);
        };
        let rect = saved.rect();
        let usable = [rect.x, rect.y, rect.width, rect.height]
            .iter()
            .all(|value| value.is_finite())
            && rect.width >= Self::MIN_SIZE
            && rect.height >= Self::MIN_SIZE
            && screens.iter().any(|screen| rect.fits_on(screen));
        match (usable, saved.maximized) {
            (true, false) => WindowPlacement::Windowed(rect),
            (true, true) => WindowPlacement::Maximized(Some(rect)),
            (false, _) => WindowPlacement::Maximized(None),
        }
    }
}

/// Saving failed; shown to staff through the translation system.
#[derive(Debug)]
pub struct SaveError(io::Error);

impl SaveError {
    pub fn message(&self) -> Message {
        Message::new("error-preferences-save").arg("detail", self.0.to_string())
    }
}

/// `preferences.toml` in the app's config folder.
pub fn default_path() -> Option<PathBuf> {
    crate::paths::config_dir().map(|dir| dir.join(FILE_NAME))
}

impl Preferences {
    /// Reads the file; defaults if it is missing, unreadable or invalid, and
    /// ignores a language this build doesn't know.
    pub fn load(path: &Path) -> Self {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Self::default(),
            Err(e) => {
                eprintln!("preferences: cannot read {}: {e}", path.display());
                return Self::default();
            }
        };
        let table: toml::Table = match toml::from_str(&text) {
            Ok(table) => table,
            Err(e) => {
                eprintln!("preferences: {} is not valid TOML: {e}", path.display());
                return Self::default();
            }
        };
        Self {
            language: table
                .get("language")
                .and_then(|value| value.clone().try_into().ok()),
            window: table
                .get("window")
                .and_then(|value| value.clone().try_into().ok()),
        }
    }

    /// Writes the file, creating the config folder if needed. Writes a temporary
    /// file first and renames it, so a crash never leaves a half-written file.
    pub fn save(&self, path: &Path) -> Result<(), SaveError> {
        let text = toml::to_string(self).map_err(|e| SaveError(io::Error::other(e)))?;
        let write = || {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let tmp = path.with_extension("toml.tmp");
            std::fs::write(&tmp, text)?;
            std::fs::rename(&tmp, path)
        };
        write().map_err(SaveError)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_means_no_choice_yet() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            Preferences::load(&dir.path().join("preferences.toml")),
            Preferences::default()
        );
    }

    #[test]
    fn chosen_language_survives_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("preferences.toml");
        for language in Language::ALL {
            let prefs = Preferences {
                language: Some(language),
                window: None,
            };
            prefs.save(&path).unwrap();
            assert_eq!(Preferences::load(&path), prefs);
        }
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "language = \"en\"\n"
        );
    }

    #[test]
    fn invalid_file_or_unknown_language_is_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("preferences.toml");
        for text in ["not toml at all [", "language = \"fr\"", "language = 3"] {
            std::fs::write(&path, text).unwrap();
            assert_eq!(Preferences::load(&path), Preferences::default(), "{text}");
        }
    }

    const SCREEN: WindowRect = WindowRect {
        x: 0.,
        y: 0.,
        width: 1366.,
        height: 768.,
    };

    fn state(x: f32, y: f32, width: f32, height: f32, maximized: bool) -> WindowState {
        WindowState {
            x,
            y,
            width,
            height,
            maximized,
        }
    }

    #[test]
    fn window_state_survives_a_restart_alongside_the_language() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("preferences.toml");
        let prefs = Preferences {
            language: Some(Language::Indonesian),
            window: Some(state(40., 30.5, 1000., 700., true)),
        };
        prefs.save(&path).unwrap();
        assert_eq!(Preferences::load(&path), prefs);
    }

    #[test]
    fn a_broken_window_entry_keeps_the_language() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("preferences.toml");
        std::fs::write(&path, "language = \"en\"\n[window]\nx = \"left\"\n").unwrap();
        assert_eq!(
            Preferences::load(&path),
            Preferences {
                language: Some(Language::English),
                window: None,
            }
        );
    }

    #[test]
    fn first_start_opens_maximised() {
        assert_eq!(
            WindowState::placement(None, &[SCREEN]),
            WindowPlacement::Maximized(None)
        );
    }

    #[test]
    fn a_window_left_on_screen_opens_where_it_was() {
        let saved = state(100., 50., 900., 600., false);
        assert_eq!(
            WindowState::placement(Some(&saved), &[SCREEN]),
            WindowPlacement::Windowed(saved.rect())
        );
        // Windows reports a window snapped to the left edge a few pixels off it.
        let snapped = state(-7., 0., 690., 775., false);
        assert_eq!(
            WindowState::placement(Some(&snapped), &[SCREEN]),
            WindowPlacement::Windowed(snapped.rect())
        );
    }

    #[test]
    fn a_maximised_window_opens_maximised_and_keeps_its_restore_size() {
        let saved = state(100., 50., 900., 600., true);
        assert_eq!(
            WindowState::placement(Some(&saved), &[SCREEN]),
            WindowPlacement::Maximized(Some(saved.rect()))
        );
    }

    #[test]
    fn a_window_on_the_second_screen_opens_there_while_it_is_plugged_in() {
        let second = WindowRect {
            x: 1366.,
            y: 0.,
            width: 1920.,
            height: 1080.,
        };
        let saved = state(1500., 100., 1200., 800., false);
        assert_eq!(
            WindowState::placement(Some(&saved), &[SCREEN, second]),
            WindowPlacement::Windowed(saved.rect())
        );
        assert_eq!(
            WindowState::placement(Some(&saved), &[SCREEN]),
            WindowPlacement::Maximized(None)
        );
    }

    #[test]
    fn a_window_that_no_longer_fits_any_screen_opens_maximised() {
        for saved in [
            // Off every screen.
            state(-3000., -2000., 900., 600., false),
            state(5000., 100., 900., 600., true),
            // Partly off the screen.
            state(800., 400., 900., 600., false),
            // Larger than the screen now is (the resolution was lowered).
            state(0., 0., 1920., 1080., false),
            // Not a real window.
            state(0., 0., 0., 0., false),
            state(f32::NAN, 0., 900., 600., false),
        ] {
            assert_eq!(
                WindowState::placement(Some(&saved), &[SCREEN]),
                WindowPlacement::Maximized(None),
                "{saved:?}"
            );
        }
        let saved = state(100., 50., 900., 600., false);
        assert_eq!(
            WindowState::placement(Some(&saved), &[]),
            WindowPlacement::Maximized(None),
            "no screen known"
        );
    }

    #[test]
    fn save_error_is_a_translatable_message() {
        let dir = tempfile::tempdir().unwrap();
        // A file where the config folder should be makes the save fail.
        let blocker = dir.path().join("blocker");
        std::fs::write(&blocker, "").unwrap();
        let err = Preferences::default()
            .save(&blocker.join("preferences.toml"))
            .unwrap_err();
        let message = err.message();
        assert_eq!(message.key(), "error-preferences-save");
        assert_eq!(message.args().len(), 1);
    }
}
