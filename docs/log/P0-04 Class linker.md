---
tags: [log, fase-0, vm]
tanggal: 2027-01-01
status: selesai
---

# P0-04 Class linker

> [[Log Kerja]] · [[Plan#6. Fase 0 DEX VM minimal]] · Sebelumnya: [[P0-03 Decoder dan disassembler]]

## Sebelum

**Tujuan:** [[Crate orata-vm]] bisa memuat kelas dari DEX, menyusun hierarki dan tabel method, menginisialisasi kelas sesuai JLS 12.4.2, dan melempar error Java yang benar.

**Rencana:**

1. Baca [[0001-layout-objek|ADR 0001]] sampai [[0003-model-thread|ADR 0003]] dan perilaku class linker ART.
2. Tabel kelas per loader dengan delegasi bertingkat, deteksi siklus hierarki.
3. Layout field, vtable, tabel interface, default dan miranda method, resolusi field dan method.
4. Inisialisasi statis untuk dua thread, termasuk kelas yang gagal.
5. Registry native method yang mencatat nama lengkap method yang belum ada.
6. Tes memakai [[Crate orata-dex-testkit|testkit]].

**Belum diketahui:**

- Seberapa jauh heap yang dibutuhkan sebelum [[Plan#6. Fase 0 DEX VM minimal|P0-05]].
- Inisialisasi statis butuh menjalankan `<clinit>`, sedangkan interpreter baru ada di P0-06.

## Sesudah

**Dibuat:**

- Class linker di [[Crate orata-vm]]: loader bertingkat, deteksi siklus, layout [[0001-layout-objek|ADR 0001]], vtable, tabel interface, default dan miranda method, resolusi, aturan akses, dan pemilihan method saat invoke.
- Aturan kombinasi access flag yang belum diperiksa parser, sesuai janji di P0-02.
- Urutan inisialisasi JLS 12.4.2 lewat trait `InitHost`, supaya [[0003-model-thread|lock VM]] bisa dipasang di P0-06.
- Registry native method.
- `java/bootstrap`: `Object`, `Class`, `String`, `Enum`, `Throwable`, dan kelas error yang dipakai linker, ditulis sendiri.
- Target fuzzing `dex_link`, juga di CI.

**Keputusan selama mengerjakan:**

- Pemuatan dan inisialisasi memakai stack sendiri, bukan rekursi, supaya hierarki sangat dalam tidak menghabiskan stack.
- Pemilihan method diuji dengan membandingkan 16 kasus terhadap program Java yang sama di JVM (`tests/fixtures/dispatch/`).
- Akses private antar-nestmate tidak perlu aturan khusus: `d8` 9.2 mengubahnya menjadi accessor `-$$Nest$...`, dicek dengan `--min-api` 28 dan 36.

**Bug yang ditemukan tes sebelum commit:** panic saat menimpa method (kelas yang sedang disusun dicari di daftar kelas), celah alignment tidak diisi dari alamat terkecil, dan resolusi gagal kalau method pertama sebuah kelas tidak punya kode.

**Dijalankan:** `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, dan `cargo deny check` lolos di Windows. Fuzzing `dex_link` 60 detik, sekitar 480 ribu input, tanpa crash, oom, atau timeout. CI belum dijalankan untuk branch ini.

**Belum ada:**

- Heap: objek `Class`, area static, dan nilai awal field static ([[Plan#6. Fase 0 DEX VM minimal|P0-05]]).
- Menjalankan `<clinit>` sungguhan dan membuat objek exception: interpreter (P0-06) yang mengisi `InitHost`.
- Penggantian `String.<init>` ke `StringFactory` dan pencarian offset field yang dikenal VM saat boot.
- `ClassLoader` buatan aplikasi. Delegasinya sekarang selalu induk lebih dulu.
