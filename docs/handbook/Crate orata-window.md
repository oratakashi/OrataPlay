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

- Window bisa di-resize. Ukuran baru dilaporkan sebagai `Input::Resize` sesudah tepinya dilepas, lalu `resize` mengganti framenya. Di skala selain 100% gambarnya diregangkan, menurut monitor utama; pindah monitor belum ditangani.
- Input lewat `on_input`: tombol kiri mouse dan roda (piksel frame), tombol keyboard sebagai keycode Android (`keys.rs`), karakter yang diketik sebagai teks, dan fokus window. Tombol mouse lain, roda horizontal, dan IME belum ada.
- Membuka window butuh desktop interaktif. Tes `Window` ada di `crates/orata-runtime/tests/launch.rs`, yang dilewati CI.
