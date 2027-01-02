---
tags: [log]
tanggal: 2027-01-02
status: selesai
---

# P2-02 Inventaris native

> [[Log Kerja]] · [[Plan]]

## Sebelum

**Tujuan:** daftar semua method `native` di DEX image P2-01, ditandai ada atau belum ada di VM, dan dipanggil saat boot menurut log VM.

**Rencana:**

1. Subcommand `orata-vm natives`, memakai parser `orata-dex` dan daftar native yang terdaftar di VM.
2. `tools/system-image/natives.py` mengambil DEX dari jar dan APK image, lalu menulis hasil yang bisa di-diff.
3. Tes CLI, lalu jalankan pada image.

**Belum diketahui:**

- Apakah parser menerima semua DEX asli Android 17.
- VM belum bisa boot framework (P2-03), jadi log boot belum ada.

## Sesudah

**Hasil:**

- `orata-vm natives` dan `tools/system-image/natives.py`. Hasil untuk image P2-01 ada di `tools/system-image/natives.tsv`.
- 63 arsip, 64 DEX, 6303 native method: 18 sudah ada di VM, 6285 belum.
- Paling banyak: `android.graphics` 1041, `android.opengl` 954, `android.media` 752.

**Temuan:**

- `orata-dex` menerima semua 64 DEX dari image Android 17.
- "Ada" berarti signature-nya terdaftar di VM. Implementasinya dibuat untuk kelas `java/bootstrap`, jadi belum tentu cocok dengan `core-oj` (P2-03).

**Belum diuji:**

- Tanda "dipanggil saat boot" belum ada datanya (`?` di semua baris), karena VM belum bisa boot framework. Log VM juga belum mencatat panggilan ke native yang sudah ada. Task ini belum dicentang di [[PRD]] sampai keduanya ada (P2-03).

Tanda saat boot diselesaikan di [[P2-02 Native saat boot]].
