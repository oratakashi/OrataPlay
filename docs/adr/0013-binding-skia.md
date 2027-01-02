---
tags: [adr]
aliases: [ADR 0013]
---

# ADR 0013: Binding Skia

- **Status:** Diterima
- **Tanggal:** 2027-01-02
- **Task:** P2-08

## Konteks

[[PRD]] menetapkan Skia CPU untuk gambar Fase 2, di balik trait atau tipe milik sendiri.

## Keputusan

- Crate `skia-safe` (MIT, Skia BSD-3), versi terkunci, di dalam [[Crate orata-graphics]]. Di luar crate itu tidak ada tipe Skia.
- Binary Skia diunduh saat build dari `rust-skia/skia-binaries`, di PC pengembang dan di CI (disetujui pemilik repo).
- Fitur `textlayout` dan `pdf`. `pdf` tidak dipakai, tetapi binary Windows dengan `textlayout` hanya diterbitkan bersama fitur itu.
- `orata-vm` hanya memakainya di Windows, satu-satunya host produk. Job `fuzz` di Linux jadi tidak perlu Skia.

## Alternatif

- **Build Skia dari source.** Tidak mempercayai binary pihak ketiga, tetapi butuh clang dan ninja, dan build pertama serta CI jauh lebih lama.
- **tiny-skia.** Rust murni, tetapi menyimpang dari PRD dan text layout harus dirakit sendiri.

## Konsekuensi

- Isi binary Skia tidak diperiksa `cargo-deny`.
- Build pertama butuh jaringan.

## Terkait

[[ADR]], [[Crate orata-graphics]]
