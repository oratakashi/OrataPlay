#![no_main]

use libfuzzer_sys::fuzz_target;
use orata_apk::config::Config;
use orata_apk::table::Table;
use orata_apk::xml::Document;
use orata_apk::zip::Archive;

fuzz_target!(|data: &[u8]| {
    if let Ok(archive) = Archive::parse(data) {
        for name in archive.names() {
            let _ = archive.read(name, 1 << 20);
        }
    }
    if let Ok(table) = Table::parse(data.to_vec()) {
        for id in [0x7f01_0000, 0x7f04_0000] {
            let _ = table.resolve(id, &Config::default());
            let _ = table.name(id);
        }
    }
    if let Ok(document) = Document::parse(data) {
        let _ = document.to_string();
    }
});
