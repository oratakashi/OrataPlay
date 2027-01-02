---
tags: [handbook]
---

# Setup Lingkungan

> [[Home]] · [[Alur Kerja]] · [[Fuzzing]]

## Tool

| Tool | Versi | Lokasi | Dipakai untuk |
| --- | --- | --- | --- |
| Rust | 1.99.1, dikunci `rust-toolchain.toml` | rustup | Semua crate |
| Rust nightly | bebas, CI mengunci tanggalnya | rustup | [[Fuzzing]] |
| `cargo-deny` | 0.22.3 | `cargo install` | Lisensi dependensi |
| `cargo-fuzz` | 0.13.2 | `cargo install` | [[Fuzzing]] |
| JDK Temurin | 21 | `D:\Android\jdk-21` | Compile program uji, menjalankan `d8` |
| Android build-tools | 37.0.0 | `D:\Android\sdk` | `d8` dan `dexdump` |
| Compiler Kotlin | 2.5.0 | `D:\Android\kotlinc-2.5.0` | Compile program uji |

JDK dan Android SDK tidak ada di PATH. Skrip harus memakai lokasi lengkapnya.

## Jebakan di mesin ini

- **Drive D: memakai exFAT.** Tidak ada ACL, hard link, atau kepemilikan file.
  - Git perlu `git config --global --add safe.directory D:/Files/Playground/OrataPlay`.
  - Cargo memberi peringatan "hard linking files ... failed". Ini tidak memengaruhi hasil.
  - Tes sandbox Fase 1 harus memakai folder di C: yang NTFS. Lihat C15 di [[Plan]].
- **Link gagal dengan `LNK1105 ... error code 1224`** pernah terjadi, dan berulang sampai `.exe` dan `.pdb` yang disebut di pesan itu dihapus dari `target\debug\deps`. Penyebab pastinya belum diketahui; kode 1224 berarti berkasnya sedang dipetakan proses lain. Saat P0-04 kejadiannya berulang, dan membangun ke folder di C: (`$env:CARGO_TARGET_DIR`) menghindarinya. Terjadi lagi berulang kali di P0-07 dan P1-02.
- **Peringatan metadata dari `d8`.** Kotlin 2.5 lebih baru dari yang dikenal `d8` 9.2.4. Bytecode yang dihasilkan tidak terpengaruh.
- **WSL2** dengan Ubuntu 24.04 sudah ada di D:, mesin build LineageOS ([[P2-01 System image]]). Source ada di `~/android/lineage` di dalam WSL, bukan di repo ini. `.wslconfig` memberi WSL 24 GB RAM dan swap 32 GB di `D:\WSL`. Bagian image yang dipakai OrataPlay diambil dengan `tools/system-image/extract.py <folder product> <folder hasil>`, dijalankan di dalam WSL. Folder `boot` hasilnya dipakai `orata-vm run` lewat `--boot` atau `ORATA_BOOT`.

## Pemeriksaan pertama

```powershell
cargo test --workspace
```
