//! `contoh.apk` buatan `aapt2` (`fixtures/make.ps1`), dibandingkan dengan `aapt2 dump`.

use orata_apk::xml::{Document, Value};
use orata_apk::zip::Archive;
use std::io::Cursor;

const APK: &[u8] = include_bytes!("fixtures/contoh.apk");
const LIMIT: usize = 1 << 20;

fn document(name: &str) -> Document {
    let mut archive = Archive::new(Cursor::new(APK)).unwrap();
    Document::parse(&archive.read(name, LIMIT).unwrap()).unwrap()
}

#[test]
fn matches_aapt2_dump() {
    for (name, expected) in [
        ("AndroidManifest.xml", include_str!("fixtures/manifest.txt")),
        ("res/layout/utama.xml", include_str!("fixtures/layout.txt")),
    ] {
        assert_eq!(
            document(name).to_string(),
            expected.replace('\r', ""),
            "{name}"
        );
    }
}

#[test]
fn reads_the_archive() {
    let mut archive = Archive::new(Cursor::new(APK)).unwrap();
    assert_eq!(
        archive.names().collect::<Vec<_>>(),
        [
            "AndroidManifest.xml",
            "res/layout/utama.xml",
            "resources.arsc"
        ]
    );
    assert!(archive.read("resources.arsc", LIMIT).is_ok());
    assert!(archive.read("resources.arsc", 10).is_err());
    assert!(archive.read("tidak-ada", LIMIT).is_err());
    let root = document("AndroidManifest.xml");
    let package = &root.root().unwrap().attributes[4];
    assert_eq!(package.value, Value::String("com.orataplay.contoh".into()));
}

/// File rusak harus ditolak, bukan membuat panic.
#[test]
fn damaged_input_never_panics() {
    let mut archive = Archive::new(Cursor::new(APK)).unwrap();
    let manifest = archive.read("AndroidManifest.xml", LIMIT).unwrap();
    for data in [APK, &manifest] {
        for length in 0..data.len() {
            let _ = Archive::new(Cursor::new(&data[..length]));
            let _ = Document::parse(&data[..length]);
        }
        for at in 0..data.len() {
            for value in [0, 1, 0x7f, 0x80, 0xff] {
                let mut damaged = data.to_vec();
                damaged[at] = value;
                let _ = Document::parse(&damaged).map(|d| d.to_string());
                if let Ok(mut archive) = Archive::new(Cursor::new(&damaged)) {
                    let names: Vec<String> = archive.names().map(str::to_owned).collect();
                    for name in names {
                        let _ = archive.read(&name, LIMIT);
                    }
                }
            }
        }
    }
}
