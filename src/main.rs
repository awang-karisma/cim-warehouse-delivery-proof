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

mod archive_layout;
mod attention_items;
mod attention_view;
mod build_info;
mod deliveries;
mod heic_only;
mod i18n;
mod paths;
mod photo_organizer_view;
mod photo_preview_view;
mod photo_review;
mod photo_zoom;
mod preferences;
mod settings_view;
mod setup;
mod severity;
mod shell;
mod start_on_boot;
mod supplier_view;
mod upload_now_view;

use std::process::ExitCode;

use warehouse_delivery_proof::activity_log;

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
    open_log();
    shell::run(shell::Options {
        start_hidden: has("--start-hidden"),
    });
    ExitCode::SUCCESS
}

/// Sends the app's log records to the log file in its data folder (English,
/// for the maintainer). The app runs without it if the file can't be opened.
fn open_log() {
    let Some(path) = activity_log::default_path() else {
        eprintln!("no data folder for the log file");
        return;
    };
    match activity_log::install(&path, activity_log::MAX_BYTES) {
        Ok(()) => log::info!("{} started", build_info::long_version()),
        Err(err) => eprintln!("cannot open the log file {}: {err}", path.display()),
    }
}
