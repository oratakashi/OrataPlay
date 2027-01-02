---
tags: [log]
tanggal: 2027-01-02
status: berjalan
---

# P2-03 Core-oj

> [[Log Kerja]] · [[Plan]]

## Sebelum

**Tujuan:** mengganti core library mini dengan `core-oj`, `core-libart`, dan ICU dari image P2-01. Task berukuran XL, jadi dikerjakan bertahap.

**Rencana tahap pertama:**

1. Tambah `orata-vm run --boot <file.dex>` supaya boot classpath bisa diganti.
2. Jalankan program uji Fase 0 di atas `core-oj` dan catat penghalang pertama.
3. Perbaiki penghalang berurutan, dengan tes di `java/bootstrap` tetap lulus.

**Belum diketahui:**

- Field dan perilaku apa dari VM yang diharapkan `core-oj` (C1 di [[Plan]]).
- Berapa native method yang harus ada sebelum `main` pertama jalan.

## Sesudah (tahap pertama)

**Hasil:**

- `orata-vm run --boot <dex>...` untuk mengganti boot classpath.
- `core-oj` dan kawan-kawan termuat, dan `System.<clinit>` berjalan sampai `MethodHandles.Lookup`.
- Native baru: `Unsafe` (akses objek, CAS, fence, ukuran array), `Class.classForName`, `Class.getPrimitiveClass`, `VMStack.getStackClass2`, `identityHashCodeNative`.
- `Thread` memakai field `nativePeer` kalau ada.

**Temuan:**

- Penghalang berikutnya: `Class.getDeclaredConstructorInternal`, awal dari reflection (objek `java.lang.reflect.Constructor` dan `Method`).
- Belum ada objek `ClassLoader`, dan `Unsafe` dengan alamat mentah belum didukung.

**Belum diuji:** belum ada satu pun program Fase 0 yang selesai di atas `core-oj`. Native baru tidak punya tes otomatis karena `core-oj` tidak ada di repo dan CI. `java/bootstrap` masih jalur default.

## Sesudah (tahap kedua: reflection)

**Hasil:**

- `src/interp/reflect.rs`: `getDeclaredConstructorInternal`, `getDeclaredMethodInternal`, `getDeclaredField`, `getDeclaredFields`, `getParameterTypesInternal`, `Field.getNameInternal`, `Field.getArtField`.
- `artMethod` berisi nomor method VM, `artFieldIndex` berisi nomor field, dan `Field.offset` bisa langsung dipakai `Unsafe`.
- Native `String` milik `core-oj`, `getNameNative`, `getInnerClassFlags`, `Array.createObjectArray`.
- Stub sementara: `OsConstants.initConstants` (konstanta tetap 0) dan `Linux.sysconf` (selalu 1).

**Temuan:** penghalang berikutnya sudah bukan reflection, melainkan lapisan OS. `System.<clinit>` butuh `VMRuntime` (class path, versi), `libcore.io.Linux` (`getenv`, `getpwuid`, `uname`, penulisan file), dan versi ICU.

**Belum diuji:** hanya pemecah prototipe yang punya tes otomatis; native lain hanya dijalankan lewat boot manual. `Method.invoke`, `Constructor.newInstance0`, dan `VarHandle` asli belum dibuat karena boot belum sampai ke sana.

## Sesudah (tahap ketiga: lapisan OS)

**Hasil:** ke-50 program uji Fase 0 jalan di atas `core-oj` dengan stdout dan exit code sama dengan JVM (dijalankan manual dengan `--boot`).

- `os.rs`: `VMRuntime`, `libcore.io.Linux` untuk stdout dan stderr, `StringFactory`.
- `charset.rs`: UTF-8, US-ASCII, ISO-8859-1, dan tiga UTF-16 tanpa ICU4C.
- Thread: main thread dibentuk lewat konstruktor asli, `System` diinisialisasi sebelum `main`, `nativePeer` dikosongkan dan `join` dibangunkan saat thread selesai.
- `Method.invoke`, `Character`, `Reference`, array multidimensi, konstruktor `String` lewat `StringFactory`.

**Temuan:**

- `newStringFromUtf16Bytes` dan `fillBytes*` memakai offset byte, dan parameter ketiga `newStringFromUtf16Bytes` jumlah karakter.
- `core-oj` menandai "belum ada cause" dengan menunjuk dirinya sendiri.
- Urutan inisialisasi penting: `System` yang dipicu dari `<clinit>` `VMRuntime` melihat kelas setengah jadi.

**Belum diuji:** CI tidak menjalankan jalur `core-oj`. `newInstance` dan `VarHandle` asli belum ada. Kinerja belum diukur.
