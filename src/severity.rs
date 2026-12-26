//! Which colour a status line gets: red is for errors only.

use gpui_kit::App;
use gpui_kit::Hsla;
use gpui_kit::component::{ActiveTheme as _, Theme};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Error,
    Success,
    Info,
}

impl Severity {
    pub fn color(self, cx: &App) -> Hsla {
        let theme: &Theme = cx.theme();
        match self {
            Severity::Error => theme.danger,
            Severity::Success => theme.success,
            Severity::Info => theme.muted_foreground,
        }
    }
}

/// Severity of a setup wizard status line, by its message key.
pub fn setup_status(key: &str) -> Severity {
    match key {
        "setup-token-valid" | "setup-servers-loaded" | "setup-permissions-ok" | "setup-saved" => {
            Severity::Success
        }
        "supplier-permissions-checking" | "setup-checking" => Severity::Info,
        _ => Severity::Error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn success_keys_are_not_errors() {
        for key in [
            "setup-token-valid",
            "setup-servers-loaded",
            "setup-permissions-ok",
            "setup-saved",
        ] {
            assert_eq!(setup_status(key), Severity::Success, "{key}");
        }
    }

    #[test]
    fn progress_is_info_and_everything_else_is_an_error() {
        assert_eq!(
            setup_status("supplier-permissions-checking"),
            Severity::Info
        );
        assert_eq!(setup_status("setup-token-invalid"), Severity::Error);
        assert_eq!(setup_status("setup-save-error"), Severity::Error);
    }
}
