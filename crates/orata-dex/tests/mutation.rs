//! Fuzzing ringan yang hasilnya selalu sama, supaya bisa berjalan di setiap commit.
//! Fuzzing sesungguhnya ada di folder `fuzz/`.

use orata_dex::DexContainer;
use orata_dex_testkit::fix_checksum;

mod samples;
mod walk;

const ROUNDS: u32 = 4_000;

struct Random(u64);

impl Random {
    /// Xorshift64.
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % limit as u64).unwrap()
    }
}

#[test]
fn corrupted_files_never_panic() {
    let mut random = Random(0x0123_4567_89ab_cdef);
    let (mut accepted, mut rejected) = (0, 0);
    for original in samples::all() {
        for _ in 0..ROUNDS {
            let mut data = original.clone();
            for _ in 0..=random.below(3) {
                let at = random.below(data.len());
                data[at] = match random.below(4) {
                    0 => 0,
                    1 => 0xff,
                    2 => data[at] ^ (1 << random.below(8)),
                    _ => random.below(256) as u8,
                };
            }
            fix_checksum(&mut data);
            match DexContainer::parse(&data) {
                Ok(container) => {
                    walk::read_everything(&container);
                    accepted += 1;
                }
                Err(_) => rejected += 1,
            }
        }
    }
    // Keduanya harus sering terjadi, kalau tidak tes ini tidak menguji apa-apa.
    assert!(
        accepted > 1_000 && rejected > 1_000,
        "{accepted} {rejected}"
    );
}
