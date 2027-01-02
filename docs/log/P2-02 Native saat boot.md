---
tags: [log]
tanggal: 2027-01-02
status: selesai
---

# P2-02 Native saat boot

> [[Log Kerja]] · [[Plan]] · [[P2-02 Inventaris native]]

## Sebelum

**Tujuan:** mengisi kolom "dipanggil saat boot" di `tools/system-image/natives.tsv` dari log VM, sekarang VM bisa boot `core-oj`.

**Rencana:**

1. `natives --log` juga mengenali baris `--trace`.
2. `natives.py` menjalankan satu program dengan `--trace` dan mengambil baris sebelum `main` aplikasi.
3. Buat ulang `natives.tsv`, tambah tes.

**Belum diketahui:** "boot" di sini baru berarti inisialisasi core library, belum framework.

## Sesudah

**Hasil:** `natives.tsv` dibuat ulang: 6303 native, 161 ada, 6142 belum, 48 dipanggil saat boot. Ke-48 sudah ada di VM.

**Temuan:** `--trace` sudah cukup sebagai sumber data, jadi VM tidak diubah.

**Belum diuji:** "boot" baru mencakup inisialisasi core library sampai sebelum `main`. Boot framework (`ActivityThread`) belum ada, jadi tandanya perlu diukur ulang di P2-07. Beberapa dari 48 itu masih stub (lihat `shortcut:` di kode).
