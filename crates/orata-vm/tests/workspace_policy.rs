//! Menegakkan aturan PRD bagian 2 yang tidak bisa dinyatakan lewat lint workspace.

use std::fs;
use std::path::{Path, PathBuf};

/// Crate yang menurut PRD wajib memakai `#![forbid(unsafe_code)]`.
const UNSAFE_FORBIDDEN: [&str; 3] = ["orata-dex", "orata-apk", "orata-ipc"];

fn crate_dirs() -> Vec<PathBuf> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crate berada di folder crates");
    let dirs: Vec<_> = fs::read_dir(crates)
        .expect("folder crates terbaca")
        .map(|entry| entry.expect("entri terbaca").path())
        .filter(|path| path.join("Cargo.toml").is_file())
        .collect();
    assert!(!dirs.is_empty());
    dirs
}

fn read(path: &Path) -> String {
    fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
        .replace("\r\n", "\n")
}

#[test]
fn every_crate_inherits_workspace_lints() {
    for dir in crate_dirs() {
        let manifest = read(&dir.join("Cargo.toml"));
        assert!(
            manifest.contains("[lints]\nworkspace = true"),
            "{} tidak mewarisi lint workspace",
            dir.display()
        );
    }
}

#[test]
fn untrusted_input_crates_forbid_unsafe() {
    for dir in crate_dirs() {
        let name = dir.file_name().unwrap_or_default().to_string_lossy();
        if UNSAFE_FORBIDDEN.contains(&name.as_ref()) {
            let source = read(&dir.join("src/lib.rs"));
            assert!(
                source.lines().any(|line| line == "#![forbid(unsafe_code)]"),
                "{name} wajib memakai #![forbid(unsafe_code)]"
            );
        }
    }
}
