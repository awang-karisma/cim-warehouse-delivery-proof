//! Bukti Kirim (warehouse-delivery-proof): uploads delivery Proof Photos from the Proof Folder
//! to the company's Discord server (see GLOSSARY.md and docs/adr/).
//! The app itself is not built yet; this binary carries the embedded build info.

mod build_info;

fn main() {
    if std::env::args()
        .skip(1)
        .any(|a| a == "--version" || a == "-V")
    {
        println!("{}", build_info::long_version());
        return;
    }
    println!(
        "{}\n{}\nThe app is not implemented yet.",
        build_info::DISPLAY_NAME,
        build_info::long_version()
    );
}
