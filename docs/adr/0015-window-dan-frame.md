---
tags: [adr]
aliases: [ADR 0015]
---

# ADR 0015: Window milik broker dan frame bersama

- **Status:** Diterima
- **Tanggal:** 2027-01-02
- **Task:** P2-09

## Konteks

Aplikasi berjalan di AppContainer dan tidak tepercaya. Swapchain lintas proses baru ada di P4-01, sedangkan Fase 2 butuh window (C5 di [[Plan]]).

## Keputusan

- Broker membuat `HWND`, satu thread dan message loop per window, di crate [[Crate orata-window]]. Crate itu ada karena `orata-broker` melarang `unsafe`.
- Piksel lewat section tanpa nama berukuran tetap. Broker membuatnya, lalu menduplikasi handle ke aplikasi dengan hak memetakan baca dan tulis saja.
- `AppRequest::Window` meminta window, `AppRequest::Present` menampilkan isi section. Ukuran dibatasi 4096 x 4096, satu window per aplikasi, judulnya nama package dari broker.
- Section tidak pernah dipinjam sebagai slice. Broker menyalinnya dulu, karena aplikasi bisa menulis kapan saja.
- GDI (`StretchDIBits`) yang menggambar. Menutup window mematikan proses aplikasinya.

## Alternatif

- **Piksel lewat pipe IPC.** Satu frame 360 x 640 sudah 900 KB, mendekati batas frame 1 MiB.
- **Window milik proses aplikasi.** Memberi kode tak tepercaya akses ke win32k dan membuatnya bisa meniru window lain.
- **GPUI.** Dipakai untuk UI OrataPlay sendiri; window aplikasi hanya butuh menampilkan bitmap dan meneruskan input.

## Konsekuensi

- Aplikasi bisa menulis saat broker menyalin, jadi frame bisa robek. Tidak ada yang lain yang bisa dirusaknya.
- Satu frame disalin dua kali per tampilan. P4-01 mengganti jalur ini dengan DirectComposition.
- Resize belum ada: section-nya berukuran tetap.

## Terkait

[[ADR]], [[0009-sandbox|ADR 0009]], [[0010-broker|ADR 0010]]
