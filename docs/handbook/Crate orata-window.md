---
tags: [handbook, crate]
---

# Crate orata-window

> [[Home]] · [[Arsitektur]] · [[0015-window-dan-frame|ADR 0015]]

Window Win32 milik broker dan memori frame yang dibagi dengan aplikasi (P2-09).

## Isi

- `Frame::create` membuat section RGBA, `Frame::open` memetakan handle yang diterima. `write` dan `read` menyalin satu frame utuh.
- `Window::open` membuka window yang menampilkan sebuah `Frame`, dan `present` menggambar ulang isinya. `on_close` dipanggil kalau pengguna menutupnya.

- `clipboard::read` dan `write` menangani teks clipboard (`CF_UNICODETEXT`), dengan batas ukuran dan akhir baris Windows. `CF_HTML` belum. `Window::focused` dipakai broker untuk mengizinkan baca (IN-5).

## Yang perlu diingat

- `tests/clipboard.rs` memakai window station sendiri, jadi clipboard pengguna tidak tersentuh. Tes lain tidak boleh menulis clipboard sungguhan.

- Window bisa di-resize. Ukuran baru dilaporkan sebagai `Input::Resize` sesudah tepinya dilepas, lalu `resize` mengganti framenya. Di skala selain 100% gambarnya diregangkan, menurut monitor utama; pindah monitor belum ditangani.
- Input lewat `on_input`: tiga tombol mouse, hover, dan kedua roda (piksel frame); tombol samping menjadi Back dan Forward; tombol keyboard sebagai keycode Android (`keys.rs`) beserta huruf dari layout yang aktif, teks tanpa tombol, dan fokus window. Tombol volume dibiarkan ke Windows. `set_cursor` mengganti bentuk kursor sesuai `PointerIcon`. `set_text_input` menyalakan IME Windows hanya untuk kolom teks biasa dan meletakkan daftar kandidat di dekat kursor; komposisinya digambar aplikasi (`ime.rs`). `set_soft_keyboard` menampilkan keyboard layar Windows.
- Huruf milik sebuah tombol diambil dari `WM_CHAR`-nya saat `WM_KEYDOWN`, jadi tidak dikirim dua kali. Tes yang mengirim `WM_KEYUP` harus mengisi bit 30 dan 31 `lparam`.
- Membuka window butuh desktop interaktif. Tes `Window` ada di `crates/orata-runtime/tests/launch.rs`, yang dilewati CI.
