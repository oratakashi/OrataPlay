---
tags: [log, fase-1]
tanggal: 2027-01-01
status: selesai
---

# P1-02 orata-sandbox

> [[Log Kerja]] · [[Plan#7. Fase 1: Broker dan sandbox]]

## Sebelum

**Tujuan:** crate `orata-sandbox`: profil AppContainer per aplikasi, ACL folder data, pembuatan proses dengan daftar handle eksplisit, job object, dan mitigasi proses yang tidak memblokir JIT.

**Rencana:**

1. Transport cukup dua pipe anonim `std::io::pipe`, satu per arah, sehingga tidak perlu kode pipe Win32 atau overlapped I/O.
2. Job object, daftar handle, dan mitigasi dipasang lewat attribute list saat `CreateProcessW`, sehingga tidak ada celah.
3. Folder dibuat langsung dengan ACL-nya, bukan diubah sesudahnya.
4. Tes integrasi menjalankan proses tes ini sendiri di dalam AppContainer, dengan folder di C: (NTFS), dan bicara lewat `orata-ipc`.

**Belum diketahui:**

- Apakah AppContainer bisa menulis ke folder yang hanya memberi ACE ke SID-nya, tanpa label integritas rendah.
- Variabel lingkungan minimum yang dibutuhkan `CreateProcessW` untuk AppContainer.

## Sesudah

**Hasil:**

- Crate `orata-sandbox` ([[Crate orata-sandbox]]) dengan 9 tes integrasi di Windows nyata tanpa hak admin, dan [[0009-sandbox|ADR 0009]].
- Enam pelindung dirusak satu per satu (AppContainer, daftar handle, kill-on-close, larangan proses anak, mitigasi, `LOCALAPPDATA`), dan setiap kali tesnya gagal.
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (120 tes dan 9 tes sandbox), dan `cargo deny check` lolos.
- Pipe nyata antara dua proses dipakai `orata-ipc`, menutup hal yang belum diuji di [[P1-01 orata-ipc]].

**Temuan:**

- AppContainer bisa menulis ke folder yang memberi ACE ke SID-nya tanpa label integritas rendah.
- `CreateProcessW` untuk AppContainer gagal tanpa `LOCALAPPDATA` di lingkungannya.
- Tidak perlu kode pipe Win32. Dua `std::io::pipe` cukup.
- Tanpa dependensi baru: `windows-sys` 0.61.2 sudah dipakai `orata-vm`.
- `LNK1105` berulang di D:. Membangun ke folder di C: menghindarinya.

**Belum diuji:**

- Akses ke `Documents` asli, loopback, internet, registry, dan named pipe. Itu program penyerang di P1-05.
- Penolakan filesystem tanpa ACL hanya teruji kalau repo ada di exFAT. Di CI (NTFS) tes itu tidak menguji apa-apa.
- Akar data di folder yang dipindah atau disinkronkan OneDrive.
- CI belum dijalankan untuk branch ini, jadi perilaku di runner yang elevated belum diketahui.
