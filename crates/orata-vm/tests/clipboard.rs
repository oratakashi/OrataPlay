//! `IClipboard` di `orata.Services` di atas clipboard host palsu. Butuh `ORATA_BOOT` dan
//! `ORATA_SYSTEM`, seperti program platform di `programs.rs`.

use std::sync::{Arc, Mutex};

use orata_vm::{ClipboardCall, HeapConfig, Options, run};

#[test]
fn services_share_text_with_the_host() {
    let (Ok(boot), Some(system)) = (
        std::env::var("ORATA_BOOT"),
        std::env::var_os("ORATA_SYSTEM"),
    ) else {
        eprintln!("dilewati: ORATA_BOOT atau ORATA_SYSTEM kosong");
        return;
    };
    let writes = Arc::new(Mutex::new(Vec::new()));
    let log = writes.clone();
    // Nomor urut, teks, dan apakah membaca ditolak.
    let state = Mutex::new((1, Some("awal".to_owned()), false));
    let clipboard = move |call| {
        let mut state = state.lock().unwrap();
        match call {
            ClipboardCall::Read if state.2 => Err("tidak fokus".to_owned()),
            ClipboardCall::Read => Ok((state.0, state.1.clone())),
            ClipboardCall::Write(text) => {
                log.lock().unwrap().push(text.clone());
                state.0 += 1;
                let written = state.0;
                if text.as_deref() == Some("LUAR") {
                    *state = (written + 1, Some("dari windows".to_owned()), false);
                } else {
                    state.2 = text.as_deref() == Some("BUTA");
                    state.1 = text;
                }
                Ok((written, None))
            }
        }
    };
    let options = Options {
        heap: HeapConfig::default().limit,
        trace: false,
        gc_stress: false,
        boot: vec![boot.into()],
        data: None,
        system: Some(system.into()),
        apk: None,
        activity: None,
        host: None,
        clipboard: Some(Box::new(clipboard)),
        present: None,
        input: None,
    };
    let dex = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/core/core.dex");
    assert_eq!(run(Some(dex.as_ref()), "Clipboard", options), Ok(0));
    let expected = [
        Some("halo"),
        Some("LUAR"),
        None,
        Some("x"),
        Some("LUAR"),
        Some("y"),
        Some("BUTA"),
    ];
    let writes = writes.lock().unwrap();
    let written: Vec<_> = writes.iter().map(Option::as_deref).collect();
    assert_eq!(written, expected);
}
