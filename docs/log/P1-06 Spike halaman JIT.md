---
tags: [log, fase-1]
tanggal: 2027-01-01
status: selesai
---

# P1-06 Spike halaman JIT

> [[Log Kerja]] · [[Plan#7. Fase 1: Broker dan sandbox]]

## Sebelum

[[P1-05 Program penyerang]] digabung lewat PR 14, dan CI-nya lolos. Branch `p1-06-spike-jit` dari `main`.

**Tujuan:** membuktikan halaman kode JIT bisa dibuat dengan mapping ganda di dalam AppContainer, tanpa kapabilitas baru, lalu mencatat caranya sebagai ADR.

**Rencana:**

1. Tes di `orata-sandbox`: satu section, satu view baca-tulis, satu view baca-eksekusi, dijalankan di luar dan di dalam AppContainer.
2. Jalankan kode x86_64 kecil lewat view eksekusi, ubah lewat view tulis, lalu periksa proteksi kedua alamat.
3. Coba naikkan proteksi tiap view, untuk SEC-09.
4. Tulis ADR. Kalau butuh kapabilitas baru, berhenti dan tanya.

**Belum diketahui:**

- Apakah section bisa dicadangkan besar lalu di-commit sedikit demi sedikit, supaya cache kode tidak memakan memori di muka.
- Apa yang terjadi kalau kode dinamis dilarang lewat mitigasi.

## Sesudah

**Hasil:**

- Halaman JIT dengan mapping ganda bekerja di dalam AppContainer, tanpa kapabilitas baru. Caranya dicatat di [[0012-halaman-jit|ADR 0012]].
- Tes `jit_pages_are_never_writable_and_executable` di `orata-sandbox`. Dengan kode dinamis dilarang sementara, tes itu merah.
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, dan `cargo deny check` lolos di Windows.

**Temuan:**

- `SEC_RESERVE` bekerja: 64 MiB dicadangkan, dan halaman baru terpakai setelah di-commit.
- Proteksi kedua view tidak bisa dinaikkan dengan `VirtualProtect`.
- ACG menggagalkan cara ini dengan `ERROR_DYNAMIC_CODE_BLOCKED` (1655).

**Belum diuji:**

- Mengubah kode yang sedang dijalankan thread lain, informasi unwind, Control Flow Guard, shadow stack, dan `cranelift-jit`. Semuanya di P5-02.
- CPU selain mesin ini. Kode ujinya x86_64.
