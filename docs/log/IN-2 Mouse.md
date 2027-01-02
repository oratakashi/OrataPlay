---
tags: [log, fase-2]
tanggal: 2027-01-02
status: selesai
---

# IN-2 Mouse

> [[Log Kerja]] · [[Plan input dan clipboard]]

## Sebelum

**Tujuan:** task IN-2 di [[Plan input dan clipboard]], branch `in-2-mouse` dari `in-1-keyboard`.

**Rencana:** native `VelocityTracker`, `MotionPredictor`, dan sisa `MotionEvent` (termasuk riwayat dan matrix); di host tombol kanan, tengah, back/forward, hover, roda horizontal, meta state, dan kursor.

**Belum diketahui:** apakah menyeret `ScrollView` memang crash tanpa `VelocityTracker`.

## Sesudah

**Hasil:**

- `VelocityTracker` (kuadrat terkecil derajat dua), `MotionPredictor` ("tidak tersedia"), dan `MotionEvent` dengan riwayat, transformasi matrix, parcel, split, dan nama axis.
- Host: tombol kiri, kanan, tengah, hover, keluar window, kedua roda, meta state, dan tombol samping sebagai Back dan Forward. Protokol IPC versi 9.
- Kursor mengikuti `PointerIcon` lewat `AppRequest::Cursor`.
- Lulus: `cargo test --release --workspace` dengan system image sesudah satu tes versi IPC diperbaiki, program baru `Pointer`, tes window, clippy.

**Temuan:**

- Tes versi IPC memakai angka 9 sebagai "versi lain"; kini relatif terhadap `VERSION`.

**Belum diuji:**

- Perbandingan dengan emulator.
- Bentuk kursor di window sungguhan (I-beam di atas kolom teks) tidak diperiksa tes.
- Menyeret `ScrollView` tidak dicoba di window; `VelocityTracker` diuji tanpa window.
