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

## Perbaikan: klik di kolom teks (2027-01-02)

Sebelum: dicoba user, mengklik `EditText` mematikan aplikasi. `InputMethodManager.showSoftInput` memakai `ThreadLocalRandom`, yang butuh `Thread.currentCarrierThread` yang belum ada. Tes window belum pernah mengklik kolom itu.

Sesudah: `currentCarrierThread` sama dengan `currentThread`, panggilan keyboard layar ke `input_method` dijawab kosong, dan tes window sekarang mengklik kolomnya. Percobaan sementara dengan Enter, Tab, panah, tahan lama, klik ganda, seret, klik kanan, maximize, dan restore tidak menimbulkan crash lagi. Percobaan itu tidak mencakup menu seleksi. Dicoba user lagi, pintasan tombol mematikan aplikasi karena native `KeyCharacterMap` belum ada; semuanya kini dijawab kosong, sesuai peta karakter yang memang kosong. Lalu mengetuk di tengah teks mematikan aplikasi: `Paint.getTextRunCursor` belum ada, dan kini diimplementasikan (hanya pasangan surrogate yang dianggap satu karakter). Percobaan sementara dengan kalimat panjang, ketuk, klik ganda, tahan lama, seret, dan panah masih menemukan satu celah: menu seleksi teks (salin, tempel) mematikan aplikasi. Ia butuh clipboard, drawable vektor, dan penggambaran window tumpuk, jadi tidak ditambal di sini. Pegangan kursor, yang menelan semua input sesudah teks diketuk, sekarang dilewati.

## Perbaikan: seleksi teks (2027-01-02)

Sebelum: dicoba user, teks di `EditText` tidak bisa dipilih, juga dengan Ctrl+A.

Sesudah: ada empat sebab.

- Aplikasi contoh mengukur layarnya sebelum window terpasang, sehingga layout teksnya mengingat seleksi tidak didukung. Android asli juga begitu; contohnya yang diperbaiki.
- `Path` masih kosong, jadi sorotan tidak tergambar. Kini diisi Skia, beserta `drawPath` (hanya isi, belum stroke).
- Mouse dikirim sebagai sentuhan. Kini sebagai `SOURCE_MOUSE` dengan posisi kursor, sehingga menyeret memilih teks.
- Sesudah resize, window baru tidak diberi tahu bahwa ia difokus, jadi keyboard mati. Tes yang lulus sebelumnya tidak membuktikan apa-apa karena ketikannya dibuang.

Dimatikan dengan sengaja: menu seleksi melayang dan seret-pindah teks (butuh window tumpuk). Clipboard hanya di dalam aplikasi, dan toast diabaikan. Celah yang ditemukan dan belum dikerjakan: `SecureRandom` (penyedia Conscrypt) belum ada, jadi `UUID.randomUUID` mematikan aplikasi.

Dicoba user lagi: tombol keyboard sesudah klik mouse mematikan aplikasi (`IWindowManager.setInTouchMode` belum ada). Sudah ditambahkan, dan `drawCircle` kini menggambar.

Lalu: mengetik di atas seleksi meninggalkan hurufnya tetap terpilih, sehingga huruf berikutnya menimpanya. Teks kini dikirim lewat `InputConnection.commitText` seperti keyboard Android, dan tombol diproses seketika supaya urutannya terjaga.
