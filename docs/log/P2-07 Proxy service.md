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

### Irisan 3 lanjutan: data ICU (2027-01-02)

Dipilih jalur asli: `handleBindApplication` dijalankan apa adanya, dan kebutuhannya dipenuhi di VM. Branch `p2-07-typeface`.

- `/system` dan `/apex` dari folder `--system` terbaca oleh aplikasi, hanya baca. `ANDROID_I18N_ROOT` diisi.
- Memori native read-only untuk `FileChannel.map`: halaman dibaca saat disentuh.
- Tes `Icu` membaca `icudt78l.dat` lewat pemetaan dan memanggil `ULocale.addLikelySubtags`.
- `handleBindApplication` sekarang sampai membaca `/system/etc/fonts.xml`.
- **Penghalang berikutnya:** `java.util.regex` (dipakai `FontListParser`) belum punya native. Sesudahnya native font.

### Irisan 3 selesai: sampai `Application` (2027-01-02)

Fixture `Launch` lulus dan masuk daftar tes: proses aplikasi berjalan dari `ActivityThread` sampai `Application` milik `com.contoh.app` terbuat.

- `java.util.regex` jalan di atas crate `fancy-regex` 0.22 (MIT, disetujui pemilik repo). Tes `Patterns` membandingkannya dengan JVM.
- Native font hanya menyimpan susunan (bobot, gaya, keluarga). Berkas font belum dibaca (P2-08).
- `ServiceManager` menjawab "tidak ada" untuk service di luar enam proxy. Method baru di `activity`, `package`, dan `display` diisi sesuai yang dipanggil. Semua izin ditolak sampai P4-07.
- Satu layar tetap 1280x800 160 dpi (`orata.DisplayManager`) sampai P2-09.
- `NetworkSecurityConfigProvider` diganti kelas kosong: TLS dan `networkSecurityConfig` dikerjakan di Fase 3.
- `System.loadLibrary` dianggap berhasil tanpa memuat apa pun (Fase 5).
- Folder data terlihat sebagai `/data/data/app`, bukan `/data/data/<paket>`.
- Memori puncak `Launch` di PC pengembang: 136 MB private, 144 MB working set, 1,9 detik. Batas PERF-02 150 MB, jadi sisanya tipis.
- **Belum:** aplikasi dengan `classes.dex` sendiri (`run` belum memuatnya), dan belum ada activity (irisan 4).

### Irisan 4: activity sampai resume, rencana (2027-01-02)

Sebelum menulis kode.

1. `run --apk` memuat `classes*.dex` dari APK ke loader aplikasi, dan `findLoadedClass` mencarinya di sana.
2. Fixture APK mendapat satu `Activity` (dan `Application`) berkode.
3. `orata.ActivityManager` mengirim `ClientTransaction` berisi `LaunchActivityItem` dan `ResumeActivityItem` lewat `IApplicationThread.scheduleTransaction`, jalur yang dipakai system server.
4. Native dan method service yang kurang diisi mengikuti log, sampai `onResume`.

Window dan gambar belum: irisan 5, P2-08, dan P2-09.

### Irisan 4 selesai: sampai `onResume` (2027-01-02)

Fixture `Launch` sekarang mencetak `Application.onCreate`, `onCreate`, `onStart`, dan `onResume` dari kelas di dalam APK.

- `run --apk` memuat `classes*.dex` ke loader aplikasi.
- Anotasi field dan nilai default anotasi dibaca dari DEX (`annotations.rs`); `Settings` butuh keduanya.
- `orata.ActivityManager` mengirim `LaunchActivityItem` dan `ResumeActivityItem`, dan daftar compat change yang mati dibaca dari `compatconfig`.
- Properti `RenderNode` disimpan (`nodes.rs`) karena `View` membacanya balik. `Paint`, `Path`, `Matrix`, dan `VectorDrawable` hanya punya handle; penulisnya diabaikan.
- `Path.approximate` selalu garis lurus, jadi kurva animasi belum benar.
- Fixture memakai `Theme.Material.NoActionBar`. Tema dengan action bar belum dicoba sampai selesai.
- Activity keluar di `onResume`, sebelum window ditambahkan. `IActivityClientController` menjawab kosong; state ke broker di irisan 5.
- `extract.py` sekarang ikut menyalin `compatconfig`. Image yang sudah diekstrak perlu diekstrak ulang; skrip yang diubah sudah dicoba ke folder sementara (441 file, 22 file compat).
- Memori puncak `Launch`: 144 MB private, 151 MB working set, 2,1 detik (PERF-02: 150 MB private).
- `cargo test --workspace`, clippy, dan `cargo deny` lulus. Inventaris: 745 dari 6303 native ada.
- CI `fuzz` di PR 27 gagal karena `fuzz/Cargo.lock` belum memuat `fancy-regex`. Lock diperbarui dengan versi yang sama seperti lock utama.

### Irisan 5: state activity di broker, rencana (2027-01-02)

Sebelum menulis kode. PR 27 sudah di-merge; branch `p2-07-broker` dari `main`.

1. `orata-runtime` (baru, sudah ada di arsitektur [[PRD]]): dijalankan broker dengan `--ipc`, mencari image, APK, dan folder data dari letak exe-nya, menjalankan `orata.AppMain`, dan melapor ke broker.
2. `AppRequest::Activity` di `orata-ipc`; broker menyimpan activity terakhir per proses.
3. Proxy `IActivityClientController` memanggil native yang diteruskan VM ke runtime.
4. Bukti: broker sungguhan menjalankan APK contoh di AppContainer sampai activity `resumed` tercatat. Butuh `ORATA_BOOT` dan `ORATA_SYSTEM`.

State window, display, dan input menyusul setelah ada window (P2-09).

### Irisan 5 selesai: broker melihat activity resume (2027-01-02)

- `orata-runtime` dijalankan broker di AppContainer dan membawa APK contoh sampai resume. Broker mencatat `activity_resumed`, dan `app_exit` dengan kode 0 serta activity terakhirnya.
- Protokol IPC versi 3: `AppRequest::Activity`.
- `orata-vm run` dan runtime memakai satu jalur (`launch.rs`).
- Fixture memanggil `finish()` di `onResume`, supaya tidak ada window.
- Bukti: `cargo test -p orata-runtime` dengan image. CI tidak punya image, jadi tes ini dilewati di sana.
- Belum: state window, display, dan input (setelah ada window), dan perintah broker untuk menjalankan aplikasi.

Lihat [[Crate orata-runtime]].
