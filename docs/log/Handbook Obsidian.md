---
tags: [log, dokumentasi]
tanggal: 2027-01-01
status: selesai
---

# Handbook Obsidian

> [[Log Kerja]] · [[Alur Kerja]] · [[Home]]

## Sebelum

**Tujuan:** `docs/` menjadi handbook berformat Obsidian. Semua dokumen saling terhubung, dan setiap pekerjaan dicatat sebelum dan sesudahnya.

**Rencana:**

1. Pindahkan `Plan.md` ke `docs/`, lalu ubah tautan menjadi `[[wikilink]]`.
2. Buat [[Home]], halaman handbook, dan log untuk task yang sudah selesai.
3. Tambah tes yang gagal kalau ada tautan putus atau catatan yatim.
4. Tulis aturan pencatatan di `CLAUDE.md` supaya berlaku di sesi berikutnya.

## Sesudah

**Hasil:** vault dengan [[Home]] sebagai pintu masuk, berisi handbook, [[ADR]], dan [[Log Kerja]]. Pengaturan bersama ada di `docs/.obsidian/`. Dua tes baru di `workspace_policy` memeriksa tautan dan keterjangkauan. Keduanya terbukti gagal saat tautan sengaja diputus dan saat catatan yatim ditambahkan.

**Temuan:**

- GitHub tidak menampilkan `[[wikilink]]` sebagai tautan. Baca handbook lewat Obsidian.
- Judul yang berisi titik dua ditautkan tanpa titik dua, karena itu perilaku Obsidian.

**Belum diuji:** tampilan di aplikasi Obsidian. Yang diperiksa hanya isi filenya.
