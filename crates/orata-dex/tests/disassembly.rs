//! Membandingkan decoder dan disassembler dengan `dexdump` dan tabel opcode ART.

use std::fs;
use std::path::PathBuf;

use orata_dex::{DexContainer, Item, Opcode};

mod samples;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// Teks di luar ASCII dipadatkan, karena dexdump menulis MUTF-8 mentah.
fn squash(line: &str) -> String {
    let mut out = String::new();
    for c in line.chars() {
        let c = if c.is_ascii() { c } else { '?' };
        if c != '?' || !out.ends_with('?') {
            out.push(c);
        }
    }
    out
}

/// Menyamakan bagian yang sengaja berbeda dari dexdump.
fn normalize(line: &str) -> String {
    let line = squash(line.trim_end());
    let line = line.trim_end_matches(" // spacer");
    let (pc, text) = line.split_once(": ").expect("alamat instruksi");
    if let Some(end) = text.find("-data") {
        return format!("{pc}: {}", &text[..end]);
    }
    // dexdump menulis offset `goto/32` tanpa alamat tujuan.
    if let Some(offset) = text.strip_prefix("goto/32 #") {
        let offset = u32::from_str_radix(offset, 16).unwrap();
        let target = u32::from_str_radix(pc, 16).unwrap().wrapping_add(offset);
        return format!("{pc}: goto/32 {target:04x}");
    }
    if text.starts_with("goto/32") {
        return format!("{pc}: {}", text.split(" //").next().unwrap());
    }
    // dexdump menampilkan `const` dan `const-wide` sebagai pecahan. Nilai heksnya tetap.
    let constant = ["const v", "const-wide v", "const-wide/32 v"];
    if constant.iter().any(|name| text.starts_with(name)) {
        let (start, _) = text.split_once('#').unwrap();
        let (_, hex) = text.split_once("// ").unwrap();
        return format!("{pc}: {start}{hex}");
    }
    line.to_owned()
}

fn disassemble(data: &[u8]) -> Vec<String> {
    let container = DexContainer::parse(data).unwrap();
    let mut lines = Vec::new();
    for dex in container.dex_files() {
        for class in dex.class_defs() {
            let class = dex.class_data(&class.unwrap()).unwrap();
            for method in class.direct_methods.iter().chain(&class.virtual_methods) {
                let Some(offset) = method.code_off else {
                    continue;
                };
                for (pc, item) in dex.code(offset).unwrap().instructions.items() {
                    lines.push(format!("{pc:04x}: {}", dex.disassemble(pc, item.unwrap())));
                }
            }
        }
    }
    lines
}

fn compare(name: &str) {
    let data = fs::read(fixtures().join(format!("d8/{name}.dex"))).unwrap();
    let expected = fs::read_to_string(fixtures().join(format!("d8/{name}.txt"))).unwrap();
    let actual = disassemble(&data);
    for (actual, expected) in actual.iter().zip(expected.lines()) {
        assert_eq!(normalize(actual), normalize(expected), "{name}");
    }
    assert_eq!(actual.len(), expected.lines().count(), "{name}");
}

#[test]
fn compiler_output_matches_dexdump() {
    for version in ["035", "037", "038", "039", "041"] {
        compare(&format!("d8-{version}"));
    }
}

#[test]
fn every_opcode_matches_dexdump() {
    compare("all-opcodes");
}

/// Kalau contohnya berubah, jalankan dengan `ORATA_UPDATE=1` lalu `make.ps1`.
#[test]
fn all_opcodes_fixture_is_current() {
    let path = fixtures().join("d8/all-opcodes.dex");
    let data = samples::all_opcodes();
    if std::env::var_os("ORATA_UPDATE").is_some() {
        fs::write(&path, &data).unwrap();
    }
    assert!(fs::read(&path).unwrap() == data);
}

#[test]
fn compiler_output_passes_verification() {
    for version in ["035", "037", "038", "039", "041"] {
        let data = fs::read(fixtures().join(format!("d8/d8-{version}.dex"))).unwrap();
        let container = DexContainer::parse(&data).unwrap();
        for dex in container.dex_files() {
            assert_eq!(format!("{:03}", dex.header().version), version);
            for class in dex.class_defs() {
                let class = dex.class_data(&class.unwrap()).unwrap();
                for method in class.direct_methods.iter().chain(&class.virtual_methods) {
                    let Some(offset) = method.code_off else {
                        continue;
                    };
                    let name = dex.method_signature(method.method).unwrap();
                    let result = dex.verify_code(&dex.code(offset).unwrap());
                    assert_eq!(result, Ok(()), "{version} {name}");
                }
            }
        }
    }
}

/// Kolom fixture: nilai, mnemonic, format, index, alur, dan pemeriksaan register.
#[test]
fn opcode_table_matches_art() {
    let text = fs::read_to_string(fixtures().join("art/opcodes.txt")).unwrap();
    let mut known = 0;
    for line in text.lines() {
        let columns: Vec<&str> = line.split(' ').collect();
        let [byte, mnemonic, format, index, flow, checks] = columns[..] else {
            panic!("baris rusak: {line}");
        };
        let byte = u8::from_str_radix(byte, 16).unwrap();
        let opcode = Opcode::from_byte(byte).unwrap();
        let info = opcode.info();
        assert_eq!(opcode as u8, byte);
        assert_eq!(info.mnemonic, mnemonic);
        assert_eq!(format!("{:?}", info.format), format!("F{format}"), "{line}");
        let index = index.strip_suffix("Ref").unwrap_or(index);
        assert_eq!(format!("{:?}", info.index), index, "{line}");

        let has = |list: &str, flag: &str| list.split('|').any(|item| item == flag);
        assert_eq!(info.throws, has(flow, "Throw"), "{line}");
        let flow = match flow {
            _ if has(flow, "Return") => "Return",
            _ if has(flow, "Unconditional") => "Goto",
            _ if has(flow, "Branch") => "If",
            _ if has(flow, "Switch") => "Switch",
            _ if has(flow, "Continue") => "Next",
            _ => "Throw",
        };
        assert_eq!(format!("{:?}", info.flow), flow, "{line}");
        for (wide, flag) in [
            (info.wide.a, "RegAWide"),
            (info.wide.b, "RegBWide"),
            (info.wide.c, "RegCWide"),
        ] {
            assert_eq!(wide, has(checks, flag), "{line}");
        }
        known += 1;
    }
    assert_eq!(known, Opcode::ALL.len());
    let accepted = (0..=u8::MAX).filter(|byte| Opcode::from_byte(*byte).is_some());
    assert_eq!(accepted.count(), known);
}

#[test]
fn decoding_reports_payload_contents() {
    let data = samples::all_opcodes();
    let lines = disassemble(&data);
    for expected in [
        "packed-switch-data first=-1 [+0003, -0003]",
        "sparse-switch-data [7: +0010]",
        "array-data width=1 count=3 [01, 02, 03]",
    ] {
        assert!(
            lines.iter().any(|line| line.ends_with(expected)),
            "{expected}"
        );
    }
    let container = DexContainer::parse(&data).unwrap();
    let dex = &container.dex_files()[1];
    let class = dex.class_data(&dex.class_def(0).unwrap()).unwrap();
    let code = dex
        .code(class.direct_methods[0].code_off.unwrap())
        .unwrap()
        .instructions;
    for (pc, item) in code.items() {
        // Setiap awalan yang terpotong harus ditolak, bukan dibaca sebagian.
        let (again, units) = code.decode(pc).unwrap();
        assert_eq!(again, item.unwrap());
        assert!(units > 0);
        if let Item::Instruction(instruction) = again {
            assert_eq!(units, instruction.opcode.info().format.units());
        }
    }
}
