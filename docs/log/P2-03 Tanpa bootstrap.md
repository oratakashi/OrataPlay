---
tags: [log]
tanggal: 2027-01-02
status: selesai
---

# P2-03 Tanpa bootstrap

> [[Log Kerja]] · [[Plan]] · [[P2-03 Core-oj]]

## Sebelum

**Tujuan:** menyelesaikan sisa P2-03: `java/bootstrap` keluar dari jalur produk, dan jalur `core-oj` punya tes regresi di repo.

**Rencana:**

1. `extract.py` menaruh DEX boot classpath di `boot/` pada image.
2. `orata-vm run` tidak lagi membawa core library mini; boot classpath dari `--boot` (file atau folder) atau `ORATA_BOOT`.
3. Tes program memakai `java/bootstrap` secara eksplisit, plus tes `core-oj` yang jalan kalau `ORATA_BOOT` diisi.

**Belum diketahui:** apakah semua boot jar (termasuk framework) bisa dimuat sekaligus tanpa masalah.

## Sesudah

**Hasil:**

- `orata-vm` tidak lagi menyertakan `java/bootstrap`; `run` butuh `--boot` (file atau folder) atau `ORATA_BOOT`.
- `extract.py` menulis `boot/` berisi DEX dari 52 boot jar (79 MB).
- Tes `programs_match_the_jvm_on_core_oj` lulus dengan `ORATA_BOOT` menunjuk folder itu; di CI ia dilewati.

**Temuan:** semua boot jar bisa dimuat sekaligus. Biayanya sekitar 0,6 detik per proses pada build release (0,2 detik dengan enam jar core saja) dan 7 detik pada build debug. Ini relevan untuk waktu start.

**Belum diuji:** item Plan "inisialisasi bertahap sampai ICU" belum dicentang: selain charset, native ICU belum ada.
