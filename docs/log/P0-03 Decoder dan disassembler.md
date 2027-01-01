---
tags: [log, fase-0, dex]
tanggal: 2027-01-01
status: berjalan
---

# P0-03 Decoder dan disassembler

> [[Log Kerja]] · [[Plan#6. Fase 0 DEX VM minimal]] · Sebelumnya: [[P0-02 Parser DEX]]

## Sebelum

**Tujuan:** membaca semua instruksi Dalvik, memeriksa struktur tiap method (lapis 2 di [[0005-dex-tidak-valid|ADR 0005]]), dan menampilkan bytecode lewat `orata-vm disasm`.

**Rencana:**

1. Unduh compiler Kotlin 2.5.0 dari rilis JetBrains ke `D:\Android\kotlinc-2.5.0`, dan cocokkan checksum-nya. Lihat [[Setup Lingkungan]].
2. Tulis satu tabel opcode sebagai sumber untuk decoder, disassembler, dan kelak JIT. Bandingkan isinya dengan `dex_instruction_list.h` di ART.
3. Tulis pemeriksaan method: register, target lompatan, payload, rentang try, index, dan akhir kode.
4. Buat fixture dari Kotlin dan Java dengan `d8`, lalu bandingkan hasil disassembler dengan `dexdump` untuk setiap instruksi.
5. Perluas mutasi dan [[Fuzzing]] sampai ke instruksi.

**Belum diketahui:**

- Apakah `d8` bisa menghasilkan versi 041. Kalau tidak, pakai fixture ART dan [[Crate orata-dex-testkit|testkit]].
- Apakah ada kode `d8` yang sah tetapi melanggar aturan pemeriksaan kita.

## Sesudah

Belum selesai.
