---
tags: [log]
---

# P2-09 Input

> [[Home]] · [[Log Kerja]] · [[Plan]]

## Sebelum (2027-01-02)

Irisan 2 dari P2-09, di branch `p2-09-input` dari `main` sesudah PR 30. Catatan irisan 1 di [[P2-09 Window]].

Tujuannya klik mouse mengubah teks tombol di window. View yang tidak menempel ke window tidak menjalankan `post`, padahal klik dikirim lewat `post`. Jadi pilihannya `ViewRootImpl` asli, dengan `IWindowSession`, vsync, dan `Surface` buatan sendiri, bukan meneruskan `MotionEvent` langsung ke decor view.

## Sesudah (2027-01-02)

Klik mouse di window mengubah teks tombol. Keputusannya di [[0016-viewrootimpl-asli|ADR 0016]]. Protokol IPC naik ke versi 5.

- Sepanjang jalan diperbaiki: `System.nanoTime` memakai jam dinding (sekarang monoton), layar 1280 x 800 padahal window 360 x 640, dan aplikasi yang crash di thread utama menggantung tanpa keluar.
- `crates/orata-runtime/tests/launch.rs` sekarang mengklik window sungguhan; status keluar 0 hanya datang dari `onClick`. Tes berhenti sendiri setelah 3 menit.
- Lulus: `cargo test --workspace` (39 hasil ok, tidak ada yang dilewati), clippy `-D warnings`, `cargo deny`. Tangkapan layar sesudah klik diperiksa manual pada skala 100%.
- Memori VM menjalankan APK contoh: 78 MB private, 166 MB working set. Proses aplikasi dengan window belum diukur.
- Belum saat itu: keyboard, scroll, fokus window, resize, DPI, dan configuration change.

## Irisan 3: keyboard, scroll, dan fokus (2027-01-02)

Bagian "Sebelum" irisan ini tidak ditulis terpisah; rencananya: kirim tombol, teks, roda, dan fokus dari window lewat jalur yang sama dengan klik (protokol versi 6).

Hasil: mengetik, menghapus, menggulir, lalu mengklik di window sungguhan sampai ke aplikasi, dan hurufnya tergambar di `EditText`.

- Bug VM yang ditemukan: `Class.isInstance` selalu `false` untuk interface, karena badan `core-oj` membaca `ifTable`. Akibatnya teks editable tidak pernah disusun ulang.
- `MotionEvent.isTouchEvent` sempat menganggap roda sebagai sentuhan.
- Latar bawaan `EditText` gagal dimuat: gambarnya 9-patch dan `ImageDecoder` belum membaca dari `InputStream`. APK contoh memakai latar polos; ini celah terbuka.
- `Paint.nGetCharArrayBounds` masih stub dengan kotak kosong.
- Belum: IME, tombol mouse kanan, roda horizontal, resize, DPI, dan configuration change.
