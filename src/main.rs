//! Bukti Kirim (warehouse-delivery-proof): uploads delivery Proof Photos from the Proof Folder
//! to the company's Discord server (see GLOSSARY.md and docs/adr/).

mod build_info;
mod upload_now_view;

fn main() {
    if std::env::args()
        .skip(1)
        .any(|a| a == "--version" || a == "-V")
    {
        println!("{}", build_info::long_version());
        return;
    }
    upload_now_view::run_standalone(build_info::DISPLAY_NAME);
}
