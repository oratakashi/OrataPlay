---
tags: [produk]
---

# PRD OrataPlay

> [[Home]] · Rencana pelaksanaan: [[Plan]] · Ringkasan teknis: [[Arsitektur]] · Keputusan: [[ADR]]

1 Jan 2027 · @Oratakashi

## 1. Ringkasan produk

OrataPlay menjalankan aplikasi Android di Windows sebagai aplikasi Windows biasa: muncul di Start Menu, punya jendela dan ikon taskbar sendiri, dan terisolasi dari file pengguna. Tidak ada VM, emulator, atau launcher. OrataPlay adalah lapisan kompatibilitas yang ditulis dalam Rust di atas framework Android dari LineageOS.

### Pengguna sasaran

| Pengguna | Yang dicari | Mulai terlayani |
| --- | --- | --- |
| Developer Android native (Java/Kotlin) | Mencoba APK dan men-debug dari Android Studio tanpa menyalakan emulator | Fase 3; Compose mulus di Fase 5 |
| Developer hybrid (React Native, Flutter) | Sama, untuk aplikasi yang membawa library native | Build x86\_64 di Fase 5; APK arm64 saja di Fase 6 |
| Pengguna kasual | Memakai aplikasi Android ringan seperti aplikasi Windows | Fase 3 (aplikasi tanpa kode native), diperluas di Fase 4 sampai 6 |
| Gamer yang lelah dengan beratnya emulator seperti BlueStacks | Memainkan game tanpa menjalankan satu mesin virtual | Fase 6 dimulai dari game 2D arm64; kontrol dan game 3D di Fase 7 |

Batas yang perlu jujur disampaikan: game 3D baru dikerjakan di Fase 7 dan tidak semua game dijanjikan jalan, dan game atau aplikasi yang mensyaratkan Play Integrity bisa menolak jalan, karena OrataPlay tidak mengakalinya.

**Tiga pembeda, berurutan menurut prioritas:**

1. Terasa native: Start Menu, taskbar, toast, Jump List, dan uninstall dari Settings.
2. Aman: setiap aplikasi berjalan di AppContainer sendiri.
3. Multi-app: beberapa aplikasi aktif bersamaan, dan alarm menyala walau aplikasinya tertutup.

### Target platform

| Item | Keputusan |
| --- | --- |
| Host | Windows 11 x64 |
| Android | Android 17 (API 37), dibangun dari source LineageOS 24.0 (cabang lineage-24.0, basis android-17.0.0\_r1) |
| Aplikasi bawaan | Settings dan file manager (DocumentsUI), dibangun dari source LineageOS 24.0 |
| Bahasa | Rust untuk host dan runtime, Kotlin/Java untuk sisi framework |
| ABI aplikasi | Tanpa kode native (Fase 3), x86\_64 (Fase 5), arm64-v8a (Fase 6) |

### Di luar cakupan

- Menyertakan aplikasi Google di installer, image, repo, atau server OrataPlay. GMS asli dan Play Store hanya diunduh dari proyek GApps atas permintaan pengguna (FR-26).
- API GMS di luar FR-23 dan FR-24 saat memakai microG, seperti login akun Google dan Maps.
- Toko aplikasi buatan sendiri.
- Mengakali Play Integrity, lisensi, atau proteksi aplikasi. OrataPlay selalu mengaku sebagai OrataPlay.
- Lebih dari satu device virtual per komputer, dan otomasi input untuk bot.
- Aplikasi bawaan selain Settings dan file manager (microG adalah komponen sistem tanpa entri Start Menu), seperti telepon, kamera, galeri, atau launcher.
- Root, library 32-bit, serta host Windows ARM64, macOS, dan Linux.

## 2. Aturan kerja untuk agent

Kerjakan satu fase sampai semua acceptance criteria-nya lolos, lalu berhenti dan laporkan hasilnya. Jangan memulai fase berikutnya tanpa persetujuan.

### Wajib

1. Setiap task (`P0-01` dan seterusnya) menjadi satu branch atau commit terpisah dengan ID task di judulnya.
2. Setiap task membawa tes yang gagal tanpa perubahan itu.
3. Sebelum selesai, jalankan `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, dan `cargo test --workspace`.
4. Setiap blok `unsafe` punya komentar `// SAFETY:` yang menjelaskan invariannya. Crate `orata-dex`, `orata-apk`, dan `orata-ipc` memakai `#![forbid(unsafe_code)]`.
5. Input dari APK, DEX, IPC, gambar, atau font tidak boleh menyebabkan panic. Kembalikan error bertipe.
6. Method atau service yang belum ada harus mencatat nama lengkapnya di log, lalu melempar error. Jangan mengembalikan nilai palsu tanpa jejak.
7. Keputusan arsitektur baru ditulis sebagai ADR singkat di `docs/adr/`.
8. Laporan akhir hanya memuat hal yang benar-benar dijalankan. Tulis “belum dites di Windows” kalau memang begitu.

### Dilarang

- Membaca, menyalin, atau menerjemahkan source TinyDroid. Acuan yang boleh: spesifikasi DEX, source LineageOS dan AOSP, source microG (Apache-2.0) dan Firebase Android SDK (Apache-2.0), serta dokumentasi Microsoft.
- Menambah dependensi tanpa versi terkunci dan pemeriksaan lisensi lewat `cargo-deny`.
- Melemahkan sandbox supaya tes atau aplikasi lolos.
- Membuat pengecualian khusus untuk satu package name.

### Berhenti dan tanya

- Acceptance criteria tidak bisa dipenuhi tanpa mengubah PRD.
- Dibutuhkan hak admin, driver kernel, atau kapabilitas AppContainer baru.
- Dependensi berlisensi GPL, AGPL, LGPL, atau nonkomersial. Pengecualian yang sudah disetujui: `core-oj` dari source LineageOS (GPLv2 dengan Classpath Exception).

## 3. Arsitektur

Broker adalah satu-satunya proses tepercaya. Semua yang menyentuh data dari APK berjalan di AppContainer.

```
Start Menu / taskbar / .apk / toast / Task Scheduler
                     |
                     v
orata-broker.exe   (hak user biasa, tepercaya)
  |  paket, izin, intent, alarm, HWND, input, registrasi shell
  |
  +-- orata-ui.exe        (GPUI, hidup hanya saat dibuka)
  +-- orata-installd.exe  (AppContainer, parsing APK)
  +-- orata-adbd.exe      (hak rendah, hanya saat USB debugging aktif)
  +-- orata-push.exe      (AppContainer, koneksi FCM, hanya saat ada aplikasi terdaftar push)
  +-- orata-runtime.exe   (AppContainer app A: VM + framework + Skia)
  +-- orata-runtime.exe   (AppContainer app B)
```

### Workspace

| Crate | Tanggung jawab |
| --- | --- |
| `orata-dex` | Parser dan validator DEX, tanpa akses OS |
| `orata-apk` | ZIP, binary XML, manifest, verifikasi signature v1 sampai v3 |
| `orata-vm` | Class linker, heap, GC, interpreter, exception, thread, registry native method |
| `orata-jit` | DEX ke Cranelift IR (mulai Fase 5) |
| `orata-runtime` | Proses aplikasi: native method framework, Skia, resource |
| `orata-ipc` | Skema pesan, framing, batas ukuran, versi protokol |
| `orata-sandbox` | AppContainer, job object, pembuatan proses |
| `orata-broker` | Package, activity, permission, dan alarm manager |
| `orata-window` | HWND, DirectComposition, input, IME |
| `orata-shell` | Shortcut, AppUserModelID, uninstall, toast, Jump List, deep link |
| `orata-installd` | Worker instalasi di sandbox |
| `orata-ui` | Konfirmasi install, dialog izin, dan settings tepercaya (izin, mode ukuran, data aplikasi, USB debugging) |
| orata-adbd | Protokol adb, otorisasi kunci, shell, dan jembatan JDWP. Hidup hanya saat USB debugging aktif |
| `orata-push` | Koneksi FCM ke server Google dan penerusan pesan ke broker (mulai Fase 4) |

Folder lain: `java/` untuk proxy service dan kelas framework pengganti, `tools/` untuk pembuat system image, `tests/apps/` untuk aplikasi uji, dan `docs/adr/`.

### Keputusan teknis

- **Thread:** satu thread OS untuk setiap thread Java, dengan satu lock VM yang dilepas saat blocking. Eksekusi paralel ditinjau lagi setelah Fase 5.
- **GC:** mark-sweep, tidak memindahkan objek, stop-the-world. Setiap frame interpreter menyimpan peta referensi terpisah, sehingga root-nya presisi.
- **Service sistem:** state tinggal di broker (Rust). Proses aplikasi berisi proxy Java yang mengimplementasikan interface AIDL dan meneruskannya lewat IPC.
- **Window:** broker memiliki HWND. Aplikasi menggambar ke swapchain DXGI, dan hanya handle-nya yang dikirim ke broker.
- **Library pihak ketiga:** Cranelift, Skia, dan ANGLE berada di balik trait milik sendiri, supaya bisa diganti.
- **GPUI:** hanya dipakai di `orata-ui`. Tipenya tidak boleh muncul di `orata-ipc`.
- **Aplikasi bawaan:** Settings dan DocumentsUI dari LineageOS berjalan seperti aplikasi lain, di AppContainer sendiri. Keduanya dikenali dari system image, bukan dari package name. Halaman yang menyangkut keamanan, seperti izin dan USB debugging, tetap milik `orata-ui`, dan Settings hanya membukanya.
- **GMS:** API Google Play Services disediakan microG (GmsCore) yang dibangun dari source sebagai komponen sistem, dengan package name `com.google.android.gms` dan hanya modul yang dibutuhkan. Ia berjalan di AppContainer sendiri dan hidup hanya saat dipanggil. Komponen asli Google tidak pernah disertakan.
- **Mode Google Play (Fase 6, opsional):** pengguna bisa mengganti microG dengan GMS asli dan Play Store dari NikGapps Core. OrataPlay mengunduh, memeriksa, dan memasangnya. Hanya satu yang aktif, karena package name-nya sama. Di mode ini GMS memegang koneksi push sendiri, dan `orata-push` tidak berjalan.
- **Push:** koneksi FCM yang harus terus hidup dipegang `orata-push`, proses Rust kecil, bukan microG. Dengan begitu VM dan framework tidak perlu menyala hanya untuk menunggu pesan. Pesan diteruskan ke broker, lalu broker membangunkan aplikasi tujuan.
- **Storage bersama:** aplikasi melihat `/storage/emulated/0` (alias `/sdcard`) berisi `Documents`, `Download`, `Music`, `Movies`, `Pictures`, dan `DCIM`, seperti di perangkat Android. Isinya disimpan di subfolder `OrataPlay` di dalam folder Windows yang sepadan, dan sisanya di `%USERPROFILE%\OrataPlay\`, sesuai tabel di Lokasi data.

* **Deteksi adb:** memakai jalur yang sama dengan emulator, bukan driver USB. `orata-adbd` mengambil pasangan port bebas pertama antara 5554 dan 5585: genap untuk konsol, ganjil untuk adb. adb server memindai port ganjil di rentang itu, jadi perangkat muncul sebagai `emulator-5554` ([dokumentasi adb](https://developer.android.com/tools/adb)). Nama model di `getprop` tetap OrataPlay.

### IPC

- Broker membuat pipe, lalu mewariskan handle-nya saat membuat proses anak. Identitas pengirim ditentukan oleh handle, bukan oleh isi pesan.
- Pesan memakai `postcard` dengan prefiks panjang, versi protokol, dan batas 1 MiB. Data besar lewat shared memory atau handle file.
- Aplikasi tidak pernah mengirim path host. Broker membuka file, lalu menduplikasi handle-nya ke proses aplikasi.

### Lokasi data

```
%LOCALAPPDATA%\OrataPlay\
  image\            system image, read-only bagi aplikasi
  apps\<package>\   code\ (read-only) dan data\ (hanya SID aplikasi itu)
  state\            database broker, tidak terbaca aplikasi
  logs\
```

Storage bersama Android disimpan di folder pengguna Windows, supaya pengguna bisa membukanya dari Explorer:

| Di Android | Di Windows |
| --- | --- |
| `Documents` | `Documents\OrataPlay` |
| `Download` | `Downloads\OrataPlay` |
| `Music` | `Music\OrataPlay` |
| `Movies` | `Videos\OrataPlay` |
| `Pictures` | `Pictures\OrataPlay` |
| Selain itu, seperti `DCIM`, `Android`, dan folder buatan aplikasi | `%USERPROFILE%\OrataPlay\`, misalnya `%USERPROFILE%\OrataPlay\DCIM` |

Lokasi folder Windows ditanyakan ke sistem (Known Folders), karena pengguna bisa memindahkannya ke drive lain atau OneDrive.

Nama profil AppContainer adalah hash dari package name, karena panjangnya dibatasi 64 karakter.

## 4. Requirement

### Fungsional

| ID | Requirement | Fase |
| --- | --- | --- |
| FR-01 | Klik dua kali `.apk` membuka konfirmasi install berisi nama, ikon, package name, penanda tangan, dan izin | 3 |
| FR-02 | Aplikasi terpasang muncul di Start Menu dengan ikon dari APK dan tanda kecil “Android” | 3 |
| FR-03 | Aplikasi bisa dihapus dari Settings > Apps > Installed apps, dengan pilihan menyimpan data | 3 |
| FR-04 | Update mempertahankan data, dan ditolak kalau penanda tangannya berbeda | 3 |
| FR-05 | Tiap task Android punya satu HWND dan AppUserModelID sendiri, serta mendukung Snap | 4 |
| FR-06 | Minimal tiga aplikasi aktif bersamaan dan bisa saling mengirim intent | 4 |
| FR-07 | Notifikasi muncul sebagai toast, dan klik membuka activity yang benar | 4 |
| FR-08 | Alarm menyala saat aplikasinya tertutup, lewat Task Scheduler | 4 |
| FR-09 | App shortcuts muncul sebagai Jump List | 4 |
| FR-10 | Deep link dengan skema khusus membuka aplikasi yang mendaftarkannya | 4 |
| FR-11 | Input teks mendukung IME Windows, termasuk Jepang dan Mandarin | 4 |
| FR-12 | Mode ukuran tetap ala ponsel bisa dipilih per aplikasi | 4 |
| FR-13 | Tombol Back di title bar dan `Esc`. Intent HOME me-minimize window | 3 |
| FR-14 | Izin runtime ditanyakan per aplikasi dan bisa dicabut dari settings | 4 |
| FR-15 | Kamera, mikrofon, dan lokasi diteruskan dari Windows | 6 |
| FR-16 | Saat USB debugging aktif, OrataPlay muncul otomatis di adb devices dan Android Studio sebagai emulator-\<port>, tanpa adb connect. Install, logcat, dan shell dasar berfungsi | 3 |
| FR-17 | push, pull, forward, reverse, run-as, am instrument, dan screencap berfungsi | 4 |
| FR-18 | Tombol Run dan Debug di Android Studio berfungsi: breakpoint, step, dan inspeksi variabel lewat JDWP | 4 |
| FR-19 | Aplikasi bisa menyimpan dan membuka file di folder standar Android: `Documents`, `Download`, `Music`, `Movies` (video), `Pictures`, dan `DCIM`. Isinya terlihat di Explorer, di subfolder `OrataPlay` pada folder Windows yang sepadan, atau di `%USERPROFILE%\OrataPlay\` untuk folder tanpa padanan. File tetap ada setelah aplikasinya dihapus | 3 |
| FR-20 | File di storage bersama muncul di MediaStore dan Storage Access Framework, dengan aturan scoped storage Android | 4 |
| FR-21 | File manager bawaan dari LineageOS (DocumentsUI) ada di Start Menu. Pengguna bisa melihat, membuka, menyalin, memindah, mengganti nama, membagikan, dan menghapus file di storage bersama | 4 |
| FR-22 | Settings bawaan dari LineageOS ada di Start Menu. Minimal halaman aplikasi, penyimpanan, tampilan, bahasa, dan tentang berfungsi. Menu tanpa dukungan di OrataPlay disembunyikan | 4 |
| FR-23 | Aplikasi dengan Firebase Cloud Messaging mendapat token dan menerima push, baik saat terbuka maupun tertutup. Notifikasinya muncul sebagai toast (FR-07). Push bisa dimatikan per aplikasi atau seluruhnya | 4 |
| FR-24 | Aplikasi yang memeriksa keberadaan Google Play Services menemukan microG. API GMS yang tidak didukung dijawab dengan kode error resmi dan dicatat, sehingga aplikasi bisa memakai jalur cadangannya | 4 |
| FR-25 | Aplikasi Android bisa meminta pemasangan aplikasi lain lewat `PackageInstaller`, misalnya klien F-Droid. Pengguna harus mengizinkan aplikasi itu lebih dulu, dan setiap pemasangan dikonfirmasi di `orata-ui` | 4 |
| FR-26 | Google Play bisa dipasang dari dalam OrataPlay tanpa membuka browser atau memilih file: satu tombol, satu persetujuan, lalu unduhan, pemeriksaan, dan pemasangan berjalan otomatis dengan progres. Bisa dibatalkan, dilanjutkan, dan dihapus untuk kembali ke microG | 6 |
| FR-27 | Pengguna bisa memetakan tombol keyboard dan mouse ke sentuhan dan geser, disimpan per aplikasi. Satu tombol menghasilkan satu aksi: tanpa makro, autoclicker, atau otomasi | 7 |
| FR-28 | Gamepad yang dikenali Windows muncul di aplikasi sebagai gamepad Android, dengan tombol, stik analog, trigger, dan getar. Game yang hanya mendukung sentuhan bisa memakai pemetaan FR-27 | 7 |
| FR-29 | Aplikasi bisa merender dengan OpenGL ES dan Vulkan memakai GPU komputer, dengan jalur mundur yang jelas kalau GPU tidak mendukung | 7 |

### Keamanan

| ID | Requirement |
| --- | --- |
| SEC-01 | Setiap aplikasi berjalan di AppContainer sendiri, dalam job object yang mati bersama broker |
| SEC-02 | Aplikasi tidak bisa membaca folder pengguna, data aplikasi lain, atau folder `state`. Satu-satunya pengecualian adalah folder storage bersama di tabel Lokasi data, yang mengikuti SEC-12 |
| SEC-03 | Akses internet hanya diberikan kalau manifest meminta izin `INTERNET`. Loopback ke host ditolak |
| SEC-04 | Keputusan izin dibuat dan disimpan di broker. UI hanya menampilkan pertanyaan |
| SEC-05 | Broker tidak pernah mem-parsing APK, DEX, gambar, atau font |
| SEC-06 | Command line shortcut hanya berisi package name yang lolos validasi format |
| SEC-07 | Deep link menolak skema sistem (`http`, `https`, `file`, `ms-*`, dan sejenisnya) dan skema yang sudah dimiliki program lain |
| SEC-08 | Ekstraksi APK menolak path traversal, entri duplikat, dan arsip yang mengembang melewati batas |
| SEC-09 | Halaman kode JIT tidak pernah writable dan executable pada alamat yang sama |
| SEC-10 | USB debugging mati secara default dan hanya mendengarkan di 127.0.0.1. Setiap kunci RSA komputer baru harus disetujui lewat dialog yang menampilkan fingerprint, dan bisa dicabut dari settings |
| SEC-11 | orata-adbd berjalan dengan hak rendah dan meminta semua aksi ke broker. Tidak ada root. run-as, JDWP, input, dan uiautomator hanya berlaku untuk aplikasi debuggable |
| SEC-12 | Tidak ada AppContainer yang punya akses langsung ke folder storage bersama. Broker membuka file setelah memeriksa pemilik dan izinnya, dan tidak pernah keluar dari folder itu. File buatan aplikasi diberi Mark of the Web. Tanpa izin, aplikasi hanya melihat file buatannya sendiri dan yang dipilih pengguna |
| SEC-13 | Izin khusus sistem hanya diberikan kepada aplikasi dari system image yang hash-nya cocok, dan komponen Google yang lolos SEC-16. APK dari luar tidak bisa mengganti atau menyamar sebagai aplikasi bawaan. Aplikasi bawaan tidak bisa mengubah izin aplikasi lain atau USB debugging tanpa persetujuan di `orata-ui` |
| SEC-14 | Package name `com.google.android.gms` hanya boleh dipakai microG dari image yang hash-nya cocok, atau GMS asli yang lolos SEC-16. OrataPlay tidak pernah memalsukan atau mengubah jawaban Play Integrity dan SafetyNet |
| SEC-15 | `orata-push` tidak punya akses ke data aplikasi. Broker hanya menyerahkan pesan ke aplikasi pemilik tokennya, dan isi pesan serta token tidak pernah ditulis ke log. Tanpa aplikasi yang mendaftar push, tidak ada koneksi ke server Google |
| SEC-16 | Paket GApps hanya diunduh lewat HTTPS, dari daftar versi dan SHA-256 yang dikunci di rilis OrataPlay. Setiap APK di dalamnya harus bertanda tangan Google yang sertifikatnya juga dikunci. Zip dibuka di AppContainer, hanya komponen dalam daftar yang diambil, dan skripnya tidak pernah dijalankan. Komponen Google tetap berjalan di AppContainer dengan izin yang didaftar satu per satu |

### Performa

Angka ini target awal. Ukur di akhir tiap fase, catat spesifikasi mesinnya, lalu revisi bila perlu.

| ID | Metrik | Target |
| --- | --- | --- |
| PERF-01 | Private memory broker saat idle | ≤ 20 MB |
| PERF-02 | Private memory aplikasi sederhana | ≤ 150 MB |
| PERF-03 | Klik shortcut sampai frame pertama, cold start | ≤ 3 detik (Fase 4), ≤ 1,5 detik (Fase 5) |
| PERF-04 | Scroll list di aplikasi Compose | 95% frame ≤ 16,7 ms (Fase 5) |
| PERF-05 | CPU saat aplikasi diam di layar | < 1% |
| PERF-06 | Proses yang tersisa saat tidak ada aplikasi terbuka dan USB debugging mati | 0, atau hanya broker dan `orata-push` saat push latar belakang aktif. Di mode Google Play, GMS boleh tetap hidup dan memorinya dilaporkan terpisah |
| PERF-07 | Private memory `orata-push` saat idle | ≤ 15 MB |

## 5. Fase implementasi

Ada tujuh fase. Fase 2 adalah titik keputusan: kalau framework Android tidak bisa menampilkan satu Activity dengan usaha yang wajar, proyek dievaluasi ulang sebelum masuk ke JIT dan ARM64.

### Fase 0: DEX VM minimal

**Tujuan:** file `.dex` hasil compile Kotlin berjalan di Windows.

- [x] **P0-01** Workspace, CI `windows-latest`, `cargo-deny`, versi toolchain terkunci, dan kerangka ADR.
- [x] **P0-02** `orata-dex`: header, string, type, proto, field, method, class data, dan code item. Checksum serta semua offset divalidasi.
- [x] **P0-03** Decoder semua opcode Dalvik untuk DEX versi 035 sampai 041, termasuk format container v41, plus disassembler untuk debug.
- [x] **P0-04** Class linker: loading, superclass, interface, vtable, static initializer, dan class loader bertingkat.
- [x] **P0-05** Heap dan GC, termasuk weak reference dan string intern.
- [x] **P0-06** Interpreter: aritmetika, array, field, invoke, `switch`, exception, dan monitor.
- [x] **P0-07** `invoke-polymorphic` dan `invoke-custom`, atau ADR yang menunda keduanya dengan alasan.
- [x] **P0-08** Core library mini di `java/bootstrap`, hanya untuk tes, dan CLI `orata-vm run <file.dex> <Class>`.

**Acceptance criteria:**

1. Minimal 40 program uji Kotlin/Java menghasilkan stdout yang sama dengan JVM. Cakupannya: generics, lambda, exception bertingkat, string, koleksi, dan dua thread dengan `synchronized`.
2. Fuzzing parser DEX selama 30 menit tanpa panic atau hang.
3. Tes GC yang mengalokasikan 1 GB objek sementara selesai dengan heap dibatasi 64 MB.

### Fase 1: Broker dan sandbox

**Tujuan:** VM dari Fase 0 berjalan di proses terisolasi yang dikendalikan broker.

- [x] **P1-01** `orata-ipc`: framing, versi protokol, batas ukuran, timeout, dan fuzzing decoder.
- [x] **P1-02** `orata-sandbox`: profil AppContainer per aplikasi, ACL folder, job object, dan pewarisan handle yang eksplisit.
- [x] **P1-03** `orata-broker`: satu instance per user, siklus hidup proses anak, dan deteksi crash.
- [x] **P1-04** Akses file lewat broker dengan duplikasi handle.
- [x] **P1-05** Program uji penyerang yang mencoba keluar dari sandbox.
- [x] **P1-06** Spike: buat halaman kode JIT dengan mapping ganda di dalam AppContainer, lalu tulis hasilnya sebagai ADR.

**Acceptance criteria:**

1. Program penyerang gagal membaca `Documents` milik Windows, data aplikasi lain, dan folder `state`. Ia juga gagal menghubungi port loopback host.
2. Dua proses aplikasi berjalan bersamaan dan bertukar pesan lewat broker.
3. Mematikan broker mengakhiri semua proses anak. Aplikasi yang crash tidak menjatuhkan broker.

### Fase 2: Framework LineageOS dan Activity pertama

**Tujuan:** satu APK buatan sendiri menampilkan `TextView` dan tombol yang bisa diklik.

- [ ] **P2-01** `tools/`: bangun system image Android 17 dari source LineageOS 24.0 di Linux, dengan target lineage\_sdk\_phone\_x86\_64. Simpan manifest dengan semua revisi terkunci (repo manifest -r). Ambil hanya framework, core library, ICU, resource, font, `ExternalStorageProvider`, serta aplikasi Settings dan DocumentsUI. Aplikasi lain serta nama dan logo LineageOS tidak ikut, kecuali di teks legal dan kredit untuk LineageOS. Catat kebutuhan disk dan semua lisensi.
- [x] **P2-02** Alat inventaris: daftar native method yang dideklarasikan framework, ditandai mana yang dipanggil saat boot.
- [ ] **P2-03** Ganti core library mini dengan `core-oj`, `core-libart`, dan ICU dari image P2-01.
- [ ] **P2-04** Native method inti: `Runtime`, `Thread`, `Unsafe`, `Libcore.os`, reflection, dan `SystemProperties`.
- [ ] **P2-05** `Looper`, `MessageQueue`, `Choreographer`, dan `Parcel`.
- [ ] **P2-06** `AssetManager` dan resource: `resources.arsc`, binary XML, theme, density, dan locale.
- [ ] **P2-07** Proxy service minimum: activity, package, window, display, dan input.
- [ ] **P2-08** `Canvas`, `Paint`, `Bitmap`, dan text layout di atas Skia CPU.
- [ ] **P2-09** Satu window Win32 dengan mouse, keyboard, dan Per-Monitor DPI v2.

**Acceptance criteria:**

1. APK uji dengan `minSdk 24` menampilkan teks, gambar, dan tombol. Klik mengubah teks.
2. Resize memicu configuration change, dan state tersimpan lewat `onSaveInstanceState`.
3. Hasil render dibandingkan dengan screenshot Android Emulator API 37, dan perbedaannya didokumentasikan.
4. Laporan gate memuat jumlah native method dan service yang sudah serta belum ada, memori, waktu start, dan rekomendasi lanjut atau berhenti.

### Fase 3: Install dan aplikasi nyata

**Tujuan:** pengguna memasang aplikasi Java/Kotlin murni lewat klik dua kali, lalu membukanya dari Start Menu.

- [ ] **P3-01** `orata-apk` dan `orata-installd`: parsing, verifikasi signature, split APK, dan ekstraksi aman.
- [ ] **P3-02** Package manager di broker: install, update, hapus, dan query intent.
- [ ] **P3-03** `orata-ui` dengan GPUI: konfirmasi install.
- [ ] **P3-04** `orata-shell`: asosiasi `.apk`, shortcut, AppUserModelID, ikon, dan entri uninstall. Semuanya per user, tanpa admin.
- [ ] **P3-05** SQLite, SharedPreferences, file, dan file picker Windows.
- [ ] **P3-06** Jaringan: socket, DNS, TLS, dan `HttpURLConnection`.
- [ ] **P3-07** Siklus hidup Activity lengkap, back stack, Dialog, PopupWindow, Fragment, dan RecyclerView.
- [ ] **P3-08** Skrip yang menyaring aplikasi F-Droid tanpa library native dan mencatat hasil ujinya.
- [ ] **P3-09** `orata-adbd`: transport adb di loopback, otorisasi RSA dengan dialog persetujuan, toggle USB debugging di settings, dan pemilihan port otomatis saat Android Emulator lain sedang berjalan.
- [ ] **P3-10** Layanan adb dasar: `install`, `uninstall`, `logcat`, `getprop`, serta `shell` dengan `am`, `pm`, dan `cmd package`. Uji apakah Android Studio butuh konsol emulator di port genap, lalu sediakan hanya perintah yang dipakainya.
- [ ] **P3-11** Storage bersama: folder standar Android di `/storage/emulated/0`, `Environment`, `getExternalFilesDir`, dan pencatatan pemilik file di broker.

**Acceptance criteria:**

1. Dari 20 aplikasi F-Droid tanpa library native, minimal 5 bisa dipakai untuk fungsi utamanya. Semua kegagalan punya penyebab tercatat.
2. Install, update, dan uninstall tidak meninggalkan shortcut, registry, atau file yatim. File di folder standar storage bersama sengaja dipertahankan, sedangkan `Android/data/<package>` dihapus.
3. APK yang rusak, bertanda tangan salah, atau berisi path traversal ditolak dengan pesan jelas.
4. FR-01 sampai FR-04, FR-13, FR-16, dan FR-19 lolos.
5. Dengan USB debugging aktif, OrataPlay muncul di `adb devices` tanpa `adb connect`, baik adb server dinyalakan sebelum maupun sesudahnya. Kunci yang belum disetujui berstatus `unauthorized`.
6. Tombol Run di Android Studio memasang dan membuka aplikasi uji, dan Logcat menampilkan log-nya.
7. Aplikasi uji menulis ke `Documents`, `Download`, `Music`, dan `Movies`, lalu membacanya lagi setelah dibuka ulang. File itu terlihat di subfolder `OrataPlay` pada folder Windows yang sepadan. Aplikasi kedua tanpa izin tidak bisa melihatnya.

### Fase 4: Multi-app dan integrasi Windows

**Tujuan:** aplikasi Android sulit dibedakan dari aplikasi Windows dalam pemakaian sehari-hari.

- [ ] **P4-01** DirectComposition dengan swapchain lintas proses, satu HWND per task.
- [ ] **P4-02** Intent antar aplikasi, share, content provider, dan URI permission lewat broker.
- [ ] **P4-03** Service background, broadcast, AlarmManager, dan JobScheduler dengan Task Scheduler.
- [ ] **P4-04** Toast dan aktivasinya, Jump List, dan deep link.
- [ ] **P4-05** Text Services Framework ke `InputConnection`.
- [ ] **P4-06** Multitouch, touchpad, clipboard, serta drag and drop.
- [ ] **P4-07** Dialog izin runtime dan halaman settings.
- [ ] **P4-08** Mode ukuran tetap per aplikasi, dan pemulihan window setelah crash.
- [ ] **P4-09** adb lanjutan: `push`, `pull`, `forward`, `reverse`, `run-as`, `screencap`, dan `am instrument`. `reverse` diteruskan lewat broker, sehingga SEC-03 tetap berlaku.
- [ ] **P4-10** JDWP di `orata-vm`: breakpoint, step, thread, variabel, dan exception. Apply Changes tidak termasuk.
- [ ] **P4-11** MediaStore dan penyedia dokumen untuk storage bersama, dengan izin `READ_MEDIA_*` dan akses semua file.
- [ ] **P4-12** File manager bawaan: DocumentsUI dari system image, terdaftar sebagai aplikasi sistem dan muncul di Start Menu.
- [ ] **P4-13** Settings bawaan: aplikasi Settings dari system image, dengan menu yang disesuaikan dengan kemampuan OrataPlay.
- [ ] **P4-14** Kompatibilitas GMS: microG dari source sebagai komponen sistem, berisi modul dasar dan cloud messaging, dengan error resmi untuk API lain.
- [ ] **P4-15** Push FCM: pendaftaran token, `orata-push`, membangunkan aplikasi yang tertutup, dan pengaturan push.
- [ ] **P4-16** `PackageInstaller` untuk aplikasi yang memasang aplikasi lain, dengan konfirmasi di `orata-ui`.

**Acceptance criteria:**

1. Tiga aplikasi aktif bersamaan selama satu jam tanpa crash atau kenaikan memori yang terus-menerus.
2. Alarm menyala saat tidak ada proses OrataPlay yang berjalan.
3. Mengetik bahasa Jepang dan Mandarin bekerja di `EditText`, termasuk posisi jendela kandidat.
4. FR-05 sampai FR-12, FR-14, FR-17, FR-18, FR-20 sampai FR-24, serta PERF-01, 02, 03, 05, 06, dan 07 diukur dan dilaporkan.
5. Sesi debug Android Studio berhenti di breakpoint Kotlin dan menampilkan nilai variabel. Tes instrumentasi aplikasi uji berjalan dari Gradle.
6. File yang dibuat aplikasi uji muncul di file manager bawaan, bisa dipindah ke folder lain, dan bisa dibuka di aplikasi lain. Mengganti tema dan bahasa di Settings bawaan langsung berlaku di aplikasi yang terbuka.
7. APK uji yang memakai package name Settings atau DocumentsUI ditolak saat dipasang.
8. Aplikasi uji dengan Firebase SDK resmi mendapat token, lalu menerima pesan `notification` dan `data` yang dikirim dari proyek Firebase uji, saat aplikasinya terbuka dan saat tertutup. Klik toast membuka activity yang benar.
9. APK uji dengan package name `com.google.android.gms` ditolak. Aplikasi lain tidak bisa menerima pesan milik aplikasi uji.
10. Klien F-Droid memasang dan memperbarui satu aplikasi lewat `PackageInstaller`. Pemasangan tanpa konfirmasi pengguna ditolak.

### Fase 5: JIT dan library x86\_64

**Tujuan:** aplikasi Jetpack Compose berjalan mulus.

- [ ] **P5-01** Profiling interpreter dan penghitung method panas.
- [ ] **P5-02** DEX ke Cranelift IR dengan stack map untuk GC dan deoptimisasi ke interpreter.
- [ ] **P5-03** Inline cache dan inlining method kecil, dipandu hasil profiling.
- [ ] **P5-04** Cache kode di disk, terikat pada hash DEX, versi OrataPlay, dan fitur CPU.
- [ ] **P5-05** Spike library x86\_64: loader ELF, TLS berbasis register FS, ABI System V, dan pengganti libc. Hasilnya berupa ADR lanjut atau batal.
- [ ] **P5-06** JNI lengkap dan pustaka NDK dasar, kalau spike berhasil.
- [ ] **P5-07** Render GPU untuk Skia.

**Acceptance criteria:**

1. Semua program uji Fase 0 memberi hasil sama di interpreter dan JIT. Tes diferensial acak berjalan satu jam tanpa perbedaan.
2. Aplikasi uji Compose memenuhi PERF-03 dan PERF-04.
3. SEC-09 dibuktikan dengan tes yang memeriksa proteksi halaman memori.
4. Program penyerang Fase 1 tetap gagal ketika dijalankan sebagai kode native x86\_64.
5. Breakpoint tetap bekerja pada method yang sudah dikompilasi JIT, lewat deoptimisasi ke interpreter.

### Fase 6: ARM64, grafis, dan media

**Tujuan:** aplikasi yang hanya punya library arm64 berjalan, termasuk sebagian game.

- [ ] **P6-01** Evaluasi Berberis dan Digitalis: lisensi, kelayakan porting ke Windows, dan performa. Hasilnya ADR pakai atau tulis sendiri.
- [ ] **P6-02** Translator ARM64 sesuai ADR.
- [ ] **P6-03** OpenGL ES lewat ANGLE. Uji di GPU Intel, AMD, dan NVIDIA.
- [ ] **P6-04** Media Foundation untuk `MediaCodec` dan `MediaPlayer`, dan audio lewat WASAPI.
- [ ] **P6-05** WebView lewat WebView2, dengan profil terpisah per aplikasi.
- [ ] **P6-06** Kamera, mikrofon, dan lokasi lewat broker.
- [ ] **P6-07** Installer bertanda tangan dan update yang diverifikasi.
- [ ] **P6-08** Spike GMS asli dan Play Store dari NikGapps Core: boot, login, dan memasang satu aplikasi. Hasilnya ADR lanjut atau batal.
- [ ] **P6-09** Setup Google Play dari dalam OrataPlay, kalau spike berhasil: unduh, periksa, pasang, perbarui, dan kembali ke microG.

**Acceptance criteria:**

1. Dari 100 aplikasi F-Droid yang dipilih acak, hasilnya dipublikasikan per aplikasi dengan kategori berfungsi, terbatas, atau gagal.
2. Satu aplikasi Flutter, satu React Native, dan satu game 2D arm64 bisa dipakai.
3. Semua requirement FR, SEC, dan PERF punya status lolos atau alasan tertulis.
4. Kalau P6-08 lanjut: dari instalasi baru, pengguna memasang Google Play lewat satu tombol, login, lalu memasang satu aplikasi gratis yang muncul di Start Menu. Paket dengan hash atau tanda tangan salah ditolak, dan microG tetap berfungsi.

### Fase 7: Gaming

**Tujuan:** game bisa dimainkan dengan keyboard, mouse, atau gamepad, dan game 3D merender lewat GPU.

- [ ] **P7-01** Pemetaan keyboard dan mouse ke sentuhan: editor tata letak per aplikasi, dan mouse sebagai pandangan kamera.
- [ ] **P7-02** Gamepad: XInput atau GameInput menjadi `MotionEvent` dan `KeyEvent`, lebih dari satu pengontrol, dan getar.
- [ ] **P7-03** Vulkan lewat driver Vulkan milik Windows, termasuk `SurfaceView`.
- [ ] **P7-04** OpenGL ES untuk game 3D: lanjutan P6-03, dengan pengukuran frame time dan pemilihan backend.

**Acceptance criteria:**

1. Satu game sentuhan dimainkan penuh dengan pemetaan keyboard dan mouse, dan pemetaannya bertahan setelah aplikasi dibuka lagi.
2. Satu game dimainkan dengan gamepad, termasuk stik analog dan getar.
3. Satu aplikasi Vulkan dan satu game 3D OpenGL ES berjalan di GPU Intel, AMD, dan NVIDIA, dengan frame time yang dilaporkan.
4. Sandbox tidak dilonggarkan untuk akses GPU atau pengontrol.

## 6. Risiko dan keputusan terbuka

| Risiko | Dampak | Mitigasi |
| --- | --- | --- |
| Native method dan service framework terlalu banyak | Fase 2 macet | Inventaris di P2-02, kerjakan hanya yang dipanggil, lalu gate |
| Library x86\_64 tidak bisa dijembatani ke Windows | Compose dan banyak aplikasi tertunda | Spike P5-05, lalu majukan translator ARM64 |
| JIT atau GPU tidak berjalan di AppContainer | Sandbox atau performa harus dikorbankan | Uji sejak P1-06, dan tanya sebelum melonggarkan sandbox |
| Aplikasi tidak siap di-resize | Tampilan rusak | Mode ukuran tetap (FR-12) |
| Settings bawaan bergantung pada terlalu banyak service | P4-13 macet | Sembunyikan menu tanpa dukungan, dan kerjakan halaman minimum FR-22 lebih dulu |
| Google mengubah atau memblokir protokol FCM yang dipakai microG | Push berhenti berfungsi | Ikuti rilis microG, dan pisahkan kegagalan push supaya aplikasi tetap berjalan |
| GMS asli tidak berjalan di VM ini, atau Google menolak login | Play Store tidak tersedia | Spike P6-08 sebelum membuat setup. microG dan FR-25 tetap menjadi jalur utama |
| Google atau pemilik hosting mempersoalkan unduhan GApps | Setup Google Play harus dicabut | Fiturnya opsional dan terpisah, tidak ada file Google di rilis kita, dan ditinjau ahli hukum sebelum rilis publik |
| API GPUI berubah | UI perlu ditulis ulang | Kunci versi dan isolasi di `orata-ui` |

### Belum diputuskan

- [ ] Lisensi OrataPlay: open source, komersial, atau keduanya. Putuskan sebelum rilis publik pertama.
- [ ] Pemeriksaan hak merek untuk nama OrataPlay. Hindari logo dan nama yang menyerupai Google Play.
- [ ] Mesin Linux untuk membangun LineageOS 24.0, dibutuhkan mulai P2-01.

## 7. Prompt awal untuk agent

Simpan PRD ini sebagai `docs/PRD.md` di repo, lalu mulai dengan:

```
Baca docs/PRD.md sampai selesai. Kerjakan hanya Fase 0, berurutan dari P0-01.
Patuhi Bagian 2. Sebelum menulis kode, tulis rencana singkat per task dan
ADR untuk layout objek, GC, dan model thread.
Setelah P0-08, jalankan semua acceptance criteria Fase 0, laporkan hasil
aktualnya, lalu berhenti dan tunggu persetujuan.
```
