---
tags: [log, fase-1]
tanggal: 2027-01-01
status: selesai
---

# P1-05 Program penyerang

> [[Log Kerja]] · [[Plan#7. Fase 1: Broker dan sandbox]]

## Sebelum

[[P1-04 Akses file]] digabung lewat PR 13. Branch `p1-05-penyerang` dari `main`.

**Tujuan:** aplikasi jahat yang dijalankan broker sungguhan mencoba keluar dari sandbox dan merusak broker, dan semuanya gagal. Suite ini permanen dan ikut `cargo test`.

**Rencana:**

1. `crates/orata-broker/tests/attacker.rs`. Fixture broker yang dipakai bersama `broker.rs` dipindah ke `tests/common/`.
2. Serangan: `Documents`, data dan folder profil aplikasi lain, `state`, log, loopback, internet dan DNS, proses broker dan aplikasi lain, proses anak, named pipe, autostart, junction dan hard link buatan sendiri, dan IPC rusak.
3. Tiap serangan punya kontrol positif di luar sandbox.
4. Perbaiki celah yang ditemukan. Kalau perbaikannya butuh kapabilitas baru atau mengubah [[PRD]], berhenti dan tanya.

**Belum diketahui:**

- Apakah AppContainer tanpa kapabilitas masih bisa meresolusi DNS.
- Apakah isolasi jaringan berlaku di runner CI.
- Apakah banjir pesan dari satu aplikasi bisa membuang riwayat log atau menahan aplikasi lain.

## Sesudah

**Hasil:**

- `crates/orata-broker/tests/attacker.rs`: 11 tes serangan di bawah broker sungguhan. Semuanya gagal menembus, dan kontrol positifnya berhasil.
- Broker sekarang mencatat permintaan dan event tak dikenal sekali per proses ([[0010-broker|ADR 0010]]).
- Dengan AppContainer dilepas, 8 tes serangan menjadi merah. Dengan batas proses anak dilepas, tes proses anak menjadi merah.
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, dan `cargo deny check` lolos di Windows.

**Temuan:**

- Banjir pesan membuang seluruh riwayat log lewat rotasi. Ini sudah diperbaiki.
- DNS tertutup: nama luar tidak bisa diresolusi dari dalam AppContainer. `localhost` tetap terjawab.
- Junction ke folder yang tidak bisa diakses ditolak Windows sendiri saat dibuat dari dalam sandbox.
- Serangan jaringan dinilai dari sisi penerima, bukan hanya dari error di penyerang, karena kirim UDP bisa dilaporkan berhasil walau paketnya dibuang.

**Belum diuji:**

- Runner CI. Isolasi jaringan AppContainer ditegakkan lewat Windows Firewall, dan perilakunya saat firewall dimatikan belum diuji. Di mesin ini firewall menyala. Kalau tes jaringan merah di CI, periksa ini dulu.
- Jaringan lokal (LAN) dan menerima sambungan dari luar, karena tesnya butuh listener non-loopback yang memunculkan dialog firewall.
- Memori broker saat dibanjiri.
- Banjir `Send` yang sah ke aplikasi lain. Belum ada izin atau kuota antar aplikasi sebelum P4-02.
- Clipboard, pesan window, dan global atom. Job belum membatasi UI ([[0009-sandbox|ADR 0009]]).
- Symlink file, karena membuatnya butuh hak khusus.
