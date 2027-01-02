---
tags: [log, input]
tanggal: 2027-01-02
status: selesai
---

# IN-6 Menu seleksi dan klik kanan

> [[Log Kerja]] · [[Plan input dan clipboard]]

## Sebelum

**Tujuan:** menu salin/tempel melayang, klik kanan, dan seret-pindah teks, yang sekarang dimatikan.

**Rencana:** tiap `Surface` punya bitmap sendiri; posisi window diambil dari `ViewRootImpl`; frame disusun dari semua window; input diarahkan ke window di bawah pointer; penggantian method `Editor` di `linker.rs` dicabut; `VectorDrawable` digambar sejauh yang dipakai menu.

**Belum diketahui:** apakah menu melayang memakai `PopupWindow` lokal atau service toolbar seleksi; apa saja yang dibutuhkan ikon vektornya.

## Sesudah

**Hasil:**

- Window menumpuk: satu bitmap per window, posisi menurut gravity, pointer diarahkan ke window teratas di bawahnya (yang modal juga menerima klik di luarnya).
- Toolbar melayang (Cut, Copy, Paste) dan menu klik kanan (Undo, Paste, Select all) tergambar. Item menu klik kanan bisa diklik saat tes window dijalankan sendiri (tiga kali lulus, dan gagal kalau klik diarahkan ke luar item).
- `SecureRandom` dan `UUID.randomUUID` jalan (byte acak dari `BCryptGenRandom`); TLS tetap belum ada.
- `Path.computeBounds`, `PathParser` (SVG lewat Skia), `Canvas.setBitmap`, dan native lain yang diminta menu.

**Temuan:**

- `Editor` membuka menu sisipan kalau tombol ditahan 400 ms di ruang kosong, jadi seretan di tes window harus lebih cepat.
- Klik kanan dan tengah pada `Button` ikut menekannya.

**Belum dikerjakan atau belum diuji:**

- Klik pada item menu tidak sampai saat tes window berjalan di dalam `cargo test --workspace`; sebabnya belum ditemukan, jadi pemeriksaan itu tidak dipertahankan di tes.
- Tekan-lama dihitung dari waktu event diproses, bukan waktu Windows menerimanya: aplikasi yang macet sebentar bisa menganggap klik sebagai tekan-lama.
- Seret-pindah teks masih dimatikan.
- `VectorDrawable` tidak digambar: ikon panah dan overflow kosong.
- Baris teratas dan terbawah menu klik kanan terlihat terpotong di frame yang direkam; kemungkinan transisi muncul `PopupWindow` tidak selesai.
- `saveLayer` mengabaikan alpha, jadi menu tidak memudar.
- `Region` hanya stub: daerah sentuh toolbar tidak dipakai.
- Dialog dan `PopupWindow` aplikasi belum dicoba; perbandingan dengan emulator belum.

**Perbaikan CI (PR 33):**

- Sebelum: job `fuzz` gagal membangun `orata-vm` di Linux, karena dua cabang baru memakai modul grafis yang hanya ada di Windows.
- Sesudah: cabangnya diberi `cfg(windows)`. `cargo check -p orata-vm --target aarch64-linux-android` dan clippy Windows lulus; build Linux x86-64 hanya diperiksa CI. Catatan ini ditulis sesudah perbaikannya.
