//! Bukti Kirim (warehouse-delivery-proof): uploads delivery Proof Photos from the Proof Folder
//! to the company's Discord server (see GLOSSARY.md and docs/adr/).
//! The app itself is not built yet; this binary carries the embedded build info.

mod build_info;
mod heic;
mod heic_only;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(i) = args.iter().position(|a| a == "--heic-only") {
        return heic_only::run(&args[i + 1..]);
    }
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("{}", build_info::long_version());
        return ExitCode::SUCCESS;
    }
    println!(
        "{}\n{}\nThe app is not implemented yet.",
        build_info::DISPLAY_NAME,
        build_info::long_version()
    );
    ExitCode::SUCCESS
}
