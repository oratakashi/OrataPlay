//! Dipakai bersama oleh tes dan target fuzzing.

use orata_dex::DexContainer;
use orata_vm::{InvokeKind, Linker};

const BOOTSTRAP: &[u8] = include_bytes!("../../../../java/bootstrap/bootstrap.dex");

/// Memuat semua kelas, lalu memilih setiap posisi vtable. Boleh gagal, tidak boleh panic.
pub fn run(app: &DexContainer<'_>) {
    let boot = DexContainer::parse(BOOTSTRAP).unwrap();
    let mut linker = Linker::new(&[boot]).unwrap();
    let loader = linker
        .add_loader(Linker::BOOT, std::slice::from_ref(app))
        .unwrap();
    for dex in app.dex_files() {
        for class in dex.class_defs() {
            let name = dex.type_descriptor(class.unwrap().class).unwrap();
            let Ok(id) = linker.load_class(loader, &name.to_string()) else {
                continue;
            };
            let slots: Vec<_> = linker.class(id).vtable.clone();
            for slot in slots {
                let method = slot.method();
                let _ = linker.select_method(id, method, InvokeKind::Virtual);
                let _ = linker.select_method(id, method, InvokeKind::Super);
                linker.method_name(method);
            }
        }
    }
}
