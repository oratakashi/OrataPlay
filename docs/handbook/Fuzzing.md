---
tags: [handbook, pengujian]
---

# Fuzzing

> [[Home]] · [[Setup Lingkungan]] · [[Crate orata-dex]] · [[Crate orata-vm]] · [[Crate orata-ipc]]

Target ada di folder `fuzz/`, di luar workspace utama karena butuh Rust nightly. CI menjalankan tiap target 60 detik di Linux. Sebelum gate Fase 0, jalankan 30 menit sesuai [[Plan#Gate Fase 0]].

## Menjalankan

Folder berisi `clang_rt.asan_dynamic-x86_64.dll` dari Visual Studio Build Tools (`VC\Tools\MSVC\<versi>\bin\Hostx64\x64`) harus ada di PATH.

```powershell
cargo +nightly run --manifest-path fuzz/Cargo.toml --bin seed_corpus
```

```powershell
cargo +nightly fuzz run dex_parse -- -fork=6 -max_total_time=1800 -timeout=10
```

Target kedua, `dex_link`, memuat semua kelas dari DEX yang lolos parser, memilih setiap method di vtable, lalu membuat objek `Class` di heap:

```powershell
cargo +nightly fuzz run dex_link -- -fork=6 -max_total_time=1800 -timeout=10
```

Target ketiga, `ipc_decode`, membaca frame IPC dari byte acak lalu men-decode isinya:

```powershell
cargo +nightly fuzz run ipc_decode -- -max_total_time=300 -timeout=10
```

Target `apk_parse` memberi byte yang sama ke pembaca ZIP, parser binary XML, dan parser `resources.arsc`:

```powershell
cargo +nightly fuzz run apk_parse -- -max_total_time=300 -timeout=10
```

## Kalau ada crash

1. Input-nya tersimpan di `fuzz/artifacts/`.
2. Jadikan tes yang gagal di crate terkait.
3. Perbaiki, lalu catat di [[Log Kerja]].

## Yang diperiksa

`dex_parse`: Setelah `parse` berhasil, semua accessor dipanggil dan tidak boleh gagal. Setiap method lalu diperiksa, dibaca, dan ditampilkan. Kode yang lolos pemeriksaan harus bisa dibaca sampai akhir. Checksum diperbaiki lebih dulu supaya input menembus ke validasi berikutnya.
