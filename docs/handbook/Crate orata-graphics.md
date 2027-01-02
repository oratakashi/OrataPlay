---
tags: [handbook, crate]
---

# Crate orata-graphics

> [[Home]] · [[Arsitektur]] · [[0013-binding-skia|ADR 0013]]

Gambar 2D di atas Skia CPU (P2-08). Sekarang baru `Bitmap` RGBA dengan `draw_color`, `fill_rect`, dan `pixel`.

## Yang perlu diingat

- `Bitmap` menyimpan pikselnya sendiri dan Skia hanya meminjamnya saat menggambar, jadi nilainya bisa dipindah antar thread.
- Ukuran dibatasi 256 MB, karena datang dari aplikasi.
- Native `android.graphics` ada di `orata-vm` (`interp/graphics.rs`). Tes `Draw` butuh `ORATA_SYSTEM`.
