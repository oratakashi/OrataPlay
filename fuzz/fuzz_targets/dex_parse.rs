#![no_main]

use libfuzzer_sys::fuzz_target;
use orata_dex::DexContainer;

#[path = "../../crates/orata-dex/tests/walk/mod.rs"]
mod walk;

fuzz_target!(|data: &[u8]| {
    // Checksum diperbaiki, supaya fuzzer menembus ke validasi sesudahnya.
    let mut data = data.to_vec();
    orata_dex_testkit::fix_checksum(&mut data);
    if let Ok(container) = DexContainer::parse(&data) {
        walk::read_everything(&container);
    }
});
