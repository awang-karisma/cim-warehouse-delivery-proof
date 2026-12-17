//! Embeds the release version into the binary and, on Windows, into the
//! executable's file properties (Details tab). CI sets APP_VERSION,
//! APP_COMMIT and APP_BUILD_DATE from the release plan; local builds report
//! 0.0.0-dev.

use std::env;

fn non_empty(var: &str) -> Option<String> {
    env::var(var)
        .ok()
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
}

/// `X.Y.Z[-pre][+build]` → (X, Y, Z), each fitting the 16-bit Windows version words.
fn version_core(version: &str) -> Option<(u64, u64, u64)> {
    let core = version.split(['-', '+']).next()?;
    let mut parts = core
        .split('.')
        .map(|p| p.parse::<u64>().ok().filter(|n| *n <= 0xFFFF));
    let parsed = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(parsed)
}

fn main() {
    for var in ["APP_VERSION", "APP_COMMIT", "APP_BUILD_DATE"] {
        println!("cargo:rerun-if-env-changed={var}");
    }
    let version = non_empty("APP_VERSION").unwrap_or_else(|| "0.0.0-dev".to_owned());
    let commit = non_empty("APP_COMMIT").unwrap_or_else(|| "unknown".to_owned());
    let date = non_empty("APP_BUILD_DATE").unwrap_or_default();
    let (major, minor, patch) = version_core(&version)
        .unwrap_or_else(|| panic!("APP_VERSION `{version}` is not a semantic version X.Y.Z[-pre]"));

    println!("cargo:rustc-env=APP_VERSION={version}");
    println!("cargo:rustc-env=APP_COMMIT={commit}");
    println!("cargo:rustc-env=APP_BUILD_DATE={date}");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let packed = (major << 48) | (minor << 32) | (patch << 16);
        let mut res = winresource::WindowsResource::new();
        res.set_version_info(winresource::VersionInfo::FILEVERSION, packed)
            .set_version_info(winresource::VersionInfo::PRODUCTVERSION, packed)
            .set("FileVersion", &version)
            .set("ProductVersion", &version)
            .set("ProductName", "Bukti Kirim")
            .set(
                "FileDescription",
                "Uploads delivery proof photos to Discord",
            )
            .set("Comments", &format!("commit {commit}, built {date}"));
        res.compile()
            .expect("failed to embed Windows version resource");
    }
}
