---
tags: [log, fase-0, dex]
tanggal: 2027-01-01
status: selesai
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

**Hasil:** [[Crate orata-dex]] bisa membaca semua 224 opcode, memeriksa method sebelum dijalankan, dan menampilkan bytecode. `orata-vm disasm` tersedia, lihat [[Crate orata-vm]].

- Tabel opcode cocok dengan `dex_instruction_list.h` di ART: nama, format, jenis index, alur, dan register lebar.
- Fixture dari Kotlin dan Java untuk versi 035, 037, 038, 039, dan 041, ditambah file buatan berisi semua opcode. Hasil disassembler sama dengan `dexdump` di setiap instruksi.
- Diuji manual dengan tiga DEX besar dari `d8`, total 1,45 juta instruksi. Urutannya sama dengan `dexdump` dan tidak ada method yang ditolak. Ada 22 baris `const-string` yang berbeda, hanya pada cara menulis karakter kontrol.
- Mutasi acak sekarang juga mengenai instruksi. [[Fuzzing]] 1 menit dengan 5 proses: 760 ribu input tanpa crash.

**Temuan:**

- `d8` bisa menghasilkan versi 041 lewat flag eksperimen, jadi fixture nyata tersedia. Lihat [[Format DEX]].
- `d8` menaruh `nop` sebelum payload di kode mati. Karena itu larangan "masuk ke payload" hanya berlaku untuk kode yang bisa dicapai, sama seperti ART.
- ART melarang dua `switch` berbagi satu tabel. Aturan ini diikuti, karena sekaligus menjaga biaya pemeriksaan tetap linear.

**Belum diuji:**

- Jumlah dan tipe argumen `invoke` terhadap prototipe method. Ini bagian lapis 3 di [[0005-dex-tidak-valid|ADR 0005]], dikerjakan di P0-06.
- Fuzzing 30 menit, yang dijalankan di gate Fase 0.
