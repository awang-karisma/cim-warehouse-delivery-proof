//! Build information embedded by `build.rs`.

/// Name shown to staff (window title, tray tooltip, Windows file properties).
pub const DISPLAY_NAME: &str = "Bukti Kirim";
pub const VERSION: &str = env!("APP_VERSION");
pub const COMMIT: &str = env!("APP_COMMIT");
pub const BUILD_DATE: &str = env!("APP_BUILD_DATE");

/// `warehouse-delivery-proof 1.2.0-dev.3 (commit abc1234, built 2026-12-17T…)`.
pub fn long_version() -> String {
    let commit = COMMIT.get(..7).unwrap_or(COMMIT);
    let built = if BUILD_DATE.is_empty() {
        String::new()
    } else {
        format!(", built {BUILD_DATE}")
    };
    format!(
        "{} {VERSION} (commit {commit}{built})",
        env!("CARGO_PKG_NAME")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_semver() {
        let core = VERSION.split(['-', '+']).next().unwrap();
        let parts: Vec<_> = core.split('.').collect();
        assert_eq!(parts.len(), 3, "{VERSION}");
        assert!(parts.iter().all(|p| p.parse::<u16>().is_ok()), "{VERSION}");
    }

    #[test]
    fn long_version_starts_with_name_and_version() {
        assert!(long_version().starts_with(&format!("warehouse-delivery-proof {VERSION} ")));
    }
}
