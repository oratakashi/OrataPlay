---
tags: [log, fase-1]
tanggal: 2027-01-01
status: selesai
---

# P1-01 orata-ipc

> [[Log Kerja]] · [[Plan#7. Fase 1: Broker dan sandbox]]

## Sebelum

[[Gate Fase 0]] disetujui pada 1 Jan 2027 ("Lanjutkan" setelah PR P0-08 dan dokumen GMS digabung).

**Tujuan:** crate `orata-ipc`: framing, handshake versi, permintaan dan balasan, event satu arah, timeout, pembatalan, batas ukuran, batas permintaan tertunda, dan fuzzing decoder.

**Rencana:**

1. Header frame berformat tetap (panjang, versi, tipe, ID), isi `postcard`.
2. Transport cukup `Read` dan `Write`, sehingga crate tetap tanpa `unsafe` dan tanpa akses OS.
3. Tes memakai `std::io::pipe`, ditambah fuzz target `ipc_decode`.
4. ADR protokol, halaman handbook, lalu semua pemeriksaan.

**Belum diketahui:**

- Named pipe Windows yang dibuka sinkron menyerialkan baca dan tulis pada satu handle. Transport di P1-02 kemungkinan harus memakai overlapped I/O.

## Sesudah

**Hasil:**

- Crate `orata-ipc` ([[Crate orata-ipc]]) dengan 9 tes, [[0008-protokol-ipc|ADR 0008]], dan fuzz target `ipc_decode` yang juga masuk CI.
- Fuzzing `ipc_decode` 301 detik: 4,6 juta run, tanpa crash, hang, atau OOM. Memori puncak 632 MB.
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (120 tes), dan `cargo deny check` lolos.

**Temuan:**

- Dependensi baru: `postcard` 1.2.0 dan `serde` 1.0.230, dikunci persis. `postcard` ikut membawa `cobs` dan `thiserror`. `postcard` 2.0 masih rilis kandidat, jadi tidak dipakai.
- Mengirim dibuat tidak pernah memblokir, jadi pengirim bisa mendapat `Busy` kalau lawan tertinggal 64 frame.

**Belum diuji:**

- Pipe Windows yang nyata. Tes memakai `std::io::pipe`; transportnya baru ada di P1-02.
- Perilaku di bawah beban dari banyak sambungan sekaligus.
- CI belum dijalankan untuk branch ini.
