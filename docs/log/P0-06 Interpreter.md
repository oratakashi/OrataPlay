---
tags: [log, fase-0, vm]
tanggal: 2027-01-01
status: selesai
---

# P0-06 Interpreter

> [[Log Kerja]] · [[Plan#6. Fase 0 DEX VM minimal]] · Sebelumnya: [[P0-05 Heap dan GC]]

## Sebelum

**Tujuan:** [[Crate orata-vm]] menjalankan bytecode: semua opcode selain `invoke-polymorphic`, `invoke-custom`, dan `const-method-*` (P0-07), dengan exception, monitor, dan thread menurut [[0003-model-thread|ADR 0003]] dan [[0004-frame-interpreter|ADR 0004]].

**Rencana:**

1. Kelas bootstrap untuk exception, `Runnable`, dan `Thread`.
2. Interpreter: register, array, field, invoke, branch, `switch`, exception, monitor, thread.
3. Root GC dari frame, monitor, dan thread (menyelesaikan P0-05).
4. Tes per opcode dengan pembuat DEX, diulang dalam mode stres GC, dan program Java yang jawabannya diambil dari JVM.

**Belum diketahui:**

- Apakah `d8` selalu menulis `monitor-enter` eksplisit untuk method `synchronized`.
- `InitHost` meminjam linker dari luar host, mungkin perlu diubah supaya `<clinit>` bisa dijalankan interpreter.

## Sesudah

**Dibuat:**

- Interpreter di [[Crate orata-vm]] (`src/interp`): semua opcode kecuali `invoke-polymorphic`, `invoke-custom`, dan `const-method-*`, yang melempar `VerifyError` dengan pesan P0-07.
- Exception dengan stack trace bernomor baris, `ExceptionInInitializerError`, dan `StackOverflowError`.
- Thin lock, monitor penuh, identity hash, `wait`/`notify`, `sleep`, `join`, interupsi, thread daemon, dan lock VM FIFO dengan kuantum 5 ms.
- Root GC dari frame, monitor, dan thread. Ini menyelesaikan butir yang tertunda dari [[P0-05 Heap dan GC]].
- `Vm::run` untuk menjalankan method static. Perintah `orata-vm run` tetap di P0-08.
- `java/bootstrap`: exception yang dilempar VM, `Runnable`, `Thread`, dan method `Object` baru.

**Keputusan selama mengerjakan:**

- [[0006-bangun-thread|ADR 0006]]: satu condvar menggantikan antrean masuk per monitor.
- `InitHost` berubah: method-nya menerima `&mut self` dan host menyediakan linker.
- `volatile` tidak diberi perlakuan khusus, karena lock VM sudah memberi urutan yang lebih kuat.
- Plan meminta commit terpisah (a) sampai (f). Tidak dilakukan: lock VM menyentuh semua bagian, jadi interpreter ditulis sekaligus.

**Temuan:**

- `d8` menulis `monitor-enter` eksplisit untuk method `synchronized`, jadi interpreter tidak perlu melihat flag method.
- `new int[5][7]` butuh `java.lang.reflect.Array`, dan cast ke `Integer[]` butuh `Integer`. Keduanya masuk daftar P0-08.
- Program pembanding sempat menggantung di JVM: tiga interupsi tanpa jabat tangan bisa menyatu. Programnya diperbaiki.

**Dijalankan:** `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (101 tes), dan `cargo deny check` lolos di Windows. Tes per opcode dan 13 kasus pembanding JVM lolos, juga dalam mode stres GC. Tes interpreter dan inisialisasi diulang 10 kali tanpa gagal. Satu kali `cargo test` gagal di `link.exe` (1105) dan lolos saat diulang. Fuzzing `dex_link` 120 detik, 132.378 run, tanpa crash.

**Belum diuji atau belum ada:**

- Eksekusi bytecode belum di-fuzz. `dex_link` tidak menjalankan method, karena loop tanpa batas butuh anggaran instruksi lebih dulu.
- Kecepatan interpreter belum diukur. Itu bagian laporan gate Fase 0.
- `finalize()` dan `ReferenceQueue.add` belum dijalankan.
- CI dan jalur Unix belum dijalankan untuk branch ini.
