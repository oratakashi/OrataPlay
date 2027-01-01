---
tags: [log, fase-0, vm]
tanggal: 2027-01-01
status: selesai
---

# P0-05 Heap dan GC

> [[Log Kerja]] · [[Plan#6. Fase 0 DEX VM minimal]] · Sebelumnya: [[P0-04 Class linker]]

## Sebelum

**Tujuan:** [[Crate orata-vm]] bisa mengalokasikan objek, array, string, dan objek `Class`, lalu membersihkannya dengan mark-sweep sesuai [[0002-gc|ADR 0002]] dan [[0001-layout-objek|ADR 0001]].

**Rencana:**

1. Wilayah heap yang dicadangkan lalu di-commit sesuai kebutuhan, di modul kecil yang memuat `unsafe`.
2. Allocator dengan kelas ukuran dan jalur objek besar, dengan batas yang bisa diatur.
3. Mark-sweep dengan stack eksplisit, handle untuk kode native, reference, finalizer, dan string intern.
4. Objek `Class` beserta static field dan nilai awalnya, yang ditunda dari [[P0-04 Class linker]].
5. Tes: 1 GB alokasi dalam heap 64 MB, daftar berantai panjang, graf acak dalam mode stres.

**Belum diketahui:**

- Root dari frame, monitor, dan thread baru ada sesudah interpreter (P0-06).
- Perlu dependency baru untuk memanggil `VirtualAlloc` dan `mmap`; lisensinya harus lolos `cargo deny`.

## Sesudah

**Dibuat:**

- Heap di [[Crate orata-vm]]: wilayah yang dicadangkan lalu di-commit (`VirtualAlloc`, `mmap`), halaman 32 KiB per kelas ukuran, dan jalur objek besar.
- Mark-sweep dengan stack eksplisit, soft, weak, dan phantom reference, finalizer, string intern yang weak, mode stres, dan `OutOfMemoryError` yang dibuat saat boot.
- `Vm`: objek, array, string, field, objek `Class`, dan nilai awal static yang ditunda dari [[P0-04 Class linker]]. Kode di luar crate hanya memegang handle.
- `java/bootstrap` ditambah `java.lang.ref`, `OutOfMemoryError`, dan `Object.finalize`.

**Keputusan selama mengerjakan:**

- `unsafe` hanya ada di `region.rs`. Crate ini memakai `deny(unsafe_code)` dengan satu pengecualian untuk modul itu.
- Dependency baru: `windows-sys` 0.61.2 dan `libc` 0.2.192, versinya dikunci. `cargo deny` sekarang juga memeriksa target Linux, karena fuzzing CI membangun di sana.
- Halaman kosong dipakai ulang, tidak dikembalikan ke OS.
- GC berkala jalan sesudah alokasi sebanyak data hidup, minimal 8 MB.

**Bug yang ditemukan sebelum commit:** ambang GC berkala dibandingkan dengan pemakaian yang ikut naik, sehingga GC praktis hanya jalan saat heap penuh. Tes `garbage_is_collected_before_the_heap_is_full` gagal sebelum perbaikan. Kegagalan nilai static satu kelas juga bisa terlempar ke kelas lain.

**Dijalankan:** `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (95 tes), dan `cargo deny check` lolos di Windows. Tes 1 GB alokasi dalam heap 64 MB lolos (AC 3). Fuzzing `dex_link`, yang sekarang juga membuat objek `Class`, 60 dan 90 detik tanpa crash, oom, atau timeout. Jalur Unix hanya dicek tipenya lewat target `aarch64-linux-android`. CI belum dijalankan untuk branch ini.

**Belum ada:**

- Root dari frame, monitor, dan thread: disambung bersama interpreter (P0-06). Lock word belum dipakai.
- Menjalankan `finalize()` dan `ReferenceQueue.add`: VM baru menyerahkan daftarnya.
- Pemeriksaan tipe saat menyimpan referensi (`ArrayStoreException`): tugas interpreter.
- `Class.name`, `ifTable`, dan `classLoader` masih null.
- Jeda GC dan fragmentasi belum diukur.
