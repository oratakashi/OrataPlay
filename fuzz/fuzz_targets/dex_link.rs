#![no_main]

use libfuzzer_sys::fuzz_target;
use orata_dex::DexContainer;

#[path = "../../crates/orata-vm/tests/support/link_everything.rs"]
mod link_everything;

fuzz_target!(|data: &[u8]| {
    let mut data = data.to_vec();
    orata_dex_testkit::fix_checksum(&mut data);
    if let Ok(container) = DexContainer::parse(&data) {
        link_everything::run(&container);
    }
});
