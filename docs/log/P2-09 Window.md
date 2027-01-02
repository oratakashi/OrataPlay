---
tags: [log]
---

# P2-09 Window

> [[Home]] · [[Log Kerja]] · [[Plan]]

## Sebelum (2027-01-02)

P2-08 belum di-merge, jadi branch `p2-09-window` bertumpuk di atas `p2-08-view`. P2-08 sendiri belum selesai (`Path`, `Typeface`, dan lainnya); pemilik repo memilih mengerjakan window lebih dulu.

Irisan 1: layar Activity muncul sebagai jendela Windows.

- Broker membuat `HWND` dan memori bersama seukuran frame, lalu menduplikasi handle-nya ke aplikasi dengan hak memetakan saja (C5 di [[Plan]]).
- Aplikasi menggambar decor view ke memori itu sesudah activity resume, lalu meminta ditampilkan.
- Ukuran tetap 360x640 dp. Input, resize, dan configuration change menyusul.
- Win32 ada di crate baru `orata-window`, karena `orata-broker` melarang `unsafe`.

## Sesudah (2027-01-02)

Irisan 1 jalan: APK contoh di AppContainer tampil di window Windows. Keputusannya di [[0015-window-dan-frame|ADR 0015]], isinya di [[Crate orata-window]]. Protokol IPC naik ke versi 4.

- `ViewRootImpl` dilewati: `mVisibleFromClient` dimatikan sesudah `performResume` supaya `addView` tidak dipanggil, lalu decor view digambar sekali. Irisan input harus memilih antara meneruskan `MotionEvent` ke decor view sendiri atau menjalankan `ViewRootImpl` asli (butuh `IWindowSession`, vsync, dan jalur `Surface`).
- Lulus: `cargo test --workspace` (39 hasil ok, tidak ada yang dilewati), clippy `-D warnings`. `window_present` diperiksa di `crates/orata-runtime/tests/launch.rs`. Tangkapan layar window diperiksa manual pada skala 100%.
- Belum: input, resize, DPI selain regangan, configuration change, dan perintah untuk menjalankan APK sendiri. Memori proses aplikasi dengan window belum diukur.
