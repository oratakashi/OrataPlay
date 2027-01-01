---
tags: [log, fase-0, gate]
tanggal: 2027-01-01
status: selesai
disetujui: 2027-01-01
---

# Gate Fase 0

> [[Log Kerja]] · [[Plan#Gate Fase 0]] · [[P0-08 Bootstrap dan CLI]]

Dijalankan di Windows 11, Intel i7-12700F. **Disetujui 1 Jan 2027.**

## Acceptance criteria

| AC | Hasil |
| --- | --- |
| 1. Minimal 40 program sama dengan JVM | Lolos: 50 program (37 Java, 13 Kotlin), stdout dan exit code sama dengan JDK 21, juga dengan heap 4 MB dan mode stres GC |
| 2. Fuzzing parser 30 menit | Lolos: `dex_parse` 1.828 detik dan sekitar 2,5 juta run, `dex_link` 1.825 detik dan sekitar 2,2 juta run. Crash, hang, dan OOM: 0 |
| 3. Alokasi 1 GB dalam heap 64 MB | Lolos: tes `a_gigabyte_of_garbage_fits_in_64_mb` |

Catatan untuk AC 1: pesan `ArithmeticException` pembagian nol berbeda. VM menulis `divide by zero` seperti ART, JVM menulis `/ by zero`. Program uji tidak mencetaknya.

## Kecepatan interpreter

Build release, median dari 3 kali jalan. Kolom JDK satu kali jalan. Sumbernya `fixtures/programs/bench/Bench.java`.

| Kasus | OrataPlay (ms) | JDK `-Xint` (ms) | JDK JIT (ms) |
| --- | --- | --- | --- |
| `fib(30)` | 645 | 33 | 4 |
| Aritmetika, 30 juta putaran | 5710 | 173 | 46 |
| Sieve, 5 × 1 juta | 2752 | 104 | 15 |
| `invoke-interface`, 5 juta | 1433 | 68 | 2 |
| Alokasi, 2 juta objek | 2149 | 69 | 11 |
| `StringBuilder`, 100 ribu angka | 797 | 23 | 3 |

Interpreter 20 sampai 35 kali lebih lambat dari interpreter HotSpot. Penyebabnya belum diprofil. Ini berpengaruh ke cold start (C11), jadi perlu diukur lagi di gate Fase 2.

## Ditunda

- `MethodHandle`, `invoke-custom`, `const-method-*`, dan boxing di `VarHandle` ([[0007-method-handle-ditunda|ADR 0007]]).
- Bagian core library yang belum ada ([[Crate orata-vm#Kelas bootstrap]]). Semuanya diganti `core-oj` di P2-03.
- Optimasi interpreter, sampai pengukuran Fase 5 atau kalau cold start bermasalah.
