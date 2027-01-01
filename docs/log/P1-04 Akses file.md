---
tags: [log, fase-1]
tanggal: 2027-01-01
status: selesai
---

# P1-04 Akses file

> [[Log Kerja]] · [[Plan#7. Fase 1: Broker dan sandbox]]

## Sebelum

[[P1-03 orata-broker]] digabung lewat PR 12. Branch `p1-04-akses-file` dari `main`.

**Tujuan:** aplikasi meminta file dengan path Android virtual, broker membukanya di root aplikasi itu, lalu menduplikasi handle dengan hak akses minimum.

**Rencana:**

1. Pemetaan dan pemeriksaan path di `orata-broker`. Root yang ada sekarang hanya `data` milik aplikasi; storage bersama menyusul di P3-11.
2. Pembukaan file di `orata-sandbox` dengan `NtCreateFile` dan `OBJ_DONT_REPARSE`, relatif terhadap folder milik broker, supaya reparse point tidak bisa disisipkan di antara pemeriksaan dan pembukaan.
3. `DuplicateHandle` ke proses aplikasi, dan `AppRequest::Open` di `orata-ipc`.
4. Tes: path ditolak, junction, hard link, hak akses handle, dan alur lengkap dari AppContainer.

**Belum diketahui:**

- Apakah aplikasi yang memegang oplock pada filenya sendiri bisa menahan thread broker.

## Sesudah

**Hasil:**

- `AppRequest::Open` membuka file di `data` milik peminta dan mengembalikan handle dengan hak sesuai mode. Lihat [[0011-akses-file|ADR 0011]]. Versi IPC menjadi 2.
- `orata-sandbox` mendapat `open_beneath`, `Child::give`, dan `from_value`. Pemetaan path ada di `orata-broker`.
- Empat pelindung dirusak satu per satu (`OBJ_DONT_REPARSE`, jumlah link, `FILE_COMPLETE_IF_OPLOCKED`, dan hak akses), dan tiap kali tesnya gagal.
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (124 tes, 11 tes sandbox, dan 8 tes broker), dan `cargo deny check` lolos di Windows.

**Temuan:**

- Oplock memang bisa menahan broker: tanpa `FILE_COMPLETE_IF_OPLOCKED`, pembukaan masih menunggu setelah 5 detik.
- `NtCreateFile` di `windows-sys` butuh fitur `Wdk_Foundation` dan `Win32_Security`.
- `LNK1105` muncul lagi. Membangun ke folder di C: menghindarinya, seperti di [[Setup Lingkungan]].

**Belum diuji:**

- Symlink file sebagai reparse point, karena membuatnya butuh hak khusus. Yang diuji junction.
- Serangan dari dalam AppContainer untuk membuat junction atau hard link sendiri. Itu bagian dari P1-05.
- CI belum dijalankan untuk branch ini.
