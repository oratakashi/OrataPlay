#![no_main]

use libfuzzer_sys::fuzz_target;
use orata_ipc::{decode, read_frame};

fuzz_target!(|data: &[u8]| {
    let mut input = data;
    while let Ok(frame) = read_frame(&mut input) {
        // Mewakili isi nyata: angka, string, larik bersarang, dan pilihan.
        let _ = decode::<(u32, String, Vec<Vec<u8>>, Option<Vec<String>>)>(&frame.body);
    }
});
