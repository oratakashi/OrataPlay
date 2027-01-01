---
tags: [log, fase-0, vm]
tanggal: 2027-01-01
status: selesai
---

# P0-07 VarHandle

> [[Log Kerja]] · [[Plan#6. Fase 0 DEX VM minimal]] · Sebelumnya: [[P0-06 Interpreter]]

## Sebelum

**Tujuan:** `invoke-polymorphic` ke `VarHandle` berjalan di [[Crate orata-vm]]. `MethodHandle`, `invoke-custom`, dan `const-method-*` ditunda lewat ADR.

**Rencana:**

1. Program Java yang memakai `VarHandle`, dengan jawaban dari JVM, sebagai tes yang gagal lebih dulu.
2. Kelas bootstrap `java.lang.invoke` dengan nama field yang sama dengan `core-oj`.
3. `VarHandle` untuk field instance, field static, dan elemen array, semua access mode.
4. ADR penundaan, handbook, dan checkbox.

**Temuan sebelum menulis kode:**

- `d8` (min-api 26, 28, 36) menulis `invoke-polymorphic` hanya untuk `VarHandle` dan `MethodHandle`. Lambda, record, dan penyambungan string di-desugar, sehingga program Java biasa tidak menghasilkan `invoke-custom` atau `const-method-*`. Program Kotlin beserta `kotlin-stdlib` 2.5.0 juga tidak.
- `core-oj` memakai `VarHandle` di kelas atomic dan concurrency.

**Belum diketahui:** seberapa sering `core-oj` butuh `MethodHandle` saat boot.

## Sesudah

**Dibuat:**

- `invoke-polymorphic` ke `VarHandle` di [[Crate orata-vm]] (`src/interp/handles.rs`): field instance, field static, dan elemen array, semua access mode.
- `java.lang.invoke` di `java/bootstrap`, beberapa exception, `TYPE` milik kelas boxed, dan `Class.getComponentType()`.
- [[0007-method-handle-ditunda|ADR 0007]] menunda `MethodHandle`, `invoke-custom`, `const-method-*`, dan boxing.

**Temuan:**

- `String.length()` belum ada di bootstrap. Masuk daftar P0-08.
- `link.exe` berkali-kali gagal dengan LNK1105 di `target/` pada drive D: (exFAT). Menjalankan tes dengan `CARGO_TARGET_DIR` di drive NTFS tidak mengalaminya. Penyebabnya belum dipastikan.

**Dijalankan:** `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (103 tes), dan `cargo deny check` lolos di Windows. Tes dan clippy memakai `CARGO_TARGET_DIR` di NTFS. Tes `varhandle` membandingkan 7 kasus dengan JVM, juga dalam mode stres GC, dan diulang 10 kali tanpa gagal sebelum dijalankan di seluruh suite.

**Belum diuji atau belum ada:**

- Jalur error untuk `MethodHandle` dan boxing tidak punya tes.
- Akses `private` antar nestmate lewat `findVarHandle` ditolak, berbeda dari JVM.
- CI belum dijalankan untuk branch ini.
