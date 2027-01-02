---
tags: [log, fase-2]
tanggal: 2027-01-02
status: berjalan
---

# P2-07 Proxy service

> [[Log Kerja]] · [[Plan]]

## Sebelum

**Tujuan:** proses aplikasi mulai lewat `ActivityThread`, bind application, lalu launch activity sampai resume, dengan service activity, package, window, display, dan input sebagai proxy Java. State-nya tinggal di broker.

**Rencana:** telusuri dulu apa yang dipanggil framework saat start, lalu tulis irisannya di sini. Branch `p2-07-proxy`, dari `main` setelah PR 25.

**Belum diketahui:** bagaimana proxy AIDL dibuat tanpa menulis ratusan method kosong.

### Irisan

**Temuan:** kode AIDL memakai `queryLocalInterface`, jadi service bisa berupa objek Java di proses yang sama tanpa transaksi Binder. Satu `java.lang.reflect.Proxy` cukup untuk melayani interface apa pun dan mencatat method yang belum ada.

1. `java.lang.reflect.Proxy` di VM (utang P2-04).
2. `ServiceManager` diisi proxy dari `java/framework`, dengan pencatatan method yang belum ada.
3. `ActivityThread.main` sampai `attachApplication` dan `bindApplication`.
4. Launch activity sampai resume.
5. State pindah ke broker lewat IPC, lalu window, display, dan input.

Irisan 3 ke atas dirinci setelah log menunjukkan apa yang dipanggil.

## Sesudah

### Irisan 1: `java.lang.reflect.Proxy` (2027-01-02)

- Native baru: `Proxy.generateProxy`, `Class.getDeclaredMethodsUnchecked`, dan `Method.getExceptionTypes` (selalu kosong).
- `Class.forName` dengan loader bukan null sekarang memakai loader aplikasi, bukan loader pemanggil. Kode boot seperti `Proxy` jadi bisa melihat interface milik aplikasi.
- Tes `Proxies` membandingkan hasilnya dengan JVM.
- Belum: `UndeclaredThrowableException`, karena anotasi belum dibaca.

### Irisan 2: service proxy di `java/framework` (2027-01-02)

- `orata.Services.install()` mengisi cache `ServiceManager` dengan enam proxy. Irisan 3 memanggilnya saat proses aplikasi mulai.
- `Throwable.nativeGetStackTrace` ditambahkan, karena `printStackTrace` gagal tanpanya.
- Tes `Services` (perlu `ORATA_SYSTEM`) memeriksa keenam `Stub.asInterface` dan pesan method yang belum ada.
- **Temuan:** `WindowManagerGlobal.getWindowManagerService()` melempar `ApplicationSharedMemory not initialized`. Di Android, memori itu diberikan system server saat bind application, jadi dikerjakan di irisan 3.

### Irisan 3: `ActivityThread` sampai bind application (2027-01-02), belum selesai

- `orata.AppMain` menjalankan `Services.install()` lalu langkah `ActivityThread.main`. `main` asli tidak dipanggil karena `TrustedCertificateStore` memuat library TLS native (Fase 3).
- `attachApplication` membaca paket dari manifest APK lalu memanggil `IApplicationThread.bindApplication`. Panggilan itu diterima, dan `handleBindApplication` berjalan sampai baris yang memeriksa `Typeface`.
- Native baru diisi mengikuti log: `ApplicationSharedMemory`, `DebugStore`, `VMDebug`, `VMRuntime`, `LocaleNative`, `DdmServer`, `Canvas.nSetCompatibilityVersion`, dan `UnixFileSystem.canonicalize0`.
- `InvocationTargetException` sekarang juga mengisi `cause`, supaya laporan VM menulis `Caused by`.
- **Belum:** `Application.onCreate` belum tercapai. Fixture `Launch` sudah ada tetapi belum masuk daftar tes.
- **Penghalang:** `Typeface.<clinit>` butuh data ICU (`apex/com.android.i18n/etc/icu/icudt78l.dat`, yang belum bisa dibaca proses aplikasi) dan native font, yang direncanakan di P2-08.

