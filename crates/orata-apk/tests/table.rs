//! `resources.arsc` milik `contoh.apk`, dibandingkan dengan `aapt2 dump resources`.

use std::fmt::Write;
use std::io::Cursor;

use orata_apk::config::Config;
use orata_apk::table::{Data, Table};
use orata_apk::xml::Value;
use orata_apk::zip::Archive;

fn table_bytes() -> Vec<u8> {
    let apk = Cursor::new(include_bytes!("fixtures/contoh.apk"));
    let mut archive = Archive::new(apk).unwrap();
    archive.read("resources.arsc", 1 << 20).unwrap()
}

/// Hanya qualifier yang dipakai contoh.
fn qualifiers(config: &Config) -> String {
    let mut parts = Vec::new();
    if config.language != [0; 2] {
        parts.push(String::from_utf8_lossy(&config.language).into_owned());
    }
    if config.country != [0; 2] {
        parts.push(format!("r{}", String::from_utf8_lossy(&config.country)));
    }
    if config.smallest_width_dp != 0 {
        parts.push(format!("sw{}dp", config.smallest_width_dp));
    }
    if config.orientation == 2 {
        parts.push("land".to_owned());
    }
    if config.ui_mode == 0x20 {
        parts.push("night".to_owned());
    }
    match config.density {
        240 => parts.push("hdpi".to_owned()),
        480 => parts.push("xxhdpi".to_owned()),
        _ => {}
    }
    if config.sdk != 0 {
        parts.push(format!("v{}", config.sdk));
    }
    parts.join("-")
}

fn show(table: &Table, value: &Value) -> String {
    match value {
        Value::Reference(id) => match table.name(*id) {
            Some(name) => format!("@{name}"),
            None => value.to_string(),
        },
        value => value.to_string(),
    }
}

/// Bagian `aapt2 dump resources` setelah baris package.
fn dump(table: &Table) -> String {
    let mut out = String::new();
    let package = &table.packages[0];
    writeln!(out, "Package name={} id={:02x}", package.name, package.id).unwrap();
    for (id, kind) in &package.types {
        writeln!(
            out,
            "  type {} id={id:02x} entryCount={}",
            kind.name, kind.entry_count
        )
        .unwrap();
        for entry in 0..kind.entry_count {
            let resource = u32::from(package.id) << 24 | u32::from(*id) << 16 | entry;
            let name = table.name(resource).unwrap();
            writeln!(out, "    resource 0x{resource:08x} {name}").unwrap();
            for variant in &kind.variants {
                let Some(found) = table.entry(variant, entry as u16) else {
                    continue;
                };
                write!(out, "      ({}) ", qualifiers(&variant.config)).unwrap();
                match &found.data {
                    Data::Value(raw) => match table.value(*raw) {
                        Value::String(text) if text.starts_with("res/") => {
                            writeln!(out, "(file) {text} type=XML").unwrap();
                        }
                        value => writeln!(out, "{}", show(table, &value)).unwrap(),
                    },
                    Data::Bag { parent, items } => {
                        let items: Vec<_> =
                            items.iter().map(|&(k, v)| (k, table.value(v))).collect();
                        bag(&mut out, table, &kind.name, *parent, &items);
                    }
                }
            }
        }
    }
    out
}

fn bag(out: &mut String, table: &Table, kind: &str, parent: u32, items: &[(u32, Value)]) {
    match kind {
        "array" => {
            let values: Vec<_> = items.iter().map(|(_, v)| show(table, v)).collect();
            writeln!(out, "(array) size={}", items.len()).unwrap();
            writeln!(out, "        [{}]", values.join(", ")).unwrap();
        }
        // Satu-satunya atribut di contoh bertipe string.
        "attr" => writeln!(out, "(attr) type=string").unwrap(),
        "plurals" => {
            writeln!(out, "(plurals) size={}", items.len()).unwrap();
            for (key, value) in items {
                // `ResTable_map::ATTR_OTHER` dan seterusnya.
                let quantity = ["other", "zero", "one", "two", "few", "many"];
                let quantity = quantity[(key - 0x0100_0004) as usize];
                writeln!(out, "        {quantity}={}", show(table, value)).unwrap();
            }
        }
        _ => {
            write!(out, "(style) size={}", items.len()).unwrap();
            match table.name(parent) {
                Some(name) => writeln!(out, " parent={name} (0x{parent:08x})").unwrap(),
                None => writeln!(out, " parent=0x{parent:08x}").unwrap(),
            }
            for (key, value) in items {
                match table.name(*key) {
                    Some(name) => {
                        let name = name.trim_start_matches("attr/");
                        write!(out, "        {name}(0x{key:08x})").unwrap();
                    }
                    None => write!(out, "        0x{key:08x}").unwrap(),
                }
                writeln!(out, "={}", show(table, value)).unwrap();
            }
        }
    }
}

#[test]
fn matches_aapt2_dump() {
    let table = Table::parse(table_bytes()).unwrap();
    let expected = include_str!("fixtures/resources.txt").replace('\r', "");
    let expected = expected.strip_prefix("Binary APK\n").unwrap();
    assert_eq!(dump(&table), expected);
}

#[test]
fn picks_the_value_for_the_device() {
    let table = Table::parse(table_bytes()).unwrap();
    let id = |name: &str| {
        let package = &table.packages[0];
        let all = package.types.iter().flat_map(|(kind, found)| {
            (0..found.entry_count).map(move |e| 0x7f00_0000 | u32::from(*kind) << 16 | e)
        });
        all.into_iter()
            .find(|&id| table.name(id).as_deref() == Some(name))
            .unwrap()
    };
    let phone = Config {
        language: *b"in",
        country: *b"ID",
        orientation: 1,
        density: 480,
        sdk: 37,
        smallest_width_dp: 411,
        ui_mode: 0x11,
        ..Config::default()
    };
    let tablet = Config {
        language: *b"en",
        country: *b"US",
        orientation: 2,
        density: 320,
        sdk: 30,
        smallest_width_dp: 800,
        ui_mode: 0x21,
        ..Config::default()
    };
    let value = |name: &str, device: &Config| table.resolve(id(name), device).unwrap().to_string();
    for (name, on_phone, on_tablet) in [
        ("string/halo", "\"Halo Indonesia\"", "\"Hello\""),
        ("bool/tablet", "false", "true"),
        ("integer/angka", "31", "7"),
        ("dimen/jarak", "9.000000dp", "9.000000dp"),
        ("color/alias", "#ff3366ff", "#ff000033"),
    ] {
        assert_eq!(value(name, &phone), on_phone, "{name} di ponsel");
        assert_eq!(value(name, &tablet), on_tablet, "{name} di tablet");
    }
    assert!(table.get(0x7f7f_0000, &phone).is_none());
}

#[test]
fn chunks_of_one_package_are_merged() {
    let mut data = table_bytes();
    let word = |data: &[u8], at: usize| u32::from_le_bytes(data[at..at + 4].try_into().unwrap());
    // Header tabel 12 byte, lalu pool string, lalu package.
    let package = data[12 + word(&data, 16) as usize..].to_vec();
    data.extend_from_slice(&package);
    let size = (data.len() as u32).to_le_bytes();
    data[4..8].copy_from_slice(&size);
    let table = Table::parse(data).unwrap();
    assert_eq!(table.packages.len(), 1);
    assert_eq!(table.name(0x7f09_0001).as_deref(), Some("string/nama"));
}

#[test]
fn damaged_input_never_panics() {
    let data = table_bytes();
    let device = Config::default();
    for length in 0..data.len() {
        let _ = Table::parse(data[..length].to_vec());
    }
    for at in 0..data.len() {
        for value in [0, 1, 0x7f, 0x80, 0xff] {
            let mut damaged = data.clone();
            damaged[at] = value;
            if let Ok(table) = Table::parse(damaged) {
                for id in [0x7f04_0000, 0x7f0a_0001] {
                    let _ = table.resolve(id, &device);
                    let _ = table.name(id);
                }
            }
        }
    }
}

/// Offset dan jumlah ekstrem di tiap kata tidak boleh meluap (temuan fuzzing).
#[test]
fn extreme_fields_never_panic() {
    let data = table_bytes();
    let device = Config::default();
    for at in (0..data.len() - 3).step_by(4) {
        for value in [u32::MAX, 0x7fff_ffff] {
            let mut damaged = data.clone();
            damaged[at..at + 4].copy_from_slice(&value.to_le_bytes());
            let Ok(table) = Table::parse(damaged) else {
                continue;
            };
            for package in &table.packages {
                for (&type_id, kind) in &package.types {
                    for variant in &kind.variants {
                        for index in table.indices(variant) {
                            let id = u32::from(package.id) << 24
                                | u32::from(type_id) << 16
                                | u32::from(index);
                            let _ = table.resolve(id, &device);
                            let _ = table.name(id);
                        }
                    }
                }
            }
        }
    }
}
