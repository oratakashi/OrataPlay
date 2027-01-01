# Fuzzing

Butuh Rust nightly dan `cargo-fuzz`. Jalankan dari root repo:

    cargo +nightly run --manifest-path fuzz/Cargo.toml --bin seed_corpus
    cargo +nightly fuzz run dex_parse -- -max_total_time=1800 -timeout=10

Di Windows, folder berisi `clang_rt.asan_dynamic-x86_64.dll` dari Visual Studio Build Tools (`VC\Tools\MSVC\<versi>\bin\Hostx64\x64`) harus ada di `PATH`.

Input yang menyebabkan crash disimpan di `fuzz/artifacts/`. Tambahkan sebagai tes di crate terkait sebelum memperbaiki bug-nya.
