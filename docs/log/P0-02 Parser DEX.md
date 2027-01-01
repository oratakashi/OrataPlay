---
tags: [log, fase-0, dex]
tanggal: 2027-01-01
status: selesai
---

# P0-02 Parser DEX

> [[Log Kerja]] · [[Plan#6. Fase 0 DEX VM minimal]] · Sebelumnya: [[P0-01 Workspace]] · Berikutnya: [[P0-03 Decoder dan disassembler]]

Catatan ini disusun setelah task selesai, karena handbook belum ada saat itu.

## Sebelum

**Tujuan:** membaca semua struktur DEX dan menolak file rusak tanpa panic. Rancangannya lapis 1 di [[0005-dex-tidak-valid|ADR 0005]].

## Sesudah

**Hasil:** [[Crate orata-dex]] dan [[Crate orata-dex-testkit]], di-merge lewat PR 1.

- 30 fixture ART mendapat putusan yang sama dengan ART.
- Semua potongan dari 15 fixture sah ditolak, dan 28.000 mutasi tidak ada yang panic.
- [[Fuzzing]] 5 menit dengan 6 proses: 11,6 juta input tanpa crash.
- Setelah merge, sembilan DEX asli dari `d8` diuji manual dan semuanya terbaca. Yang terbesar 8 MB dengan 12.054 kelas, divalidasi sekitar 30 ms.

**Temuan:**

- Item yang dipakai bersama bisa membuat validasi kuadratik, sehingga perlu batas biaya.
- ART menolak versi 036.

**Belum diuji:** fuzzing 30 menit, yang dijalankan di gate Fase 0.
