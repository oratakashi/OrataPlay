---
tags: [handbook, crate]
---

# Crate orata-window

> [[Home]] · [[Arsitektur]] · [[0015-window-dan-frame|ADR 0015]]

Window Win32 milik broker dan memori frame yang dibagi dengan aplikasi (P2-09).

## Isi

- `Frame::create` membuat section RGBA, `Frame::open` memetakan handle yang diterima. `write` dan `read` menyalin satu frame utuh.
- `Window::open` membuka window yang menampilkan sebuah `Frame`, dan `present` menggambar ulang isinya. `on_close` dipanggil kalau pengguna menutupnya.

## Yang perlu diingat

- Ukuran window tetap. Di skala selain 100% gambarnya diregangkan, menurut monitor utama.
- Input baru tombol kiri mouse, dalam piksel frame, lewat `on_pointer`. Ketikan dan scroll belum sampai ke aplikasi.
- Membuka window butuh desktop interaktif. Tes `Window` ada di `crates/orata-runtime/tests/launch.rs`, yang dilewati CI.
