//! Membandingkan putusan kita dengan ART, memakai fixture milik ART sendiri.

use std::fs;
use std::path::{Path, PathBuf};

use orata_dex::{DexContainer, DexError};

mod walk;

fn fixtures(kind: &str) -> Vec<(PathBuf, Vec<u8>)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/art")
        .join(kind);
    let files: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .map(|path| (path.clone(), fs::read(path).unwrap()))
        .collect();
    assert_eq!(files.len(), 15);
    files
}

fn fixture(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/art/valid");
    fs::read(path.join(name)).unwrap()
}

#[test]
fn accepts_what_art_accepts() {
    for (path, data) in fixtures("valid") {
        let container =
            DexContainer::parse(&data).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        walk::read_everything(&container);
    }
}

#[test]
fn rejects_what_art_rejects() {
    for (path, data) in fixtures("invalid") {
        let result = DexContainer::parse(&data);
        assert!(result.is_err(), "{} seharusnya ditolak", path.display());
        // Alasannya harus struktur yang rusak, bukan pembatas biaya.
        assert_ne!(result.unwrap_err(), DexError::TooComplex);
    }
}

#[test]
fn container_holds_two_dex_files() {
    let data = fixture("raw_container_dex.dex");
    let container = DexContainer::parse(&data).unwrap();
    let [first, second] = container.dex_files() else {
        panic!("harus ada dua DEX");
    };
    assert_eq!(first.header().version, 41);
    assert_eq!(first.header().header_offset, 0);
    assert_eq!(second.header().header_offset, first.header().file_size);
}

/// Setiap potongan dari file sah harus menghasilkan error, bukan panic.
#[test]
fn every_truncation_is_an_error() {
    for (path, data) in fixtures("valid") {
        for len in 0..data.len() {
            assert!(
                DexContainer::parse(&data[..len]).is_err(),
                "{} dipotong di {len}",
                path.display()
            );
        }
    }
}
