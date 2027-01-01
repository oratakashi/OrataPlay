//! Dipakai bersama oleh tes dan target fuzzing.

use orata_dex::{DexContainer, FieldIdx, MethodIdx, ProtoIdx, StringIdx, TypeIdx};

/// Membaca semua isi DEX. Setelah `parse` berhasil, tidak ada accessor yang boleh gagal.
pub fn read_everything(container: &DexContainer<'_>) {
    for dex in container.dex_files() {
        let header = dex.header();
        for index in 0..header.string_ids.size {
            let string = dex.string(StringIdx(index)).unwrap();
            assert_eq!(string.code_units().count(), string.utf16_len() as usize);
        }
        for index in 0..header.type_ids.size {
            dex.type_descriptor(TypeIdx(index)).unwrap();
        }
        for index in 0..header.proto_ids.size {
            dex.proto(ProtoIdx(index)).unwrap();
        }
        for index in 0..header.field_ids.size {
            dex.field(FieldIdx(index)).unwrap();
        }
        for index in 0..header.method_ids.size {
            dex.method(MethodIdx(index)).unwrap();
        }
        for index in 0..dex.method_handle_count() {
            dex.method_handle(index).unwrap();
        }
        for index in 0..dex.call_site_count() {
            dex.call_site(index).unwrap();
        }
        for class in dex.class_defs() {
            let class = class.unwrap();
            dex.static_values(&class).unwrap();
            dex.annotations(&class).unwrap();
            let data = dex.class_data(&class).unwrap();
            for method in data.direct_methods.iter().chain(&data.virtual_methods) {
                let Some(offset) = method.code_off else {
                    continue;
                };
                let code = dex.code(offset).unwrap();
                let instructions = code.instructions;
                assert_eq!(instructions.iter().count(), instructions.len());
                assert_eq!(instructions.get(instructions.len()), None);
                // Kode yang lolos pemeriksaan harus bisa dibaca sampai akhir.
                let verified = dex.verify_code(&code).is_ok();
                for (pc, item) in instructions.items() {
                    match item {
                        Ok(item) => assert!(!dex.disassemble(pc, item).to_string().is_empty()),
                        Err(_) => assert!(!verified),
                    }
                }
                for item in &code.tries {
                    assert!(item.handler < code.handlers.len());
                }
                if let Some(debug) = dex.debug_info(&code).unwrap() {
                    debug.line_at(0);
                }
            }
        }
    }
}
