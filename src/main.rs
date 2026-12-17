//! Bukti Kirim (warehouse-delivery-proof): uploads delivery Proof Photos from the Proof Folder
//! to the company's Discord server (see GLOSSARY.md and docs/adr/).
//!
//! Command line:
//! - `--version`, `-V`: print the embedded build info and exit (not translated).
//! - `--start-hidden`: start with only the tray icon, no window (start-on-boot).
//! - `--heic-only IN OUT`: convert one HEIC photo to JPEG and exit (CI smoke test).

// Windows release builds open no console window: closing one would kill the app,
// and "Quit" in the tray must be the only exit. `--version` still prints when
// its output is captured (as CI does), but not into an interactive console.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod build_info;
mod heic;
mod heic_only;
mod i18n;
mod paths;
mod preferences;
mod shell;
mod upload_now_view;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    if let Some(i) = args.iter().position(|a| a == "--heic-only") {
        return heic_only::run(&args[i + 1..]);
    }
    if has("--version") || has("-V") {
        println!("{}", build_info::long_version());
        return ExitCode::SUCCESS;
    }
    shell::run(shell::Options {
        start_hidden: has("--start-hidden"),
    });
    ExitCode::SUCCESS
}
