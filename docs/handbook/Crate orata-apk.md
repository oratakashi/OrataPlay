---
tags: [crate]
---

# orata-apk

Membaca isi APK. Semua isinya tidak tepercaya, dan crate ini `#![forbid(unsafe_code)]`. Lihat [[Arsitektur]].

## Yang ada

- `zip`: central directory, entri `stored` dan `deflate` (lewat `miniz_oxide`). `read` meminta batas ukuran, dan memeriksa panjang serta CRC-32. Nama entri ganda, entri terenkripsi, dan ZIP64 ditolak.
- `xml`: binary XML menjadi pohon namespace, elemen, dan teks, dengan nilai atribut bertipe. Kedalaman dan isi pool string dibatasi.

- `xml::Block`: binary XML sebagai deret event yang menyimpan indeks string, dipakai VM untuk `XmlBlock`. `Document` (pohon) dibangun di atasnya.
- `zip::Archive` membaca lewat seek, jadi APK tidak dimuat utuh ke memori.
- `table`: byte `resources.arsc` disimpan apa adanya, dan string serta entri dibaca saat diminta. Isinya package, tipe, dan entri per konfigurasi, termasuk style, array, dan plurals. `get` memilih nilai untuk sebuah perangkat, `resolve` mengikuti referensi, dan `name` memberi `tipe/nama`.
- `config`: `ResTable_config`, dengan aturan cocok dan lebih baik yang mengikuti `ResourceTypes.cpp`. Tanpa data CLDR, jadi pemilihan region dan script lebih sederhana daripada Android.

## Pembanding

`Display` milik `xml::Document` mengikuti `aapt2 dump xmltree`. `tests/fixtures/make.ps1` membuat `contoh.apk` beserta keluaran `aapt2`, dan tes membandingkan keduanya persis. Hal yang sama dilakukan untuk `aapt2 dump resources`, dengan pencetak yang hanya ada di tes. Satu perbedaan disengaja: dimensi negatif dicetak negatif, sedangkan `aapt2` mencetaknya tak bertanda.

## Belum ada

- Penggabungan style dan tema, serta resource aplikasi (sisa P2-06). Native-nya ada di [[Crate orata-vm]].
- Chunk resource di balik feature flag, dan package dinamis.
- Signature, split APK, dan ekstraksi ke disk beserta pemeriksaan path-nya (P3-01). `names` mengembalikan nama apa adanya.
