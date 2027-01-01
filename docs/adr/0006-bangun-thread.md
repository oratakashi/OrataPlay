---
tags: [adr]
aliases: [ADR 0006]
---

# ADR 0006: Satu sinyal bangun untuk semua thread yang menunggu

- **Status:** Diterima
- **Tanggal:** 2027-01-01
- **Task:** P0-06

## Konteks

[[0003-model-thread|ADR 0003]] memberi setiap monitor penuh antrean masuk dan antrean tunggu sendiri. Dengan satu lock VM, antrean per monitor menambah status yang harus dijaga, padahal belum ada pengukuran yang menunjukkan perebutan monitor.

## Keputusan

Lock VM adalah antrean FIFO. Thread yang menunggu perubahan (monitor dipegang thread lain, `wait`, `sleep`, `join`, inisialisasi kelas) keluar dari antrean dan tidur di satu condvar bersama. Setiap perubahan yang bisa ditunggu membangunkan semuanya, lalu masing-masing memeriksa ulang syaratnya. Antrean tunggu per monitor tetap ada, supaya `notify` membangunkan yang paling lama. Bagian lain ADR 0003 tetap berlaku.

## Alternatif

- **Antrean masuk per monitor.** Tidak ada bangun yang sia-sia, tetapi lebih banyak kode dan lebih banyak cara untuk kehilangan sinyal.

## Konsekuensi

- Biaya sebanding dengan jumlah thread yang tidur setiap kali ada monitor dilepas. Untuk program dengan banyak thread, ukur di Fase 2.
- Urutan thread yang merebut monitor mengikuti antrean lock VM, bukan urutan mereka mulai menunggu monitor itu.

## Terkait

[[ADR]], [[0003-model-thread|ADR 0003]], [[Crate orata-vm]]
