---
tags: [handbook, crate]
---

# Crate orata-graphics

> [[Home]] · [[Arsitektur]] · [[0013-binding-skia|ADR 0013]]

Gambar 2D di atas Skia CPU (P2-08). Sekarang `Bitmap` RGBA (`draw_color`, `fill_rect`, `draw_text`, `pixel`) `Font` (`metrics`, `advance`, `ink_bounds`), `filtered` (`ColorFilter` satu warna), `Bitmap::decode`, `scaled`, dan `draw_bitmap`, serta `Matrix`, `Path` (`path.rs`) dengan `fill_path`, dan `State`: transformasi, clip, serta `save`/`restore` sebuah canvas.

`NinePatch` membaca chunk `npTc` dari PNG (`nine.rs`), dan `Bitmap::draw_nine` menggambarnya.

## Yang perlu diingat

- `State` menyimpan urutan operasi dan memutarnya ulang setiap menggambar, jadi loop yang terus `translate` tanpa `restore` makin lambat.

- Ascent dan descent dibaca dari tabel `hhea`, supaya sama dengan Android. DirectWrite memberi metrik `OS/2`.
- Rasterisasi huruf di Windows bisa beda tipis dari emulator. Ukur saat membandingkan screenshot (AC 3).
- Lebar teks tanpa shaping: tanpa kerning dan ligatur.
- `drawPath` hanya mengisi; stroke belum.
- `Bitmap` menyimpan pikselnya sendiri dan Skia hanya meminjamnya saat menggambar, jadi nilainya bisa dipindah antar thread.
- Ukuran dibatasi 256 MB, karena datang dari aplikasi.
- Native `android.graphics` ada di `orata-vm` (`interp/graphics.rs`). Tes `Draw` butuh `ORATA_SYSTEM`.
