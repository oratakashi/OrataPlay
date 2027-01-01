---
tags: [log, rencana]
tanggal: 2027-01-01
status: selesai
---

# Kompatibilitas GMS dan push

> [[Log Kerja]] · [[PRD]] · [[Plan]]

## Sebelum

**Tujuan:** [[PRD]] dan [[Plan]] memuat kompatibilitas dengan Google Play Services (GMS) dan push notification lewat Firebase Cloud Messaging (FCM), dengan microG sebagai rujukan. Hanya dokumen, tanpa kode. P0-08 masih berjalan dan tidak disentuh.

**Rencana:**

1. Periksa lisensi microG dan cara kerjanya untuk push.
2. Ubah bagian "Di luar cakupan" yang sekarang melarang pengganti GMS, lalu tambah requirement, task, dan acceptance criteria.
3. Catat benturan dengan aturan yang sudah ada sebagai celah dan keputusan di plan.
4. Perbarui [[Glosarium]] dan [[Arsitektur]], lalu jalankan pemeriksaan.

**Belum diketahui:**

- Apakah Firebase SDK memeriksa tanda tangan GMS saat hanya memakai push.
- Cara menerima push saat aplikasi tertutup tanpa melanggar PERF-06, yang menuntut nol proses.

## Sesudah

**Hasil:**

- [[PRD]]: FR-23, FR-24, SEC-14, SEC-15, PERF-07, task P4-14 dan P4-15, serta AC 8 dan 9 di Fase 4. "Di luar cakupan" dan PERF-06 diubah.
- [[Plan]]: milestone 4F, celah C20 sampai C22, keputusan K9 sampai K11, dan pelacakan requirement.
- [[Glosarium]] dan [[Arsitektur]] diperbarui.
- Tes `workspace_policy` lolos. Pemeriksaan lain tidak dijalankan, karena tidak ada kode yang berubah dan P0-08 masih berjalan di folder yang sama.

**Temuan:**

- microG GmsCore berlisensi Apache-2.0 dan masih aktif: rilis v0.3.19 terbit 21 Des 2026. Wiki-nya menandai Cloud Messaging "Full".
- Firebase SDK (`Metadata.java`) mengenali GMS dari izin `c2dm.permission.SEND`, bukan dari tanda tangan. Ini baru satu kelas, jadi kesimpulannya masih perlu diuji.
- microG menjaga koneksi FCM di service Android yang terus hidup. Di OrataPlay itu berarti satu VM menyala terus, jadi koneksinya dipindah ke `orata-push`.
- Menurut wiki microG, LineageOS mengizinkan signature spoofing hanya untuk microG sejak Februari 2024. Halaman LineageOS sendiri gagal dibuka.

**Belum diuji:** semuanya masih rancangan. microG belum pernah dibangun, dan lisensi dependensinya belum diaudit. C20 sampai C22 dan K9 sampai K11 menunggu keputusan pengguna.

## Lanjutan: Google Play lewat NikGapps

### Sebelum

**Tujuan:** menerapkan keputusan pengguna. Play Store asli bisa dipasang dari dalam OrataPlay, dari unduhan sampai terpasang, memakai NikGapps Core. Toko buatan sendiri tidak dibuat.

**Rencana:** tambah `PackageInstaller` di Fase 4, lalu spike dan setup Google Play di Fase 6. Sesuaikan "Di luar cakupan", SEC-13, SEC-14, dan PERF-06 yang berbenturan, lalu jalankan pemeriksaan.

**Belum diketahui:** apakah GMS asli bisa berjalan di VM ini, dan apakah Google menerima login dari perangkat yang tidak bersertifikat.

### Sesudah

**Hasil:**

- [[PRD]]: FR-25, FR-26, SEC-16, task P4-16, P6-08, dan P6-09, serta acceptance criteria baru di Fase 4 dan 6. SEC-13, SEC-14, PERF-06, dan "Di luar cakupan" disesuaikan.
- [[Plan]]: milestone 6D, celah C23 dan C24, keputusan K12 dan K13.
- Tes `workspace_policy` lolos.

**Temuan:**

- NikGapps Core untuk Android 17 (19 Nov 2026) berukuran 137 MB. Manifest-nya mencantumkan lima paket: GMS, Services Framework, Play Store, serta sinkronisasi kontak dan kalender.
- MindTheGapps untuk Android 17 (27 Nov 2026) berukuran 519 MB. Keduanya tidak punya versi x86_64 untuk Android 17, jadi Google Play menunggu translator ARM64.
- Manifest dan hash NikGapps berada di hosting yang sama dengan zip-nya, jadi kepercayaan ditaruh pada hash yang dikunci di rilis kita dan tanda tangan Google.

**Belum diuji:** kedua paket belum diunduh atau dijalankan. C23, C24, dan K13 menunggu persetujuan.
