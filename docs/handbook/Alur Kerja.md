---
tags: [handbook]
---

# Alur Kerja

> [[Home]] · [[Plan]] · [[Log Kerja]]

Aturan lengkap ada di [[PRD#2. Aturan kerja untuk agent]]. Ini versi praktisnya.

## Satu task

1. **Catat sebelum mulai.** Buat catatan dari [[Template Log]] di `docs/log/`, isi bagian "Sebelum": tujuan, rencana, dan yang belum diketahui. Tambahkan ke [[Log Kerja]].
2. Buat branch, misalnya `p0-03-decoder`.
3. Kerjakan, dengan tes yang gagal tanpa perubahan itu.
4. Jalankan semua pemeriksaan di bawah.
5. **Catat sesudah selesai.** Isi bagian "Sesudah": hasil aktual, temuan, dan yang belum diuji. Perbarui halaman handbook yang terdampak, serta checkbox di [[PRD]] dan [[Plan]].
6. Commit dengan ID task di judul, lalu PR setelah disetujui.

Aturan catat sebelum dan sesudah berlaku juga untuk pekerjaan di luar task, seperti memasang tool atau mengubah struktur repo.

## Pemeriksaan

```powershell
cargo fmt --check
```

```powershell
cargo clippy --workspace --all-targets -- -D warnings
```

```powershell
cargo test --workspace
```

```powershell
cargo deny check
```

Perubahan pada parser juga membutuhkan [[Fuzzing]].

## Menulis dokumen

- Setiap catatan punya properti `tags` dan tautan ke catatan lain dengan `[[wikilink]]`.
- Setiap catatan harus bisa dicapai dari [[Home]]. Tes `workspace_policy` gagal kalau ada tautan putus atau catatan yatim.
- Keputusan arsitektur ditulis di [[ADR]], bukan di log.
- Tulis hanya yang benar-benar dijalankan.
