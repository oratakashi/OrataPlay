---
tags: [adr]
aliases: [ADR 0001]
---

# ADR 0001: Layout objek

- **Status:** Diterima
- **Tanggal:** 2027-01-01
- **Task:** P0-01, dipakai mulai P0-04

## Konteks

Fase 0 memakai core library mini, tetapi P2-03 menggantinya dengan `core-oj` dari LineageOS 24.0. Sebagian kode Java di sana membaca field milik VM secara langsung. Kalau layout kita berbeda, VM harus dibongkar di Fase 2.

Hasil membaca `LineageOS/android_libcore` cabang `lineage-24.0`, commit `13a47e53a9ac`:

| Kelas | Yang diandalkan kode Java |
| --- | --- |
| `Object` | Field `shadow$_klass_` dan `shadow$_monitor_` (int). `getClass()` membaca yang pertama. `identityHashCode()` membaca hash dari yang kedua kalau dua bit teratasnya `10`, dengan 28 bit terbawah sebagai hash |
| `String` | Field hanya `count` dan `hash`. Karakternya dikelola runtime. `length()` memakai `count >>> 1` saat kompresi aktif. Semua konstruktor melempar error dan harus dialihkan ke `StringFactory` |
| `Class` | Kode Java membaca `accessFlags`, `classLoader`, `componentType`, `ifTable`, `name`, `primitiveType`, dan `superClass` |
| `Reference` | `referent` hanya diakses lewat native. `pendingNext` diisi GC |

## Keputusan

**Referensi** berupa `u32`, yaitu offset byte dari basis wilayah heap. Nilai 0 adalah `null`. Heap dibatasi di bawah 4 GiB dan objek selaras 8 byte. Lebar yang sama dengan satu register DEX membuat interpreter sederhana dan menghemat memori (PERF-02).

**Objek biasa**

| Offset | Ukuran | Isi |
| --- | --- | --- |
| 0 | 4 | `shadow$_klass_` |
| 4 | 4 | `shadow$_monitor_`, disebut lock word |
| 8 | - | Field superclass, lalu field kelas ini |

Di dalam satu kelas, field referensi diletakkan lebih dulu, lalu primitif dari yang terbesar. Celah alignment diisi field yang muat.

**Lock word**, ditentukan oleh dua bit teratas:

| Bit | Status |
| --- | --- |
| `00` | Tidak terkunci, atau thin lock |
| `01` | Indeks monitor penuh, hash disimpan di monitor |
| `10` | Identity hash 28 bit |
| `11` | Cadangan |

**Array:** panjang `i32` di offset 8. Elemen mulai di offset 12, atau 16 untuk `long` dan `double`.

**String:** `count` di offset 8, `hash` di 12, dan karakter langsung menyusul di 16. `count` adalah `panjang << 1 | flag`. Flag 0 berarti satu byte per karakter dan hanya dipakai kalau semua karakter berada di rentang 1 sampai 127. Flag 1 berarti UTF-16. String kosong selalu memiliki `count` 0. `invoke-direct` ke konstruktor `String` ditulis ulang linker menjadi pemanggilan `StringFactory`, dan hasilnya menggantikan semua register yang memegang objek `new-instance` tadi.

**Class:** objek `Class` memuat field Java yang sebenarnya, diikuti penyimpanan static field kelas itu. Dengan begitu `Unsafe` dan `VarHandle` bisa menunjuk static field sebagai objek dan offset. Metadata VM (method, vtable, peta referensi) berada di struktur Rust di luar heap, dihubungkan lewat indeks kelas. Field Java pada tabel di atas wajib diisi dengan benar. Field `Class` lain yang hanya dipakai ART boleh 0.

**Akses oleh VM:** offset field yang dikenal VM dicari berdasarkan nama saat boot, tidak ditulis sebagai konstanta. Field yang hilang menghasilkan error bertipe yang menyebut namanya. Kelas di `java/bootstrap` mendeklarasikan field di atas dengan nama dan tipe yang sama.

## Alternatif

- **Referensi 64 bit.** Tidak ada batas heap, tetapi objek lebih besar dan register perlu dua lebar.
- **Layout bebas lalu diterjemahkan di Fase 2.** Menunda masalah ke fase yang paling berisiko, dan perlu patch `core-oj`.
- **Meniru struktur `Class` milik ART seluruhnya.** Tidak perlu, karena kode Java tidak membaca sebagian besar field itu.

## Konsekuensi

- Heap per proses tidak bisa mencapai 4 GiB. Ini cukup untuk target produk.
- Objek `Class` berukuran tidak tetap, jadi GC harus mengenalinya secara khusus.
- Tabel kebutuhan di atas berasal dari pencarian teks pada `Object`, `Class`, `String`, dan `Reference`. Periksa lagi kelas lain, terutama reflection dan `Thread`, di P2-03.

## Terkait

[[ADR]], [[0002-gc|ADR 0002]], [[0004-frame-interpreter|ADR 0004]], [[Crate orata-vm]]
