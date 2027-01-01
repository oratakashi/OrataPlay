---
tags: [log, fase-0]
tanggal: 2027-01-01
status: selesai
---

# P0-01 Workspace

> [[Log Kerja]] · [[Plan#6. Fase 0 DEX VM minimal]] · Berikutnya: [[P0-02 Parser DEX]]

Catatan ini disusun setelah task selesai, karena handbook belum ada saat itu.

## Sebelum

**Tujuan:** workspace, CI, aturan lisensi, toolchain terkunci, dan rancangan VM dalam bentuk [[ADR]].

## Sesudah

**Hasil:** repo privat `oratakashi/OrataPlay` dengan CI hijau. Dependensi LGPL terbukti ditolak `cargo-deny`, dan tes gagal kalau larangan `unsafe` dihapus.

**Temuan:**

- Drive D: memakai exFAT, lihat [[Setup Lingkungan]].
- `core-oj` Android 17 membaca beberapa field milik VM secara langsung. Ini membentuk [[0001-layout-objek|ADR 0001]].
- `core-oj` memakai `VarHandle`, jadi `invoke-polymorphic` harus selesai sebelum Fase 2.
