#![no_main]

use libfuzzer_sys::fuzz_target;
use orata_apk::xml::Document;
use orata_apk::zip::Archive;

fuzz_target!(|data: &[u8]| {
    if let Ok(archive) = Archive::parse(data) {
        for name in archive.names() {
            let _ = archive.read(name, 1 << 20);
        }
    }
    if let Ok(document) = Document::parse(data) {
        let _ = document.to_string();
    }
});
