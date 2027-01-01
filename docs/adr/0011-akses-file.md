---
tags: [adr]
aliases: [ADR 0011]
---

# ADR 0011: Akses file lewat broker

- **Status:** Diterima
- **Tanggal:** 2027-01-01
- **Task:** P1-04

## Konteks

Aplikasi tidak boleh mengirim path host, dan tidak punya akses ke folder di luar miliknya (SEC-02 dan SEC-12 di [[PRD]]). Storage bersama nanti hanya bisa dibuka lewat broker. Broker berjalan dengan hak pengguna, jadi kesalahan di sini membocorkan file pengguna. Aplikasi bisa menulis di folder `data` miliknya, jadi isinya tidak boleh dipercaya.

## Keputusan

**Permintaan:** `AppRequest::Open` berisi path Android virtual dan mode `Read`, `Write`, atau `ReadWrite`. Balasannya nilai handle di proses aplikasi. Versi protokol naik menjadi 2.

**Path:** saat ini hanya `/data/data/<package sendiri>/` dan `/data/user/0/<package sendiri>/`, yang menunjuk folder `data`. Nama yang ditolak: kosong, berakhir titik atau spasi (mencakup `.` dan `..`), memuat `\ : * ? " < > |` atau karakter kontrol, lebih dari 255 unit UTF-16, atau nama perangkat Windows.

**Pembukaan:** satu panggilan `NtCreateFile` relatif terhadap akar data milik broker, dengan `OBJ_DONT_REPARSE`. Windows menolak reparse point di tingkat mana pun di bawah akar, termasuk kalau folder `data` sendiri diganti. Tidak ada jeda antara memeriksa dan membuka.

**Hard link:** file dengan lebih dari satu link ditolak, sebelum isinya dikosongkan.

**Oplock:** `FILE_COMPLETE_IF_OPLOCKED`, lalu ditolak sebagai sibuk. Tanpa ini, aplikasi yang memasang oplock pada filenya sendiri menghentikan seluruh broker.

**Handle:** `DuplicateHandle` dengan hak baca atau tulis data sesuai mode, ditambah baca atribut dan sinkronisasi. Tanpa hapus, ubah ACL, atau ubah pemilik.

## Alternatif

- **Buka lalu periksa path akhirnya** dengan `GetFinalPathNameByHandleW`. Pembukaan untuk menulis sudah membuat file di luar akar sebelum diperiksa.
- **Periksa tiap komponen lalu buka.** Aplikasi bisa menukar folder dengan junction di antaranya.
- **Hanya menolak reparse point yang keluar dari akar.** Butuh mengikuti dan menyelesaikan targetnya sendiri. Aplikasi Android di sini belum membutuhkan symlink.

## Konsekuensi

- Symlink di dalam `data` tidak didukung.
- `a` dan `A` adalah file yang sama, karena Windows tidak membedakan huruf besar.
- Folder induk tidak dibuat otomatis. Daftar isi folder, hapus, dan ganti nama belum ada permintaannya.
- Kesalahan diteruskan sebagai teks. Kode `errno` ditambahkan saat sisi Java membutuhkannya.
- Storage bersama (P3-11) memakai `open_beneath` dengan akar lain.

## Terkait

[[ADR]], [[Crate orata-broker]], [[Crate orata-sandbox]]
