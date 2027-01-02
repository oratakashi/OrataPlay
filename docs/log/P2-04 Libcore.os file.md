---
tags: [log]
tanggal: 2027-01-02
status: selesai
---

# P2-04 Libcore.os file

> [[Log Kerja]] · [[Plan]] · [[P2-04 Native inti]] · [[0011-akses-file|ADR 0011]]

## Sebelum

**Tujuan:** `java.io` bisa membaca dan menulis file lewat `Libcore.os`, dengan errno yang benar.

**Rencana:**

1. Program uji file, jawabannya dari JVM.
2. Native `Libcore.os` untuk file di `orata-vm`, di balik `run --data <folder>`. Tanpa opsi itu akses file ditolak.
3. Tabel errno dengan tes.

**Di luar irisan ini:** akses lewat broker. Protokolnya baru punya `Open`, dan VM belum dijalankan di bawah broker.

**Belum diketahui:** native mana saja yang dipakai `java.io` milik `core-oj`.

## Sesudah

**Hasil:**

- `interp/files.rs`: `open`, `close`, `read`, `write`, `lseek`, `ftruncate`, `fsync`, `stat`, `fstat`, `remove`, `rename`, `mkdir`, `access`, `strerror`, dan native `java.io.UnixFileSystem` yang dipakai program uji.
- `orata-vm run --data <folder>`; tanpa itu akses file ditolak.
- Program `Files` sama dengan JVM, dan pesan errno di `Props` sesuai jawaban yang ditulis tangan. Tabel errno dan pemeriksaan path punya tes unit yang jalan di CI.
- Inventaris: 267 native ada, 6036 belum.

**Temuan:** konstanta errno dan `O_*` sudah ditulis di `OsConstants.java`, jadi `initConstants` tidak perlu diubah.

**Belum dikerjakan:** akses lewat broker (protokolnya baru punya `Open`), `FileChannel`/`mmap`, `statvfs`, izin dan waktu file, socket, dan proses. `..` ditolak walaupun Linux mengizinkannya. Item `Libcore.os` di [[Plan]] belum dicentang.
