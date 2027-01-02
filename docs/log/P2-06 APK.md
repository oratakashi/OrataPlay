---
tags: [log]
tanggal: 2027-01-02
status: selesai
---

# P2-06 APK

> [[Log Kerja]] · [[Plan]]

## Sebelum

**Tujuan:** irisan pertama P2-06: crate `orata-apk` yang membaca ZIP dan binary XML.

**Rencana:**

1. APK contoh dibuat dengan `aapt2`, dan keluaran `aapt2 dump xmltree` disimpan sebagai pembanding.
2. Pembaca ZIP (central directory, stored dan deflate, dengan batas ukuran) dan parser binary XML, `#![forbid(unsafe_code)]`.
3. Tes terhadap keluaran `aapt2`, tes file rusak, dan target fuzzing.

**Dependensi baru:** `miniz_oxide` (MIT, Zlib, atau Apache-2.0) untuk inflate.

**Di luar irisan ini:** `resources.arsc`, signature, split, dan ekstraksi ke disk (P3-01).

## Sesudah

**Hasil:** `orata-apk` membaca ZIP dan binary XML. Keluarannya untuk manifest dan satu layout sama persis dengan `aapt2 dump xmltree`. File terpotong dan byte yang dirusak satu per satu tidak membuat panic. Target fuzzing `apk_parse` ditambahkan ke CI.

**Temuan:** `aapt2` mencetak dimensi negatif sebagai angka tak bertanda (`-1px` jadi `16777215.000000px`); parser ini membacanya bertanda seperti Android. Karakter di luar BMP disimpan sebagai CESU-8.

**Belum diuji:** fuzzing tidak dijalankan lokal (berjalan di CI). Belum diuji pada APK besar dari aplikasi nyata.

## Irisan 2: resources.arsc

### Sebelum

**Tujuan:** membaca `resources.arsc` dan memilih nilai yang cocok dengan konfigurasi perangkat.

**Rencana:**

1. Resource contoh diperluas (locale, density, night, style dengan parent, array, plurals), lalu `aapt2 dump resources` disimpan sebagai pembanding.
2. Parser tabel di `orata-apk`, dan pemilihan konfigurasi mengikuti `ResTable_config` di AOSP (`ResourceTypes.cpp`).
3. Tes, file rusak, dan fuzzing.

**Di luar irisan ini:** tema dengan overlay, penggabungan resource framework dan aplikasi, dan native `AssetManager`.

### Sesudah

**Hasil:** `table` dan `config` di `orata-apk`. Dump tabel contoh sama persis dengan `aapt2 dump resources`, dan pemilihan nilai diuji untuk konfigurasi ponsel dan tablet.

**Dicoba pada `framework-res.apk`:** 271.782 entri terbaca dalam 0,3 detik (release), dan 2081 file binary XML terbaca tanpa gagal. Dari sini ketahuan tabelnya punya delapan chunk package dengan ID yang sama; sekarang digabung. Nilainya belum dibandingkan dengan `aapt2`.

**Batas:** tanpa data CLDR, pemilihan locale hanya menimbang bahasa, region persis, dan script yang tertulis. Pemilihan konfigurasi diuji dengan tes tulisan tangan, belum dibandingkan dengan perangkat Android.

**Belum dikerjakan:** tema dan overlay, penggabungan framework dan aplikasi, dan native `AssetManager`.
