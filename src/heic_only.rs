//! `--heic-only IN OUT`: converts one HEIC photo to a JPEG and exits, with no window or
//! tray. CI runs it on the bundled sample from the packaged folder to prove that libheif
//! (on Windows, `heif.dll` and `libde265.dll` next to the exe) loads and decodes.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use crate::heic;

const USAGE: &str = "usage: warehouse-delivery-proof --heic-only IN OUT\n\
    A relative IN that doesn't exist in the working directory is looked up next to the \
    executable, where the bundled `sample.heic` lives.";

/// Runs the mode with the arguments following `--heic-only`.
pub fn run(args: &[String]) -> ExitCode {
    let [input, output] = args else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let input = resolve_input(Path::new(input));
    let started = Instant::now();
    match heic::convert_to_jpeg(&input, Path::new(output)) {
        Ok((width, height)) => {
            println!(
                "Converted {} ({width}x{height}) to {output} in {} ms",
                input.display(),
                started.elapsed().as_millis()
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {}: {e}", input.display());
            ExitCode::FAILURE
        }
    }
}

/// `input` as given if it exists or is absolute; otherwise the same relative path next to
/// the executable (resolved from `current_exe()`, never from the build machine's paths).
fn resolve_input(input: &Path) -> PathBuf {
    if input.exists() || input.is_absolute() {
        return input.to_owned();
    }
    bundle_dir()
        .map(|dir| dir.join(input))
        .filter(|bundled| bundled.exists())
        .unwrap_or_else(|| input.to_owned())
}

/// The folder holding the executable and its bundled files.
fn bundle_dir() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(Path::to_owned)
}
