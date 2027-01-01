---
tags: [adr]
aliases: [ADR 0007]
---

# ADR 0007: VarHandle sekarang, MethodHandle dan invoke-custom ditunda

- **Status:** Diterima
- **Tanggal:** 2027-01-01
- **Task:** P0-07

## Konteks

[[PRD]] meminta `invoke-polymorphic` dan `invoke-custom`, atau ADR yang menundanya. Yang diperiksa:

- `d8` (min-api 26, 28, 36) menulis `invoke-polymorphic` hanya untuk `VarHandle` dan `MethodHandle`. Lambda, record, dan penyambungan string di-desugar. Program Java dan Kotlin biasa tidak menghasilkan `invoke-custom`, `const-method-handle`, atau `const-method-type`.
- `core-oj` memakai `VarHandle` di kelas atomic dan concurrency, jadi dibutuhkan paling lambat P2-03.

## Keputusan

**Diimplementasikan:** `invoke-polymorphic` ke `VarHandle` untuk field instance, field static, dan elemen array, dengan semua access mode. Di bawah lock VM ([[0003-model-thread|ADR 0003]]) semuanya atomik dan berurutan, jadi varian `Volatile`, `Acquire`, `Release`, `Opaque`, dan `weak` berperilaku sama.

**Ditunda:** `MethodHandle.invoke` dan `invokeExact`, `invoke-custom`, `const-method-handle`, `const-method-type`, serta boxing dan unboxing di argumen `VarHandle`. Semuanya mencatat nama lengkapnya di log lalu melempar error. Ditinjau lagi di P2-02, saat daftar kebutuhan boot `core-oj` sudah ada, dan wajib selesai sebelum aplikasi nyata di Fase 3 kalau ternyata dipakai.

**Bentuk kelas:** `VarHandle` menyimpan `varType`, `coordinateType0`, dan `coordinateType1`, dan `FieldVarHandle` menyimpan `artField`, dengan nama yang sama seperti di `core-oj`. `artField` berisi nomor field milik VM.

## Alternatif

- **Tunda semuanya.** Memenuhi PRD, tetapi `VarHandle` tetap harus ada sebelum P2-03, di saat yang paling berisiko.
- **`MethodHandle` sekaligus.** Butuh konversi tipe lengkap dan kombinator, padahal belum ada program yang memakainya.

## Konsekuensi

- Di P2-03, `FieldVarHandle` dari `core-oj` dibuat oleh Java dan mengambil `artField` dari `Field.getArtField()`, jadi reflection harus memberi nomor yang sama.
- `core-oj` mengisi `accessModesBitMask`. Saat itu VM bisa memakainya menggantikan pemeriksaan tipe dan `final` miliknya.
- `StaticFieldVarHandle` milik `core-oj` turunan `FieldVarHandle`, jadi pemeriksaan kelas yang sekarang persis harus menjadi pemeriksaan turunan.

## Terkait

[[ADR]], [[0001-layout-objek|ADR 0001]], [[Crate orata-vm]]
