---
tags: [adr]
aliases: [ADR 0012]
---

# ADR 0012: Halaman kode JIT dengan mapping ganda

- **Status:** Diterima
- **Tanggal:** 2027-01-01
- **Task:** P1-06

## Konteks

JIT di Fase 5 harus menulis lalu menjalankan kode di dalam AppContainer, dan SEC-09 di [[PRD]] melarang satu alamat bisa ditulis sekaligus dieksekusi. Spike ini memeriksa apakah itu bisa dilakukan tanpa melonggarkan sandbox.

## Keputusan

Bisa, tanpa kapabilitas baru dan tanpa mengubah [[0009-sandbox|ADR 0009]].

1. Satu section tanpa nama di atas pagefile: `CreateFileMappingW` dengan `PAGE_EXECUTE_READWRITE | SEC_RESERVE`.
2. Dua view dari section itu: `FILE_MAP_WRITE` untuk menulis, dan `FILE_MAP_READ | FILE_MAP_EXECUTE` untuk menjalankan.
3. Handle section ditutup setelah keduanya terpetakan, supaya tidak ada view ketiga.
4. Halaman di-commit sedikit demi sedikit dengan `VirtualAlloc(MEM_COMMIT)` pada view tulis, dan langsung muncul di view jalan.
5. Setelah menulis, `FlushInstructionCache` dipanggil pada alamat view jalan.

Buktinya tes `jit_pages_are_never_writable_and_executable` di `crates/orata-sandbox/tests/sandbox.rs`, yang berjalan di luar dan di dalam AppContainer:

- Fungsi kecil dijalankan lewat view jalan, ditulis ulang lewat view tulis, lalu hasilnya ikut berubah.
- View tulis `PAGE_READWRITE`, view jalan `PAGE_EXECUTE_READ`.
- `VirtualProtect` gagal menaikkan proteksi keduanya: view tulis tidak bisa dibuat bisa dieksekusi, dan view jalan tidak bisa dibuat bisa ditulis.
- Dari 64 MiB yang dicadangkan, halaman yang belum di-commit tetap `MEM_RESERVE`.

Kalau mitigasi yang melarang kode dinamis (ACG) dipasang, cara ini gagal di dalam sandbox dengan `ERROR_DYNAMIC_CODE_BLOCKED` (1655). Jadi mitigasi itu tetap tidak boleh dipasang selama JIT berjalan di proses aplikasi.

## Alternatif

- **Satu view yang proteksinya diganti-ganti dengan `VirtualProtect`.** Ada jendela waktu halaman bisa ditulis, thread lain harus dijauhkan dari halaman itu, dan tiap kompilasi menambah panggilan sistem.
- **Halaman RWX.** Melanggar SEC-09.
- **Kompilasi di proses terpisah yang menulis ke proses aplikasi.** Proses aplikasi bisa memakai ACG, tetapi butuh proses dan protokol tambahan. Ditinjau lagi kalau ancamannya menuntut.

## Konsekuensi

- Alias yang bisa ditulis tetap ada di proses yang sama. Ini menutup halaman RWX, bukan menahan penyerang yang sudah bisa membaca dan menulis memori sembarang. Batas keamanannya tetap sandbox.
- Ukuran 64 MiB hanya angka spike. Ukuran cache ditentukan di Fase 5.
- Belum diuji, dan harus diperiksa di P5-02: mengubah kode yang sedang dijalankan thread lain, informasi unwind (`RtlAddFunctionTable`) untuk exception yang melewati frame JIT, Control Flow Guard, shadow stack, dan apakah `cranelift-jit` bisa memakai memori seperti ini.

## Terkait

[[ADR]], [[0009-sandbox|ADR 0009]], [[Crate orata-sandbox]]
