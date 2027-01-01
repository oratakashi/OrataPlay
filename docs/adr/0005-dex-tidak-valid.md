---
tags: [adr]
aliases: [ADR 0005]
---

# ADR 0005: Penanganan DEX tidak valid

- **Status:** Diterima
- **Tanggal:** 2027-01-01
- **Task:** P0-01, diimplementasikan di P0-02 sampai P0-06

## Konteks

Input DEX tidak boleh menyebabkan panic (PRD bagian 2). Aplikasi sudah terkurung di AppContainer, tetapi bytecode jahat tetap tidak boleh merusak memori VM: itu menyulitkan diagnosis, dan program penyerang harus tetap gagal di semua lapisan.

Verifier tipe penuh memberi jaminan paling kuat, tetapi besar dan akan menunda Fase 0.

## Keputusan

Pemeriksaan dibagi tiga lapis:

| Lapis | Waktu | Diperiksa | Kalau gagal |
| --- | --- | --- | --- |
| 1. File | Saat DEX dibuka | Header, checksum, batas dan alignment setiap bagian, urutan ID, semua index | File ditolak dengan error bertipe |
| 2. Method | Sekali, sebelum eksekusi pertama | Opcode dikenal, register di dalam frame, lompatan ke awal instruksi, payload selaras, rentang try/catch, eksekusi tidak melewati akhir kode | `VerifyError` |
| 3. Eksekusi | Setiap operasi | Kelas objek cocok dengan pemilik field atau method, batas array, jenis elemen, jumlah argumen | Exception Java yang sesuai |

Lapis 1 punya batas biaya: jumlah byte yang diperiksa tidak boleh melewati 64 kali ukuran file ditambah 1 MiB. Tanpa batas ini, file kecil yang merujuk satu item besar dari ribuan tempat bisa membuat validasi berjalan berjam-jam.

Setelah lapis 2 lolos, interpreter boleh mengakses register tanpa pemeriksaan batas. Setiap blok `unsafe` yang memakainya merujuk ke invarian ini.

Lapis 3 mencegah field dibaca dengan offset milik kelas lain. Hasil pemeriksaan boleh di-cache per lokasi instruksi.

`orata-dex` mengerjakan lapis 1 dan 2 tanpa `unsafe`. Lint crate itu melarang indexing langsung, `unwrap`, `expect`, `panic!`, dan aritmetika yang bisa overflow di luar tes.

Image sistem melewati pemeriksaan yang sama. Jalur khusus untuknya hanya dibuat kalau pengukuran start di Fase 2 menunjukkan perlu, lewat ADR baru.

## Alternatif

- **Verifier tipe penuh sejak awal.** Menghapus biaya lapis 3, tetapi besar dan tidak dibutuhkan AC Fase 0.
- **Percaya pada output `d8`.** Tidak bisa, karena APK adalah input tidak tepercaya.

## Konsekuensi

- Kode yang ditolak verifier Android karena tipe tetap bisa mulai berjalan di sini, lalu gagal saat eksekusi.
- JIT (P5-02) butuh informasi tipe per register. Sebagian pekerjaan verifier tipe akan muncul di sana.

## Terkait

[[ADR]], [[0004-frame-interpreter|ADR 0004]], [[Format DEX]], [[Crate orata-dex]], [[Fuzzing]]
