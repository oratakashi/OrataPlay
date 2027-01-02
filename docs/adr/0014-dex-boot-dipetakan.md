---
tags: [adr]
aliases: [ADR 0014]
---

# ADR 0014: DEX boot dipetakan ke memori

- **Status:** Diterima
- **Tanggal:** 2027-01-02
- **Task:** P2-08

## Konteks

DEX framework dari image berukuran sekitar 79 MB. Dibaca biasa, semuanya menjadi memori privat di setiap proses aplikasi. Aplikasi contoh dengan satu `Button` mencapai 150 MB, batas PERF-02.

## Keputusan

- `region::Mapped` di [[Crate orata-vm]] memetakan berkas DEX boot hanya-baca (`CreateFileMappingW`).
- Berkasnya dibuka dengan berbagi baca saja dan handle-nya ditahan, supaya isinya tidak bisa berubah selama pemetaan dipakai.
- Di Unix, yang hanya dipakai fuzzing, berkas tetap dibaca biasa.
- DEX aplikasi tetap di memori privat, karena harus diekstrak dari APK.

## Alternatif

- **Crate `memmap2`.** Dependensi baru untuk beberapa baris, dan `unsafe`-nya tetap ada di pemanggil.
- **Gabungkan semua DEX menjadi satu snapshot.** Lebih hemat waktu start, tetapi jauh lebih besar pekerjaannya.

## Konsekuensi

- Memori privat aplikasi contoh turun dari 150 MB ke 71 MB. Working set tetap sekitar 160 MB, karena halaman yang disentuh tetap dihitung, tetapi halaman itu dipakai bersama antar aplikasi.
- System image tidak bisa ditimpa selama ada aplikasi yang berjalan. Pembaruan image harus menunggu.

## Terkait

[[ADR]], [[0002-gc|ADR 0002]]
