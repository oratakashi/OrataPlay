---
tags: [adr]
aliases: [ADR 0008]
---

# ADR 0008: Protokol IPC

- **Status:** Diterima
- **Tanggal:** 2027-01-01
- **Task:** P1-01

## Konteks

Proses aplikasi tidak tepercaya, jadi broker harus bisa membaca pesannya tanpa panic, tanpa alokasi tak terbatas, dan tanpa ikut macet. `orata-ipc` melarang `unsafe` ([[PRD]] bagian 2), jadi tidak boleh memuat kode pipe Win32.

## Keputusan

**Frame**, semua little-endian:

| Field | Ukuran | Isi |
| --- | --- | --- |
| panjang | 4 | Byte setelah field ini, paling besar 1 MiB |
| versi | 3 | Versi protokol |
| tipe | 1 | `Hello`, `Welcome`, `Request`, `Reply`, `Error`, `Event`, `Cancel` |
| ID | 4 | ID permintaan, 0 untuk yang lain |
| isi | sisanya | `postcard` |

Susunan header tidak boleh berubah antar versi, supaya versi yang beda bisa dikenali.

**Handshake:** aplikasi mengirim `Hello`, broker membalas `Welcome`. Versi harus sama persis. Pesan lain sebelum itu memutus sambungan.

**Transport** cukup `Read` dan `Write`. Setiap ujung punya satu thread pembaca dan satu thread penulis, sehingga batas waktu berlaku walau lawan berhenti membaca. Mengirim tidak pernah memblokir: antrean penuh menjadi error `Busy`.

**Batas per sambungan:** 32 permintaan lawan yang belum dibalas, 32 pesan di antrean masuk, dan 64 frame di antrean keluar. Paling buruk sekitar 64 MiB per arah. Permintaan yang melebihi batas ditolak.

**Pembatalan:** batas waktu yang habis atau `Call` yang dibuang mengirim `Cancel`. Penerima hanya melihat tandanya dan memutuskan sendiri untuk berhenti.

## Alternatif

- **Runtime async.** Dependensi besar untuk beberapa puluh sambungan lokal.
- **Transport lewat trait sendiri.** `Read` dan `Write` sudah cukup, dan tes bisa memakai `std::io::pipe`.
- **Memblokir saat antrean penuh.** Satu aplikasi yang berhenti membaca bisa menahan thread broker.

## Konsekuensi

- Transport di `orata-sandbox` (P1-02) harus bisa membaca dan menulis bersamaan. Named pipe yang dibuka sinkron menyerialkan keduanya pada satu handle, jadi perlu overlapped I/O atau dua pipe.
- Transport juga harus menutup pipe untuk memutus lawan yang diam, karena thread pembaca tidak bisa dihentikan dari sini.
- Skema pesan tiap service ditambahkan di P1-03 dan P1-04. Setiap perubahan arti menaikkan versi.

## Terkait

[[ADR]], [[Crate orata-ipc]]
