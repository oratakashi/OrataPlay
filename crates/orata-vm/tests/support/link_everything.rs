//! Dipakai bersama oleh tes dan target fuzzing.

use orata_dex::DexContainer;
use orata_vm::{HeapConfig, InvokeKind, Linker, Vm};

const BOOTSTRAP: &[u8] = include_bytes!("../../../../java/bootstrap/bootstrap.dex");

/// Memuat semua kelas, memilih setiap posisi vtable, lalu membuat objek `Class`. Boleh gagal, tidak boleh panic.
pub fn run(app: &DexContainer<'_>) {
    let boot = DexContainer::parse(BOOTSTRAP).unwrap();
    let mut linker = Linker::new(&[boot]).unwrap();
    let loader = linker
        .add_loader(Linker::BOOT, std::slice::from_ref(app))
        .unwrap();
    let mut loaded = Vec::new();
    for dex in app.dex_files() {
        for class in dex.class_defs() {
            let name = dex.type_descriptor(class.unwrap().class).unwrap();
            let Ok(id) = linker.load_class(loader, &name.to_string()) else {
                continue;
            };
            loaded.push(id);
            let slots: Vec<_> = linker.class(id).vtable.clone();
            for slot in slots {
                let method = slot.method();
                let _ = linker.select_method(id, method, InvokeKind::Virtual);
                let _ = linker.select_method(id, method, InvokeKind::Super);
                linker.method_name(method);
            }
        }
    }
    // Objek `Class` mengisi nilai awal static dari DEX.
    let config = HeapConfig {
        limit: 4 << 20,
        stress: false,
    };
    let mut vm = Vm::new(linker, config).unwrap();
    for id in loaded {
        let _ = vm.class_object(id);
    }
    vm.collect();
}
