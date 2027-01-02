---
tags: [log]
tanggal: 2027-01-02
status: selesai
---

# P2-05 Looper

> [[Log Kerja]] · [[Plan]]

## Sebelum

**Tujuan:** `Looper`, `Handler`, dan `MessageQueue` milik framework jalan di VM, dan aplikasi yang diam tidak memakai CPU (PERF-05).

**Rencana:**

1. Program uji `Handler` di `tests/fixtures/core`, jawabannya ditulis tangan.
2. Implementasikan native `MessageQueue` dan yang kurang sampai program itu lulus.
3. Ukur waktu CPU saat antrean diam.

Branch ini bertumpu pada `p2-04-libcore-os` yang belum di-merge.

**Di luar irisan ini:** `Choreographer` dan `Parcel`.

**Belum diketahui:** apakah `Looper` bisa jalan tanpa bagian framework lain (`SystemClock`, `Log`, `Trace`).

## Sesudah

**Hasil:** `Looper`, `Handler`, dan `HandlerThread` milik framework jalan di VM; program `Loop` lulus, termasuk pesan tertunda dan bangun dari thread lain.

**CPU saat diam:** satu program yang menunggu 100 ms memakai 672 ms CPU, yang menunggu 10 detik 641 ms (build release). Hampir seluruhnya biaya boot.

**Temuan:** `Looper` menarik `Build`, jadi properti versi dan ABI harus ada. Nilainya masih ditulis di kode; membaca `build.prop` dari image akan lebih tepat.

**Belum dikerjakan:** `Choreographer`, `Parcel`, dan `nativeSetFileDescriptorEvents`. `clearCallingIdentity` dan `setThreadPriority` hanya stub. Item P2-05 di [[PRD]] belum dicentang.
