---
tags: [adr]
aliases: [ADR 0004]
---

# ADR 0004: Frame interpreter

- **Status:** Diterima
- **Tanggal:** 2027-01-01
- **Task:** P0-01, diimplementasikan di P0-06

## Konteks

GC butuh root presisi, sedangkan register DEX tidak menyebutkan tipenya. Konstanta 0 bisa berarti angka nol atau `null`, dan satu register bisa berganti tipe di tengah method.

## Keputusan

Setiap frame memiliki dua larik sepanjang `registers_size`: `values` (`u32`) dan `refs` (referensi `u32`).

| Operasi | `values` | `refs` |
| --- | --- | --- |
| Tulis primitif, termasuk `const` 0 | nilai | `null` |
| Tulis primitif lebar | dua register berurutan | keduanya `null` |
| Tulis referensi | offset referensi | offset yang sama |
| Baca primitif, `if-eqz`, `if-eq` | dibaca | - |
| Baca sebagai objek | - | dibaca |

Akibatnya:

- Konstanta 0 terbaca sebagai angka 0 maupun sebagai `null` tanpa perlakuan khusus.
- Perbandingan referensi memakai `values`, yang isinya sama dengan `refs`.
- Angka yang dipakai sebagai objek oleh DEX rusak terbaca `null`. Angka tidak pernah bisa menjadi pointer.
- GC cukup membaca `refs`, tanpa analisis tipe.

Frame juga menyimpan method, posisi instruksi dalam code unit, dan tautan ke frame pemanggil. Hasil invoke dan exception tertunda berada di status thread, dan termasuk root. Semua frame suatu thread berada di satu stack VM yang berkesinambungan.

Dispatch memakai satu loop dengan `match` atas opcode. Teknik lain hanya dipakai kalau pengukuran di P5-01 menunjukkan manfaat.

## Alternatif

- **Tag per register.** Hemat memori, tetapi setiap pembacaan perlu memeriksa tag.
- **Peta tipe statis dari verifier.** Tanpa biaya saat eksekusi, tetapi butuh verifier tipe penuh sebelum program pertama berjalan.

## Konsekuensi

- Setiap tulis register menyentuh dua larik. Ini biaya interpreter yang diterima.
- Peta ini tidak membuktikan kelas objek sudah benar. Itu ditangani ADR 0005.
- Semua status frame bisa dibaca di titik mana pun, yang dibutuhkan JDWP (P4-10) dan deoptimisasi (P5-02).

## Terkait

[[ADR]], [[0002-gc|ADR 0002]], [[0005-dex-tidak-valid|ADR 0005]], [[Format DEX]], [[Crate orata-vm]]
