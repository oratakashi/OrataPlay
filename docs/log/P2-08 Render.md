---
tags: [log]
---

# P2-08 Render

> [[Home]] · [[Log Kerja]] · [[Plan]]

## Sebelum (2027-01-02)

Branch `p2-08-render`, di atas `p2-07-broker` (belum di-push).

Tujuan task: `Canvas`, `Paint`, `Path`, `Bitmap`, `Matrix`, decode gambar, `Typeface`, dan text layout di atas Skia CPU, di belakang trait milik sendiri.

Keputusan yang harus diambil lebih dulu: dari mana Skia didapat. `skia-safe` 0.159.0 (MIT) mengunduh binary Skia siap pakai dari GitHub `rust-skia/skia-binaries` saat build. Binary itu tidak diperiksa `cargo-deny`.

## Sesudah irisan 1 (2027-01-02)

Pemilik repo menyetujui binary siap pakai ([[0013-binding-skia|ADR 0013]]).

- [[Crate orata-graphics]] baru. Program `Draw` membuat bitmap, mengisi warna, menggambar persegi setengah transparan, dan membaca pikselnya.
- Stub `Paint` lama diganti state sungguhan untuk warna dan flags.
- Belum: transformasi, clip, stroke, shader, `Path`, decode gambar, teks, dan `Choreographer`. Bitmap dan paint tidak pernah dibebaskan.
- `cargo test --workspace`, clippy, dan `cargo deny` lulus. Inventaris: 761 dari 6303 native ada. Memori `Launch` 144 MB private, sama seperti sebelumnya; `orata-vm.exe` 8,1 MB.

## Irisan 2: teks, rencana (2027-01-02)

PR 28 sudah di-merge; branch `p2-08-teks` dari `main`. Sebelum menulis kode.

1. `orata-graphics` membaca font TrueType dari image, mengukur teks, dan menggambarnya.
2. Native `Paint` untuk ukuran teks, lebar, dan metrik font, serta `Canvas.drawText`.
3. Tes membandingkan metrik Roboto dengan nilai Android dan memeriksa piksel.

Pemotongan baris (`StaticLayout`), transformasi canvas, dan pemilihan font menurut `Typeface` menyusul.

### Irisan 2 selesai (2027-01-02)

- `Paint` bisa mengukur teks (`measureText`, `ascent`, `descent`) dan `Canvas.drawText` menggambarnya dengan Roboto dari image. Tes `Text`.
- Skia di Windows memberi ascent -104,79 (metrik `OS/2`); Android -92,77 (`hhea`). Sekarang dibaca dari `hhea`.
- Belum: `Typeface` (semua teks Roboto Regular), shaping, pemotongan baris, `drawText` untuk `char[]`, lebar per karakter, transformasi canvas, dan clip.

## Irisan 3: transformasi dan clip, rencana (2027-01-02)

Sebelum menulis kode. `View` menggambar anaknya dengan `save`, `translate`, `clipRect`, lalu `restore`, jadi itu yang dikerjakan: juga `scale`, `rotate`, dan `skew`. `orata-graphics` menyimpan urutan operasinya dan memutarnya ulang ke Skia saat menggambar.

### Irisan 3 selesai (2027-01-02)

- `save`, `restore`, `restoreToCount`, `translate`, `scale`, `rotate`, `skew`, `clipRect`, serta lebar dan tinggi canvas. Tes `Transform`.
- Belum: `concat` dan `setMatrix` (butuh `Matrix` sungguhan), `clipPath`, `quickReject`, dan `saveLayer`.

## Irisan 4: View menggambar, rencana (2027-01-02)

PR 29 sudah di-merge; branch `p2-08-view` dari `main`. Sebelum menulis kode.

Activity contoh menyusun `ViewGroup` dengan anak berwarna, lalu `measure`, `layout`, dan `draw` ke bitmap, dan memeriksa pikselnya. Ini jalur `View` asli, tanpa window. Sesudahnya `TextView` dicoba, dan yang kurang diisi sejauh muat dalam irisan ini.

### Irisan 4 selesai (2027-01-02)

- `View`, `LinearLayout`, dan `TextView` satu baris dari framework menggambar dirinya ke bitmap di dalam Activity contoh (tes `Launch`).
- Ditambah: `quickReject`, `getClipBounds`, metrik font, lebar per karakter, batas tinta, serta `Character.getType` dan `getDirectionality` (crate `unicode-general-category` 1.1.0 dan `unicode-bidi` 0.3.18, versi terkunci).
- Hyphenation, jarak huruf dan kata, shadow, serta teks kontras tinggi masih stub bernilai bawaan.
- Belum: shaping, jadi teks Arab atau India tidak tersambung; teks banyak baris (`StaticLayout`); font selain Roboto Regular.

## Irisan 5: Button dan klik, rencana (2027-01-02)

Irisan 4 sudah di-commit lokal. Sebelum menulis kode.

AC 1 Fase 2 meminta teks, gambar, dan tombol, dengan klik yang mengubah teks. Activity contoh menambah `Button` bertema bawaan, `performClick` mengubah teksnya, lalu tombolnya digambar. Native yang kurang diisi sejauh muat; decode gambar (`ImageView`) menyusul di irisan sendiri.

### Irisan 5 selesai (2027-01-02)

- `Button` bawaan digambar (88x48) dan `performClick` mengubah teksnya (tes `Launch`).
- Ditambah: `drawRoundRect`, `ColorFilter` satu warna (`BlendModeColorFilter` dan `PorterDuffColorFilter`), `drawText` dan metrik untuk `char[]`.
- `DisplayEventReceiver` masih stub tanpa vsync, jadi animasi ripple tidak maju sampai ada window.
- Belum: `Paint.Style` dan lebar stroke (semua bentuk diisi penuh), shader, `ColorMatrixColorFilter`, decode gambar, dan klik dari input sungguhan (P2-09). Warna tombol belum dibandingkan dengan emulator.
- Memori `Launch` naik dari 144 MB menjadi 150 MB private (working set 160 MB), tepat di batas PERF-02. Bitmap, paint, dan filter belum pernah dibebaskan.

## Memori (2027-01-02)

Irisan 5 sudah di-commit lokal. Rinciannya: DEX boot sekitar 79 MB dibaca ke memori privat. Sekarang dipetakan ([[0014-dex-boot-dipetakan|ADR 0014]]): private turun dari 150 MB ke 71 MB, working set tetap 161 MB.

## Irisan 6: ImageView dan decode gambar, rencana (2027-01-02)

Sebelum menulis kode. Activity contoh men-decode PNG kecil dengan `BitmapFactory`, menaruhnya di `ImageView`, lalu menggambarnya dan memeriksa pikselnya. Decode memakai Skia.

### Irisan 6 selesai (2027-01-02)

- `ImageView` menggambar PNG dari `BitmapFactory.decodeByteArray` (tepat per piksel) dan ikon bawaan dari resource lewat `ImageDecoder` (32x32). Tes `Launch`.
- Gambar di-decode Skia. Ukurannya diperiksa terhadap batas bitmap sebelum piksel dialokasikan.
- Belum: nine-patch (ditolak dengan error), `BitmapFactory.Options`, sumber `InputStream`, `ByteBuffer`, dan file, crop, post processor, serta `Matrix` (jadi `scaleType` yang memakai matriks belum tentu tepat).

## Irisan 7: layar Activity utuh, rencana (2027-01-02)

Irisan 6 sudah di-commit lokal. Sebelum menulis kode. Activity contoh memakai `setContentView` dengan layout XML (teks yang harus dipotong baris, tombol, gambar), lalu seluruh decor view digambar ke bitmap seukuran layar ponsel. Ini yang nanti ditampilkan window (P2-09).

### Irisan 7 selesai (2027-01-02)

- Layar Activity utuh (360x640) dari `setContentView` dan layout XML tergambar: teks tiga baris, `Button`, dan `ImageView`. Tes `Launch` memeriksa warna latarnya; tampilannya diperiksa mata dari dump sementara.
- Ditambah: `MeasuredText`, `LineBreaker` (titik potong UAX #14, crate `unicode-linebreak` 0.1.5), dan `Matrix` sungguhan beserta `Canvas.concat`. Sebelumnya semua `Matrix` berbagi satu handle kosong.
- Belum: pemotongan `HIGH_QUALITY` dan `BALANCED` (sekarang greedy), hyphenation, tab stop, indent, rata kiri-kanan, `nGetBounds`, serta `mapPoints`, `mapRect`, dan `invert` pada `Matrix`.
