---
tags: [log, fase-2]
tanggal: 2027-01-02
status: selesai
---

# Plan native input dan clipboard

> [[Log Kerja]] · [[Plan]]

## Sebelum

**Tujuan:** menunda progres P2-09 dan menyusun plan untuk semua native method yang berkaitan dengan input keyboard (hardware dan software), input mouse, dan clipboard. Hanya plan, belum ada perubahan kode.

**Rencana:** inventaris native method di framework dan runtime, cek mana yang sudah ada, lalu tulis plan per task.

**Belum diketahui:** jumlah native method yang terkait, dan bagian mana yang sebenarnya lewat service (Binder) sehingga bukan native method.

## Sesudah

**Hasil:** [[Plan input dan clipboard]], enam task (IN-1 sampai IN-6). Tidak ada perubahan kode.

**Temuan:** 57 native input terdaftar di VM (banyak yang stub), 55 belum. Clipboard dan keyboard layar tidak punya native method; keduanya service Binder.

**Belum diuji:** dugaan bahwa menyeret `ScrollView` memanggil `VelocityTracker` yang belum ada.
