---
tags: [log, fase-1]
tanggal: 2027-01-01
status: selesai
---

# P1-03 orata-broker

> [[Log Kerja]] · [[Plan#7. Fase 1: Broker dan sandbox]]

## Sebelum

[[P1-02 orata-sandbox]] digabung lewat PR 11, dan CI lolos di runner Windows.

**Tujuan:** crate `orata-broker`: satu instance per user dengan penerusan argumen, tabel proses, mesin status, deteksi crash, batas start ulang, keluar sendiri saat menganggur, dan log terstruktur dengan rotasi.

**Rencana:**

1. Instance tunggal lewat named pipe per pengguna yang dibuat dengan `FILE_FLAG_FIRST_PIPE_INSTANCE`. Kode pipe di `orata-sandbox`.
2. Satu thread pemilik semua state. Thread lain hanya mengirim kejadian ke sana.
3. Pesan antar aplikasi diteruskan broker, karena AC 2 gate Fase 1 membutuhkannya dan tidak ada task lain yang menyebutnya.
4. Tes menjalankan program tes sendiri sebagai broker dan sebagai aplikasi di AppContainer.

**Belum diketahui:**

- Apa arti "batas start ulang". Usulan: broker tidak menyalakan ulang sendiri, tetapi menolak start aplikasi yang berulang kali crash.

## Sesudah

**Hasil:**

- Crate `orata-broker` ([[Crate orata-broker]]) dengan 2 tes unit dan 7 tes integrasi di Windows nyata, serta [[0010-broker|ADR 0010]].
- `orata-sandbox` mendapat named pipe per pengguna, dan `orata-ipc` mendapat `AppRequest` serta `BrokerEvent`.
- Enam pelindung dirusak satu per satu, dan tiap kali tesnya gagal. Penghapusan `FILE_FLAG_FIRST_PIPE_INSTANCE` semula lolos, sehingga tesnya diperkuat.
- `orata-broker.exe` dijalankan sekali: pemanggilan kedua diteruskan, lalu broker keluar setelah menganggur. Private memory 2,5 MB pada build debug.
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (122 tes, 9 tes sandbox, dan 7 tes broker), dan `cargo deny check` lolos.

**Temuan:**

- "Batas start ulang" dijadikan batas start setelah crash berulang. Broker tidak menyalakan ulang sendiri.
- Fitur `derive` milik `serde` mengubah `fuzz/Cargo.lock`. CI memakai `--locked`, jadi lockfile itu harus ikut diperbarui.
- Klien pipe bisa mendapat `ERROR_PIPE_BUSY` di antara dua instance, jadi harus mengulang.

**Belum diuji:**

- Pemeriksaan pemilik pipe, karena butuh pengguna Windows kedua.
- Broker di bawah banjir pesan. Itu bagian dari program penyerang di P1-05.
- CI belum dijalankan untuk branch ini.
