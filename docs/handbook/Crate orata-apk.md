---
tags: [crate]
---

# orata-apk

Membaca isi APK. Semua isinya tidak tepercaya, dan crate ini `#![forbid(unsafe_code)]`. Lihat [[Arsitektur]].

## Yang ada

- `zip`: central directory, entri `stored` dan `deflate` (lewat `miniz_oxide`). `read` meminta batas ukuran, dan memeriksa panjang serta CRC-32. Nama entri ganda, entri terenkripsi, dan ZIP64 ditolak.
- `xml`: binary XML menjadi pohon namespace, elemen, dan teks, dengan nilai atribut bertipe. Kedalaman dan isi pool string dibatasi.

## Pembanding

`Display` milik `xml::Document` mengikuti `aapt2 dump xmltree`. `tests/fixtures/make.ps1` membuat `contoh.apk` beserta keluaran `aapt2`, dan tes membandingkan keduanya persis. Satu perbedaan disengaja: dimensi negatif dicetak negatif, sedangkan `aapt2` mencetaknya tak bertanda.

## Belum ada

- `resources.arsc` (sisa P2-06).
- Signature, split APK, dan ekstraksi ke disk beserta pemeriksaan path-nya (P3-01). `names` mengembalikan nama apa adanya.
