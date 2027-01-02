---
tags: [log]
tanggal: 2027-01-02
status: berjalan
---

# P2-04 Native inti

> [[Log Kerja]] · [[Plan]]

## Sebelum

**Tujuan:** tahap pertama P2-04: native reflection, `Runtime`, `System`, `Thread`, dan `SystemProperties`. `Libcore.os` ke Win32 dikerjakan sesudahnya.

**Rencana:**

1. Program uji yang memakai API platform di atas `core-oj`, jawabannya dari JVM (`tests/fixtures/core`).
2. Implementasikan native yang kurang sampai program itu sama.
3. Periksa batas objek di `Unsafe`.

Catatan: sumber program uji sudah dibuat sebelum bagian ini ditulis.

**Belum diketahui:** berapa banyak native `core-oj` di luar daftar yang dibutuhkan.

## Sesudah

**Hasil (tahap pertama):**

- Reflection: `Constructor.newInstance`, `getDeclaredConstructors`, `getField`, `Field.get`/`set` semua tipe, `getInterfaces`, dan nama serta tipe hasil method.
- `Runtime` (memori dan GC), `Thread.holdsLock`, `System.mapLibraryName`, `SystemProperties`, dan `CharsetUtils.toUtf8Bytes`.
- `sun.misc.Unsafe` memakai native yang sama dengan `jdk.internal.misc.Unsafe`; keduanya memeriksa batas objek.
- `Platform` sama dengan JVM, `Props` sesuai jawaban yang ditulis tangan, dan 50 program Fase 0 tetap lulus di atas `core-oj`.
- Inventaris: 242 native ada, 6061 belum.

**Temuan:** program uji kecil menemukan native di luar daftar P2-04 (`CharsetUtils`), jadi daftar kerja sebaiknya terus digerakkan program uji.

**Belum dikerjakan:** `Libcore.os` ke Win32 lewat broker, perintah `getprop`, annotation, `Proxy`, stack trace thread lain, alamat memori mentah di `Unsafe`, dan pemeriksaan akses di reflection. Karena itu item P2-04 di [[Plan]] belum dicentang.
