//! `--heic-only IN OUT`, the HEIC smoke test CI runs on the packaged folder.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const EXE: &str = env!("CARGO_BIN_EXE_warehouse-delivery-proof");

fn sample() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/sample.heic")
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bukti-kirim-cli-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn heic_only(exe: &Path, cwd: &Path, input: &Path, output: &Path) -> Output {
    Command::new(exe)
        .current_dir(cwd)
        .arg("--heic-only")
        .args([input, output])
        .output()
        .unwrap()
}

fn is_jpeg(path: &Path) -> bool {
    std::fs::read(path).is_ok_and(|bytes| bytes.starts_with(&[0xFF, 0xD8, 0xFF]))
}

#[test]
fn converts_a_heic_to_a_jpeg() {
    let dir = temp_dir("convert");
    let output = dir.join("out.jpg");

    let run = heic_only(Path::new(EXE), &dir, &sample(), &output);

    assert!(run.status.success(), "{run:?}");
    assert!(is_jpeg(&output));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn finds_the_bundled_sample_next_to_the_executable() {
    // Packaged layout: the exe and sample.heic side by side, run from another folder.
    let bundle = temp_dir("bundle");
    let elsewhere = temp_dir("elsewhere");
    let exe = bundle.join(Path::new(EXE).file_name().unwrap());
    std::fs::copy(EXE, &exe).unwrap();
    std::fs::copy(sample(), bundle.join("sample.heic")).unwrap();

    let run = heic_only(
        &exe,
        &elsewhere,
        Path::new("sample.heic"),
        Path::new("out.jpg"),
    );

    assert!(run.status.success(), "{run:?}");
    assert!(is_jpeg(&elsewhere.join("out.jpg")));
    std::fs::remove_dir_all(bundle).unwrap();
    std::fs::remove_dir_all(elsewhere).unwrap();
}

#[test]
fn fails_with_an_error_on_a_file_that_is_not_an_image() {
    let dir = temp_dir("invalid");
    let input = dir.join("not-a-photo.heic");
    std::fs::write(&input, "not a photo").unwrap();

    let run = heic_only(Path::new(EXE), &dir, &input, &dir.join("out.jpg"));

    assert!(!run.status.success());
    assert!(
        String::from_utf8_lossy(&run.stderr).contains("error:"),
        "{run:?}"
    );
    assert!(!dir.join("out.jpg").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn fails_with_usage_when_arguments_are_missing() {
    let run = Command::new(EXE).arg("--heic-only").output().unwrap();

    assert_eq!(run.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&run.stderr).contains("usage:"));
}
