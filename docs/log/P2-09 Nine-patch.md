---
tags: [log]
task: P2-09
status: berjalan
---

# P2-09 Nine-patch

## Sebelum (2027-01-02)

`EditText` dengan latar bawaan Android membuat aplikasi crash: gambarnya 9-patch PNG, dan `ImageDecoder.nCreate` dari `InputStream` belum ada ([[P2-09 Input]]). Hampir semua aplikasi dengan kolom isian terkena.

Rencana: decode PNG dari `InputStream`, baca chunk `npTc`, gambar dengan peregangan 9-patch, lalu kembalikan latar bawaan di APK contoh.

## Sesudah (2027-01-02)

`EditText` dengan latar bawaan tampil, dan APK contoh tidak lagi memakai latar polos. Garis bawahnya digambar Skia (`draw_image_lattice`) dari pembagi di chunk `npTc`; parser dan tesnya di `orata-graphics/src/nine.rs`.

- `ImageDecoder` dari `InputStream` hanya untuk aliran aset.
- Belum: nine-patch yang diskala (densitas selain 160), daerah transparan, dan inset optik.
