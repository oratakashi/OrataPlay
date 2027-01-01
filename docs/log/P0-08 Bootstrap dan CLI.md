---
tags: [log, fase-0, vm]
tanggal: 2027-01-01
status: selesai
---

# P0-08 Bootstrap dan CLI

> [[Log Kerja]] · [[Plan#6. Fase 0 DEX VM minimal]] · Sebelumnya: [[P0-07 VarHandle]]

## Sebelum

**Tujuan:** `orata-vm run` menjalankan program Java dan Kotlin di atas core library mini, dengan stdout dan exit code yang sama dengan JVM. Lalu [[Plan#Gate Fase 0]].

**Rencana:**

1. `orata-vm run` dengan batas heap dan trace, `System.exit`, dan native untuk string, angka, dan stdout.
2. Kelas `java.lang` dan `java.util` yang dirujuk program uji, ditulis sendiri.
3. Minimal 40 program, dikompilasi `d8`. `kotlin-stdlib` dipangkas R8 supaya yang dirujuk saja yang masuk.
4. Tes yang memeriksa semua rujukan program bisa diselesaikan, sebagai daftar batas `java/bootstrap`.
5. Fuzzing 30 menit, tes alokasi 1 GB, dan benchmark kecil untuk laporan gate.

**Belum diketahui:**

- Seberapa banyak kelas JDK yang dibutuhkan `kotlin-stdlib`.
- Perbedaan format `Float.toString` dan `Double.toString` antara Rust dan Java.

## Sesudah

**Dibuat:**

- `orata-vm run` dengan `--heap-mb`, `--trace`, dan `--gc-stress`, serta `System.exit`.
- Core library mini di `java/bootstrap` dan native-nya (`src/interp/lang.rs`), lihat [[Crate orata-vm]].
- 50 program pembanding JVM, tes `programs`, daftar rujukan JDK, dan benchmark.
- Hasil [[Gate Fase 0]].

**Temuan:**

- `String.charAt` sempat menyalin seluruh string di setiap panggilan. Ketahuan dari benchmark (kasus string sekitar 200 detik, sekarang 0,8 detik). Program `Builder` sekarang cukup panjang untuk menangkapnya.
- `HashMap.merge` dan `computeIfAbsent` di JDK menaruh entri di depan rantai, berbeda dari `put`. Urutan iterasi mengikutinya.
- `d8` melipat sebagian ekspresi saat `--release`, misalnya penyambungan string konstan, sehingga dua program uji ditulis ulang.

**Dijalankan:** `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo deny check`, dan fuzzing 30 menit per target. Tes dan clippy memakai `CARGO_TARGET_DIR` di NTFS.

**Belum diuji:**

- CI belum dijalankan untuk branch ini.
- `System.exit` di dalam `<clinit>`.
- Bagian core library yang tidak dipakai program uji.
