---
tags: [log, rencana]
tanggal: 2027-01-01
status: selesai
---

# App bawaan dan storage bersama

> [[Log Kerja]] · [[PRD]] · [[Plan]]

## Sebelum

**Tujuan:** [[PRD]] dan [[Plan]] memuat dua hal baru: aplikasi Settings dan file manager dari LineageOS sebagai aplikasi bawaan, serta folder `Documents`, `Download`, `Music`, dan `Movies` yang berperilaku seperti di perangkat Android. Hanya dokumen, tanpa kode.

**Rencana:**

1. Pastikan aplikasi mana yang dipakai LineageOS 24.0 beserta lisensinya.
2. Tambah requirement, task, dan acceptance criteria di PRD, lalu rinciannya di plan.
3. Perbaiki bagian yang bertentangan, terutama P2-01 yang melarang semua aplikasi LineageOS.
4. Perbarui [[Glosarium]] dan jalankan pemeriksaan.

**Belum diketahui:**

- Apakah folder ini sebaiknya terpisah dari folder Windows atau dipetakan ke sana. Pemetaan bertentangan dengan SEC-02.
- Seberapa banyak service yang dibutuhkan aplikasi Settings.

## Sesudah

**Hasil:**

- [[PRD]]: FR-19 sampai FR-22, SEC-12, SEC-13, task P3-11 dan P4-11 sampai P4-13, serta acceptance criteria baru di Fase 3 dan 4. P2-01 sekarang ikut mengambil Settings, DocumentsUI, dan `ExternalStorageProvider`.
- [[Plan]]: rincian task, celah C16 sampai C18, keputusan K8, dan pelacakan requirement.
- [[Glosarium]]: tiga istilah baru.
- `cargo fmt`, `clippy`, `test`, dan `deny` lolos.

**Temuan:**

- File manager di LineageOS 24.0 adalah DocumentsUI. Repo lama `android_packages_apps_FileManager` tidak punya cabang `lineage-24.0`.
- Settings dan DocumentsUI berlisensi Apache-2.0. Satu kelompok gambar di DocumentsUI ditandai domain publik.
- `MediaProvider` memuat `libfuse`, yang library-nya berlisensi LGPL. Aturan PRD mewajibkan berhenti dan bertanya untuk LGPL, jadi plan memakai provider sendiri.
- Manifest Settings berisi 136 baris `uses-permission`, dan aplikasinya memakai Compose serta library internal LineageOS. Karena itu P4-13 berukuran XL.
- Nama folder Android untuk video adalah `Movies`, dan untuk musik `Music`.

**Belum diuji:** kedua aplikasi belum pernah dibangun atau dijalankan. Lisensi semua dependensinya baru diaudit di P2-01. C16 sampai C18 menunggu keputusan pengguna. K8 diputuskan di bagian lanjutan.

## Lanjutan: lokasi di folder Windows

### Sebelum

**Tujuan:** menerapkan keputusan K8 dari pengguna. Folder Android disimpan di subfolder `OrataPlay` di dalam folder Windows yang sepadan, misalnya `Documents\OrataPlay`.

**Rencana:** perbarui lokasi data, SEC-02, SEC-12, FR-19, P3-11, P6-07, dan K8, lalu jalankan pemeriksaan.

**Belum diketahui:** perilaku folder yang disinkronkan OneDrive, dan Controlled folder access milik Windows.

### Sesudah

**Hasil:** K8 tercatat sebagai keputusan. Tabel pemetaan ada di [[PRD#Lokasi data]], dan P3-11 memuat rinciannya.

**Temuan:**

- `DCIM` tidak punya padanan di Windows, jadi tetap di `shared\`.
- Karena file aplikasi sekarang muncul di folder yang dibuka pengguna, broker memberinya Mark of the Web.
- Folder di drive tanpa ACL, OneDrive, dan Controlled folder access dicatat sebagai C19.

**Belum diuji:** semuanya masih rancangan. C19 menunggu persetujuan bersama C16 sampai C18.

## Lanjutan: folder sisanya di `~/OrataPlay/`

### Sebelum

**Tujuan:** menerapkan keputusan pengguna. Isi storage bersama yang tidak punya padanan di Windows, seperti `DCIM` dan `Android`, disimpan di `%USERPROFILE%\OrataPlay\`, menggantikan `shared\` di `%LOCALAPPDATA%`.

**Rencana:** ganti semua rujukan `shared\` di [[PRD]] dan [[Plan]], lalu jalankan pemeriksaan.

**Belum diketahui:** tidak ada yang baru.

### Sesudah

**Hasil:** `shared\` dihapus dari rancangan. Tabel di [[PRD#Lokasi data]], SEC-02, SEC-12, FR-19, C19, K8, dan P6-07 memakai lokasi baru.

**Temuan:** data `Android/data/<package>` sekarang terlihat di Explorer. Isolasi antar aplikasi tidak berubah, karena akses tetap lewat broker.

**Belum diuji:** masih rancangan.
