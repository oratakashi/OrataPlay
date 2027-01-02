---
tags: [rencana]
---

# Plan Implementasi OrataPlay

> [[Home]] · Spesifikasi: [[PRD]] · Hasil tiap task: [[Log Kerja]] · Aturan main: [[Alur Kerja]]

Dibuat 1 Jan 2027 berdasarkan [[PRD]]. PRD menentukan **apa** yang dibangun, dokumen ini menentukan **bagaimana dan dalam urutan apa**. Kalau keduanya bertentangan, PRD yang berlaku.

**Status:** Fase 0 selesai dan disetujui ([[Gate Fase 0]]). Fase 1 selesai dan disetujui ([[Gate Fase 1]]), berikutnya Fase 2.

## Daftar isi

1. [[#1. Cara memakai plan ini|Cara memakai plan ini]]
2. [[#2. Peta fase|Peta fase]]
3. [[#3. Kondisi awal dan persiapan|Kondisi awal dan persiapan]]
4. [[#4. Celah di PRD dan usulan penanganannya|Celah di PRD dan usulan penanganannya]]
5. [[#5. Keputusan yang dibutuhkan dari kamu|Keputusan yang dibutuhkan dari kamu]]
6. [[#6. Fase 0 DEX VM minimal|Fase 0: DEX VM minimal]]
7. [[#7. Fase 1 Broker dan sandbox|Fase 1: Broker dan sandbox]]
8. [[#8. Fase 2 Framework dan Activity pertama|Fase 2: Framework dan Activity pertama]]
9. [[#9. Fase 3 Install dan aplikasi nyata|Fase 3: Install dan aplikasi nyata]]
10. [[#10. Fase 4 Multi-app dan integrasi Windows|Fase 4: Multi-app dan integrasi Windows]]
11. [[#11. Fase 5 JIT dan library x86_64|Fase 5: JIT dan library x86_64]]
12. [[#12. Fase 6 ARM64, grafis, dan media|Fase 6: ARM64, grafis, dan media]]
13. [[#13. Fase 7 Gaming|Fase 7: Gaming]]
14. [[#14. Pelacakan requirement|Pelacakan requirement]]
15. [[#15. Strategi tes|Strategi tes]]
16. [[#16. Risiko teratas|Risiko teratas]]

## 1. Cara memakai plan ini

- ID task (`P0-01` dan seterusnya) sama dengan PRD. Satu task = satu branch atau commit dengan ID di judulnya.
- Setiap fase dipecah menjadi **milestone**, yaitu titik yang bisa didemokan. Fase berakhir di gate: jalankan semua acceptance criteria (AC), laporkan, lalu **berhenti menunggu persetujuan**.
- Ukuran task bersifat relatif, bukan janji waktu: **S** kecil, **M** sedang, **L** besar, **XL** sangat besar dan sebaiknya dipecah lagi saat fasenya dimulai.
- Fase 0 sampai 2 dirinci paling dalam. Fase 3 ke atas bergantung pada hasil gate Fase 2, jadi rinciannya ditinjau ulang di awal tiap fase.

### Selesai untuk setiap task

- [ ] Ada tes yang gagal tanpa perubahan ini.
- [ ] `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, dan `cargo deny check` lolos.
- [ ] Setiap `unsafe` punya `// SAFETY:`. `orata-dex`, `orata-apk`, dan `orata-ipc` tetap `#![forbid(unsafe_code)]`.
- [ ] Input tak tepercaya menghasilkan error bertipe, bukan panic.
- [ ] Method atau service yang belum ada mencatat nama lengkapnya, lalu melempar error.
- [ ] Keputusan arsitektur baru punya ADR di [[ADR]].
- [ ] Catatan sebelum dan sesudah ada di [[Log Kerja]].
- [ ] Checkbox di PRD dan plan ini diperbarui. Hal yang belum dites ditulis apa adanya.

### Berhenti dan tanya

AC tidak bisa dipenuhi tanpa mengubah PRD; butuh hak admin, driver kernel, atau kapabilitas AppContainer baru; dependensi GPL, AGPL, LGPL, atau nonkomersial (selain `core-oj`). Source TinyDroid tidak boleh dibuka sama sekali.

## 2. Peta fase

```
Fase 0          Fase 1           Fase 2              Fase 3            Fase 4          Fase 5          Fase 6          Fase 7
DEX VM   ---->  Broker +  ---->  Framework +  ---->  Install +  ---->  Multi-app ----> JIT +    ---->  ARM64 +   ----> Gaming
                sandbox          1 Activity          app nyata         + Windows       x86_64          media
                                     |
                                     v
                             GATE: lanjut / stop
```

| Fase | Task | Hasil yang bisa dilihat | Risiko |
| --- | --- | --- | --- |
| 0 | 8 | `orata-vm run hello.dex Main` mencetak output yang sama dengan JVM | Sedang |
| 1 | 6 | Dua proses terisolasi bertukar pesan, program penyerang gagal | Sedang |
| 2 | 9 | APK uji menampilkan teks dan tombol di window Win32 | **Sangat tinggi** |
| 3 | 11 | Klik dua kali `.apk`, lalu aplikasinya dibuka dari Start Menu | Tinggi |
| 4 | 16 | Tiga aplikasi bersamaan, toast, alarm, push FCM, debug dari Android Studio, file manager dan Settings bawaan | Tinggi |
| 5 | 7 | Aplikasi Compose mulus | **Sangat tinggi** |
| 6 | 9 | Flutter, React Native, dan game 2D arm64 berjalan, serta Google Play kalau spike berhasil | **Sangat tinggi** |
| 7 | 4 | Game dimainkan dengan keyboard atau gamepad, dan game 3D merender lewat OpenGL ES atau Vulkan | **Sangat tinggi** |

### Siapa yang terlayani di tiap fase

Pengguna sasaran ditetapkan di [[PRD#Pengguna sasaran|PRD]]. Urutan fase tidak berubah karenanya.

| Fase | Pengguna sasaran yang mulai terlayani |
| --- | --- |
| 0 sampai 2 | Belum ada; fondasi dan pembuktian |
| 3 | Developer Android native, dan pengguna kasual untuk aplikasi tanpa kode native |
| 4 | Pengguna kasual: banyak aplikasi, notifikasi, dan integrasi Windows |
| 5 | Developer hybrid dengan build x86\_64, dan aplikasi Compose |
| 6 | APK arm64: developer hybrid, pengguna kasual, dan gamer (game 2D lebih dulu) |
| 7 | Gamer: keymapping, gamepad, dan game 3D |

Jalur kritisnya: `P0-04 → P0-06 → P2-03 → P2-04 → P2-07/P2-08 → gate Fase 2`. Hal lain di luar jalur ini tidak mempercepat jawaban atas pertanyaan terbesar proyek: apakah framework Android bisa hidup di atas VM ini.

**Persiapan yang boleh berjalan lebih awal:** mesin build LineageOS (P2-01). Sync dan build pertamanya lama, sedangkan P2-02 dan P2-03 tertahan tanpanya.

## 3. Kondisi awal dan persiapan

Hasil pemeriksaan mesin pada 1 Jan 2027:

| Item | Kondisi | Tindakan |
| --- | --- | --- |
| Mesin | i7-12700F, 20 thread, RAM 32 GB, Windows 11 Pro | Catat sebagai mesin acuan PERF |
| Disk kosong | C: 57 GB, D: 1.057 GB | Semua data besar di D: |
| Filesystem D: | exFAT, tanpa ACL dan kepemilikan file | Lihat C15. Git perlu `safe.directory` untuk folder ini |
| Repo | Dibuat di P0-01 | Privat, `oratakashi/OrataPlay` |
| Rust | 1.99.1 `x86_64-pc-windows-msvc` | Dikunci lewat `rust-toolchain.toml` |
| Linker | VS Build Tools 2022 terpasang | Pastikan workload C++ dan Windows SDK ada lewat build pertama |
| `cargo-deny` | Dipasang di P0-01, versi 0.22.3 | - |
| `cargo-fuzz` | Dipasang di P0-02, versi 0.13.2, dengan Rust nightly | Lihat [[Fuzzing]] |
| JDK | Temurin 21 di `D:\Android\jdk-21`, tidak ada di PATH | Dipakai untuk membuat fixture |
| Android SDK | `D:\Android\sdk`: build-tools 36.0.0 dan 37.0.0 (`d8`, `dexdump`), platform 37, emulator, lisensi sudah diterima | System image yang ada hanya API 29. Image API 37 dibutuhkan di P2 |
| `kotlinc` | 2.5.0 di `D:\Android\kotlinc-2.5.0`, tidak ada di PATH | Dipakai untuk membuat fixture |
| `adb` | Ada | Dipakai mulai Fase 3 |
| WSL | Ubuntu 24.04 (WSL2) sudah berjalan, VHDX-nya di D: | Kandidat mesin build P2-01 |
| Android Studio dan Emulator API 37 | Belum diperiksa | Emulator untuk P2 (AC 3), Studio untuk P3-10 |

### Mesin build LineageOS

Dokumentasi AOSP menyarankan sekitar 400 GB disk dan RAM 64 GB. Mesin ini cukup untuk disk, tetapi RAM-nya separuh dari saran. Pilihannya:

1. **WSL2 di mesin ini.** Gratis. Simpan VHDX di D: (lokasi bawaannya C:, yang tidak cukup). Ubuntu yang ada sudah memakai cara ini, jadi exFAT bukan hambatan. Simpan source di ext4 dan bukan `/mnt/d`, tambah swap, dan batasi paralelisme. Kita hanya butuh sebagian modul, jadi build penuh mungkin bisa dihindari.
2. **Server Linux sewaan.** RAM cukup, tetapi berbiaya.

Usulan: coba WSL2 dulu, pindah ke server kalau gagal karena memori.

## 4. Celah di PRD dan usulan penanganannya

Hal-hal ini akan menghambat kalau baru ditemukan di tengah jalan. Kolom terakhir adalah asumsi plan ini sampai kamu memutuskan lain.

| # | Celah | Usulan |
| --- | --- | --- |
| C1 | Layout `Object`, `Class`, dan `String` dipilih di Fase 0, tetapi `core-oj` di P2-03 mengharapkan field dan perilaku tertentu dari VM | ADR layout objek di Fase 0 ditulis dengan membaca `core-oj`/`core-libart` versi Android 17. Kelas bootstrap meniru field yang sama supaya P2-03 tidak membongkar VM |
| C2 | P0-07 membolehkan `invoke-polymorphic` ditunda, padahal core library modern memakai `VarHandle` di kelas concurrency | Kalau ditunda, dukungan `VarHandle` wajib selesai sebelum P2-03 |
| C3 | P0-04 sampai P0-07 perlu core library untuk tes, padahal itu baru dibuat di P0-08 | `java/bootstrap` mulai dengan beberapa kelas di P0-04 dan tumbuh. P0-08 melengkapinya |
| C4 | Fase 2 harus membuka APK, tetapi `orata-apk` baru ada di P3-01 | Pembaca ZIP dan binary XML di `orata-apk` ditarik ke P2-06. Signature, split, dan batas ekstraksi tetap di P3-01 |
| C5 | Swapchain DXGI lintas proses baru ada di P4-01, tetapi Fase 2 butuh window | Fase 2 dan 3 memakai bitmap di shared memory yang digambar broker. Trait presenter disiapkan supaya P4-01 tinggal mengganti implementasinya |
| C6 | Shortcut dan toast butuh ikon, sedangkan broker dilarang mem-parsing gambar (SEC-05) | `orata-installd` men-decode ikon menjadi RGBA berukuran tetap. Broker memeriksa panjangnya, lalu meng-encode `.ico` sendiri |
| C7 | Izin runtime (FR-14) baru di Fase 4, tetapi aplikasi nyata sudah berjalan di Fase 3 | Di Fase 3 semua izin runtime ditolak dan dicatat |
| C8 | Tombol Run di Android Studio (AC 6 Fase 3) mungkin memakai protokol `sync` untuk push, padahal `push` baru di P4-09 | Uji lebih dulu di awal P3-10. Kalau dipakai, tarik hanya bagian `sync` yang dibutuhkan |
| C9 | Halaman settings baru di P4-07, tetapi toggle USB debugging dibutuhkan di P3-09 | Buat halaman settings kecil di P3-09 yang diperluas di P4-07 |
| C10 | SEC-03 hanya menyebut `INTERNET`. Kapabilitas internet AppContainer tidak otomatis mencakup jaringan lokal, sehingga aplikasi seperti pengendali NAS atau printer akan gagal | Jaringan lokal ditolak sampai kamu memutuskan (K5) |
| C11 | Target cold start 3 detik di Fase 4 dicapai tanpa JIT, padahal boot framework menjalankan banyak kode | Ukur sejak gate Fase 2. Kandidat mitigasi: snapshot heap hasil boot, pemuatan kelas malas, dan cache hasil resolusi |
| C12 | Hapus aplikasi dengan data disimpan, lalu pasang APK lain dengan package name sama, bisa membocorkan data ke penanda tangan berbeda | Sidik jari penanda tangan ikut disimpan. Pemasangan ulang dengan penanda tangan lain ditolak sampai datanya dihapus |
| C13 | SEC-11 menyebut `input` dan `uiautomator`, tetapi tidak ada FR atau task untuk keduanya | Dianggap aturan batas, bukan fitur. Tidak dikerjakan kecuali diminta |
| C14 | TLS di P3-06 butuh provider native, sedangkan daftar isi image di P2-01 tidak menyebut Conscrypt maupun sertifikat root | Tambahkan modul Conscrypt dan sertifikat root ke manifest image, atau tulis ADR penggantinya |
| C15 | Drive D: memakai exFAT yang tidak mendukung ACL, padahal isolasi folder (SEC-02) bergantung pada ACL | Tes sandbox Fase 1 memakai folder di NTFS, seperti `%LOCALAPPDATA%`. OrataPlay menolak lokasi data di filesystem tanpa ACL |
| C16 | Ada dua tempat pengaturan: `orata-ui` (P4-07) dan Settings bawaan dari LineageOS (P4-13) | `orata-ui` memegang izin, mode ukuran, data aplikasi, dan USB debugging, karena harus tepercaya (SEC-04, SEC-10). Settings bawaan memegang sisanya, dan membuka halaman `orata-ui` untuk hal tersebut |
| C17 | `MediaProvider` dari LineageOS bergantung pada FUSE Linux dan `libfuse`, yang berlisensi LGPL | Tidak dipakai. MediaStore dibuat sebagai provider sendiri di `java/`, dengan indeks di broker |
| C18 | DocumentsUI di Android juga menjadi pemilih file, sedangkan P3-05 memakai file picker Windows | File picker Windows tetap menangani pemilihan file, dengan storage bersama sebagai salah satu lokasinya. DocumentsUI hanya menjadi file manager |
| C19 | Folder Windows bisa berada di drive tanpa ACL, disinkronkan OneDrive, atau dilindungi Controlled folder access | Di drive tanpa ACL, folder itu dipindah ke `%USERPROFILE%\OrataPlay\` (sejalan dengan C15). Penolakan dari Windows menjadi error yang jelas di aplikasi dan log, tanpa mencoba melewatinya. Perilaku OneDrive diuji di P3-11 |
| C20 | Push saat aplikasi tertutup butuh koneksi yang terus hidup, sedangkan PERF-06 semula menuntut nol proses | PERF-06 diberi pengecualian. Koneksi dipegang `orata-push` yang kecil, bukan microG di VM. Tanpa aplikasi yang mendaftar push, tetap nol proses (K10) |
| C21 | Sebagian library GMS memeriksa tanda tangan Google, sedangkan microG ditandatangani kunci kita. PRD juga mewajibkan OrataPlay mengaku sebagai OrataPlay | Push tampaknya tidak butuh ini: kelas `Metadata` di Firebase SDK hanya memeriksa izin `c2dm.permission.SEND` milik GMS. Mulai tanpa penyamaran tanda tangan, lalu putuskan dari hasil uji (K9) |
| C22 | Broker tidak boleh mem-parsing data tak tepercaya, sedangkan pesan FCM datang dari jaringan | `orata-push` di AppContainer yang men-decode protokolnya. Broker hanya menerima pesan bertipe lewat `orata-ipc` |
| C23 | Paket GApps untuk Android 17 hanya tersedia untuk arm dan arm64, sedangkan image kita x86_64 | Google Play menunggu translator P6-02. Tidak dimajukan ke Fase 5 |
| C24 | GMS asli meminta izin sistem, padahal bukan bagian dari image (SEC-13) | Izin diberikan dari daftar tetap milik OrataPlay setelah tanda tangan Google cocok, bukan dari daftar di dalam zip. Yang tidak ada di daftar ditolak dan dicatat |

## 5. Keputusan yang dibutuhkan dari kamu

| # | Keputusan | Paling lambat | Usulan |
| --- | --- | --- | --- |
| K1 | Repo GitHub: privat atau publik. CI `windows-latest` membutuhkannya | P0-01 | **Diputuskan 1 Jan 2027: privat dulu**, ditinjau lagi bersama K6 |
| K2 | Izin mengunduh compiler Kotlin. JDK dan Android SDK sudah ada di D: | P0-03 | **Diputuskan:** diizinkan, versi 2.5.0 terpasang |
| K3 | Persetujuan atas usulan C1 sampai C24 | Sebelum fase terkait | C1 sampai C3 dipakai sejak P0-01. Sisanya: terima semua, tinjau C10 terpisah |
| K4 | Mesin build LineageOS | Sebelum P2-01, idealnya selama Fase 1 | WSL2 dulu |
| K5 | Akses jaringan lokal untuk aplikasi | P3-06 | Izin terpisah per aplikasi, default mati |
| K6 | Lisensi OrataPlay | Sebelum rilis publik | Belum ada usulan, perlu hasil audit lisensi P2-01 |
| K7 | Pemeriksaan merek nama OrataPlay | Sebelum rilis publik | Periksa sebelum membuat logo |
| K8 | Storage bersama terpisah, atau terhubung ke folder Windows seperti Documents dan Downloads | P3-11 | **Diputuskan 1 Jan 2027:** di dalam folder Windows, pada subfolder bernama `OrataPlay`. Folder tanpa padanan, seperti `DCIM` dan `Android`, di `%USERPROFILE%\OrataPlay\`. File lain di folder Windows tetap tidak terbaca aplikasi |
| K9 | Bolehkah microG terlihat bertanda tangan Google bagi aplikasi (signature spoofing) | P4-14, setelah ada hasil uji tanpa itu | Tidak dulu. Kalau ternyata perlu, hanya untuk komponen microG dari image, seperti yang dilakukan LineageOS, dan tidak pernah untuk Play Integrity |
| K10 | Push latar belakang: menyala otomatis saat login Windows, atau hanya selama OrataPlay berjalan | P4-15 | Ditanyakan sekali saat aplikasi pertama mendaftar push. Kalau disetujui, `orata-push` ikut menyala saat login, tanpa admin |
| K11 | Proyek Firebase untuk pengujian. Kamu yang membuatnya, karena butuh akun Google | P4-15 | Proyek gratis terpisah, kuncinya tidak masuk repo |
| K12 | Cara mendapatkan Play Store asli | P6-09 | **Diputuskan 1 Jan 2027:** NikGapps Core, diunduh dan dipasang dari dalam OrataPlay. Tidak disertakan di installer, karena aplikasi Google tidak boleh dibagikan tanpa lisensi |
| K13 | Tinjauan hukum atas unduhan GApps dari dalam aplikasi | Sebelum rilis publik | Minta pendapat ahli. Kalau tidak aman, mundur ke unduhan lewat browser |

## 6. Fase 0: DEX VM minimal

**Tujuan:** `.dex` hasil compile Kotlin berjalan di Windows dengan output yang sama seperti JVM.
**Prasyarat:** K1 dan K2. Fase ini tidak butuh image Android.

### ADR yang ditulis sebelum kode

| ADR | Isi |
| --- | --- |
| 0001 Layout objek | Header, `Class`, array, `String`, identity hash, monitor. Selaras dengan `core-oj` (C1) |
| 0002 GC | Mark-sweep tanpa pemindahan, cara root dikumpulkan, aturan handle di kode native, pemicu GC |
| 0003 Model thread | Satu lock VM, titik pelepasan, safepoint, `wait`/`notify`, interupsi |
| 0004 Frame interpreter | Register nilai dan peta referensi terpisah, termasuk perlakuan untuk konstanta 0 yang bisa berarti `null` |
| 0005 Penanganan DEX tidak valid | Apa yang diperiksa saat load dan apa yang diperiksa saat eksekusi |

### Milestone 0A: Fondasi dan parser

**P0-01 Workspace (S)**
- [x] `git init`, `.gitignore`, `.gitattributes`. Pindahkan PRD ke `docs/PRD.md` sesuai Bagian 7 PRD dan perbaiki tautan di plan ini.
- [x] Workspace dengan crate yang dipakai Fase 0 saja: `orata-dex` dan `orata-vm`. Crate lain dibuat saat fasenya tiba.
- [x] `rust-toolchain.toml` mengunci 1.99.1, `Cargo.lock` di-commit, lint bersama di tingkat workspace.
- [x] `deny.toml` dengan allowlist lisensi dan pelarangan sumber yang tidak dikenal.
- [x] CI: fmt, clippy, test, deny. Template ADR dan ADR 0001 sampai 0005.
- **Bukti:** CI hijau, dan branch percobaan berisi dependensi GPL ditolak `cargo-deny`.

**P0-02 Parser DEX (M)**
- [x] Pembaca byte dengan pemeriksaan batas, LEB128, dan MUTF-8 termasuk surrogate dan `\0` dua byte.
- [x] Header, string, type, proto, field, method, class data, code item, try/catch, annotation, encoded value, call site, dan method handle.
- [x] Validasi checksum, offset, alignment, urutan ID, serta batas index. Overflow integer diperiksa.
- [x] Pembuat DEX kecil khusus tes untuk membentuk file rusak secara sengaja.
- [x] Target fuzzing dan korpus awal.
- Versi 036 ditolak seperti di ART. Data `hiddenapi` dan signature SHA-1 tidak dibaca. Aturan kombinasi access flag diperiksa class linker (P0-04).
- **Bukti:** tes per struktur, tes file terpotong di setiap offset, fuzzing singkat di CI.

**P0-03 Decoder dan disassembler (M)**
- [x] Tabel opcode tunggal sebagai sumber decoder, disassembler, dan kelak JIT.
- [x] Semua format instruksi, payload `switch` dan `fill-array-data`, versi 035 sampai 041, serta container v41 dengan beberapa DEX.
- [x] Pemeriksaan struktural tiap method: register di dalam frame, target lompatan di awal instruksi, payload selaras, eksekusi tidak jatuh melewati akhir.
- [x] CLI `orata-vm disasm <file.dex>`.
- **Bukti:** hasil dibandingkan dengan `dexdump` untuk fixture nyata. Kalau `d8` tidak bisa menghasilkan v41, pakai fixture buatan dan catat.

### Milestone 0B: VM hidup

**P0-04 Class linker (L)**
- [x] Representasi kelas, tabel kelas per loader, delegasi loader bertingkat.
- [x] Resolusi superclass, interface, field, dan method. Deteksi siklus hierarki.
- [x] Vtable, tabel interface, default method, dan method miranda.
- [x] Inisialisasi statis sesuai JLS 12.4.2, termasuk dua thread dan kelas yang gagal diinisialisasi.
- [x] Error yang benar: `NoClassDefFoundError`, `IncompatibleClassChangeError`, `AbstractMethodError`, `IllegalAccessError`.
- [x] Registry native method, dengan log nama lengkap untuk yang belum ada.

**P0-05 Heap dan GC (L)**
- [x] Allocator dengan kelas ukuran dan jalur objek besar. Batas heap bisa diatur.
- [x] Mark-sweep dengan stack penanda eksplisit, bukan rekursi, supaya linked list panjang tidak menghabiskan stack.
- [x] Root: frame, handle native, static field, string intern, monitor, dan thread. Intern bersifat weak; frame, monitor, dan thread disambung di P0-06.
- [x] Weak, soft, phantom reference, `ReferenceQueue`, dan finalizer. Intern bersifat weak.
- [x] Mode stres: GC di setiap alokasi, dengan pengisian memori bekas pakai.
- [x] `OutOfMemoryError` dilempar tanpa butuh alokasi baru.

**P0-06 Interpreter (XL)**
- [ ] Pecah menjadi commit: (a) move, const, aritmetika; (b) array dan field; (c) invoke dan return; (d) branch dan `switch`; (e) exception; (f) monitor dan thread.
- [x] Semantik tepi: overflow, `MIN_VALUE / -1`, shift, konversi float ke int, NaN di `cmpl`/`cmpg`.
- [x] Exception: pencarian handler, `move-exception`, stack trace dengan nomor baris.
- [x] `StackOverflowError` dari batas kedalaman, bukan crash stack host.
- [x] `Thread`, `synchronized`, `wait`/`notify`, `join`, interupsi, dan `volatile`.
- **Bukti:** tes per opcode memakai pembuat DEX, lalu seluruhnya diulang dalam mode stres GC.

**P0-07 `invoke-polymorphic` dan `invoke-custom` (M)**
- [x] `core-oj` Android 17 memakai `VarHandle`, antara lain di `AtomicInteger`, `FutureTask`, dan `ConcurrentLinkedQueue`. `d8` untuk minSdk tinggi menulis `invoke-polymorphic` hanya untuk `VarHandle` dan `MethodHandle`.
- [x] `VarHandle` diimplementasikan. `MethodHandle` dan `invoke-custom` ditunda lewat [[0007-method-handle-ditunda|ADR 0007]].

### Milestone 0C: Pembuktian

**P0-08 Bootstrap dan CLI (L)**
- [x] Daftar otomatis kelas dan method JDK yang dirujuk program uji dan `kotlin-stdlib`, sebagai batas lingkup `java/bootstrap`.
- [x] Tulis sendiri kelas yang dibutuhkan, tanpa menyalin OpenJDK. Folder ini dibuang dari produk di P2-03.
- [x] `orata-vm run <file.dex> <Class>` dengan exit code, batas heap, dan opsi trace.
- [x] Harness: compile sumber, jalankan di JVM dan OrataPlay, bandingkan stdout dan exit code.
- [x] Minimal 40 program:

| Kelompok | Jumlah minimal | Contoh |
| --- | --- | --- |
| Aritmetika dan kontrol | 6 | pembagian tepi, `switch` string, label loop |
| OOP dan generics | 8 | bridge method, default method, sealed class, enum |
| Lambda dan inline | 6 | capture, referensi method, `Sequence` |
| Exception | 6 | `finally` bertingkat, suppressed, error di static init |
| String | 5 | surrogate, `StringBuilder`, interpolasi |
| Koleksi | 6 | `HashMap` dengan tabrakan hash, sort stabil, iterator gagal cepat |
| Thread | 3 | dua thread dengan `synchronized`, `wait`/`notify`, interupsi |

### Gate Fase 0

- [x] **AC 1:** 40 program atau lebih cocok dengan JVM.
- [x] **AC 2:** fuzzing parser 30 menit tanpa panic atau hang.
- [x] **AC 3:** alokasi sementara 1 GB selesai dengan heap 64 MB.
- [x] Laporan: hasil aktual, kecepatan interpreter pada beberapa benchmark kecil sebagai pembanding Fase 5, dan hal yang ditunda. Lihat [[Gate Fase 0]].

## 7. Fase 1: Broker dan sandbox

**Tujuan:** VM berjalan di AppContainer yang dikendalikan broker.
**Prasyarat:** gate Fase 0 disetujui. Mulai siapkan mesin build LineageOS secara paralel (K4).

**ADR:** 0006 protokol IPC, 0007 profil dan ACL sandbox, 0008 siklus hidup proses, 0009 hasil spike JIT. Nomor 0006 dan 0007 sudah terpakai di Fase 0, jadi nomor ADR di plan ini hanya perkiraan. Nomor sebenarnya mengikuti urutan penulisan.

### Milestone 1A: Kanal dan isolasi

**P1-01 `orata-ipc` (M)**
- [x] Frame: panjang, versi, ID permintaan, tipe, lalu isi `postcard`. Batas 1 MiB diperiksa sebelum alokasi.
- [x] Handshake versi, permintaan dan balasan, event satu arah, timeout, dan pembatalan.
- [x] Transport dipisah dari skema, karena crate ini melarang `unsafe`. Kode pipe Win32 tinggal di `orata-sandbox`.
- [x] Batas permintaan tertunda per klien, supaya satu aplikasi tidak menghabiskan memori broker.
- **Bukti:** tes bolak-balik, versi tidak cocok, pesan raksasa, dan fuzzing decoder.

**P1-02 `orata-sandbox` (L)**
- [x] Buat, buka, dan hapus profil AppContainer dengan nama hash dari package name.
- [x] Proses dibuat dengan daftar handle eksplisit. Tes membuktikan handle lain tidak ikut terwariskan.
- [x] ACL sesuai bagian Lokasi data di PRD: `image` dan `code` baca saja, `data` hanya SID aplikasi, `state` tertutup.
- [x] Job object yang mati bersama broker, tanpa celah antara proses dibuat dan dimasukkan ke job.
- [x] Mitigasi proses tambahan yang tidak memblokir JIT, hasilnya dicatat di [[0009-sandbox|ADR 0009]].
- **Bukti:** tes integrasi di Windows nyata, tanpa hak admin.

### Milestone 1B: Broker

**P1-03 `orata-broker` (M)**
- [x] Satu instance per user. Pemanggilan kedua meneruskan argumen ke instance pertama.
- [x] Tabel proses, mesin status, deteksi crash, dan batas start ulang.
- [x] Keluar sendiri saat tidak ada pekerjaan, dasar untuk PERF-06.
- [x] Log terstruktur di `logs\` dengan rotasi.
- [x] Pesan antar aplikasi diteruskan broker, untuk AC 2. Lihat [[0010-broker|ADR 0010]].

**P1-04 Akses file (M)**
- [x] Permintaan memakai path Android virtual. Broker memetakannya ke root aplikasi.
- [x] Tolak `..`, path absolut, nama perangkat, alternate data stream, dan reparse point yang keluar dari root. Semua reparse point di bawah root ditolak, lihat [[0011-akses-file|ADR 0011]].
- [x] Duplikasi handle dengan hak akses minimum.

### Milestone 1C: Serangan

**P1-05 Program penyerang (M)**
- [x] Coba baca `Documents` milik Windows, data aplikasi lain, dan `state`. Hubungi loopback dan internet tanpa izin.
- [x] Coba buka proses broker, buat proses anak, buka named pipe aplikasi lain, dan tulis ke registry autostart.
- [x] Kirim IPC rusak: panjang palsu, banjir pesan, pesan sebelum handshake.
- [x] Setiap serangan punya kontrol positif di luar sandbox, supaya kegagalan membuktikan sandbox bekerja dan bukan tesnya yang salah.
- [x] Jadi suite permanen di CI: `crates/orata-broker/tests/attacker.rs` ikut `cargo test --workspace`.

**P1-06 Spike halaman JIT (S)**
- [x] Mapping ganda: satu view baca-tulis, satu view baca-eksekusi, di dalam AppContainer. Lihat [[0012-halaman-jit|ADR 0012]].
- [x] Jalankan kode kecil lewat view eksekusi, lalu periksa proteksi kedua alamat.
- [x] Kalau butuh kapabilitas baru: berhenti dan tanya. Ternyata tidak butuh.

### Gate Fase 1

- [x] **AC 1:** semua serangan gagal, semua kontrol positif berhasil.
- [x] **AC 2:** dua proses aplikasi bertukar pesan lewat broker.
- [x] **AC 3:** mematikan broker mengakhiri semua anak, dan crash aplikasi tidak menjatuhkan broker.
- [x] Laporan: hasil [[0012-halaman-jit|ADR 0012]] dan pengukuran awal PERF-01 ([[Gate Fase 1]]).

## 8. Fase 2: Framework dan Activity pertama

**Tujuan:** APK buatan sendiri menampilkan `TextView`, gambar, dan tombol yang bisa diklik.
**Prasyarat:** gate Fase 1, mesin build siap, `VarHandle` bekerja (C2), dan Emulator API 37 tersedia.

Fase ini menjawab apakah proyek layak. Utamakan jalur terpendek menuju satu Activity, catat kekurangannya, dan jangan memperluas cakupan service sebelum gate.

**ADR:** 0010 isi image dan lisensi, 0011 batas Java/Rust untuk native framework, 0012 binding Skia, 0013 implementasi `AssetManager`, 0014 strategi start proses.

### Milestone 2A: Bahan dan inventaris

**P2-01 System image (L)**
- [ ] Sync `lineage-24.0` dan bangun `lineage_sdk_phone_x86_64`. Simpan `repo manifest -r` di repo.
- [ ] Skrip di `tools/` yang mengambil hanya framework, core library, ICU, resource, font, `ExternalStorageProvider`, Settings, dan DocumentsUI, ditambah modul dari C14.
- [ ] Image diberi hash dan versi. Hasil ekstraksi yang sama harus menghasilkan hash yang sama.
- [ ] Pemeriksaan otomatis bahwa aplikasi selain Settings dan DocumentsUI, serta nama dan logo LineageOS (di luar teks legal dan kredit), tidak ikut. Ini termasuk teks dan gambar di dalam kedua aplikasi itu.
- [ ] Daftar lisensi per komponen, kebutuhan disk, dan waktu build.

**P2-02 Inventaris native (M)**
- [x] Pindai semua DEX di image, daftar setiap method `native` beserta kelas pemiliknya.
- [x] Tandai status: ada, belum ada, dipanggil saat boot. Datanya dari log VM, bukan tebakan.
- [x] Hasil berupa file yang bisa di-diff antar commit. Ini alat ukur kemajuan Fase 2.

### Milestone 2B: Core library asli

**P2-03 Ganti ke `core-oj` (XL)**
- [x] Muat boot class path dari image dan samakan field yang diandalkan VM.
- [ ] Inisialisasi runtime bertahap: `Object`/`Class`/`String`, lalu `System`, `Thread`, charset, dan ICU.
- [x] Ulangi 40 program Fase 0 di atas `core-oj`. Ini pemeriksaan regresi utamanya.
- [x] Hapus `java/bootstrap` dari jalur produk.

**P2-04 Native inti (L)**
- [ ] `Runtime`, `Thread`, `Unsafe`, `System`, reflection, `SystemProperties`.
- [ ] `Libcore.os` diterjemahkan ke Win32, dengan akses file lewat broker. Errno dipetakan satu per satu dan punya tes.
- [ ] `getprop` mengaku sebagai OrataPlay.

### Milestone 2C: Kerangka framework

**P2-05 Looper dan Parcel (M)**
- [x] `MessageQueue` native dengan wait yang bisa dibangunkan. Aplikasi diam tidak memakai CPU (PERF-05).
- [x] `Choreographer` mengikuti sinyal frame. Di fase ini sumbernya timer. Butuh service `display` dari P2-07.
- [x] `Parcel` lengkap termasuk objek binder lokal dan file descriptor.

**P2-06 Resource (L)**
- [x] `orata-apk`: pembaca ZIP dan binary XML (C4), dengan fuzzing.
- [x] `resources.arsc`: pencarian sesuai konfigurasi, overlay tema, atribut, style, density, dan locale.
- [x] `AssetManager` membaca resource framework (`run --system`).
- [x] `Resources.getXml` membaca XML framework (`XmlBlock`).
- [x] Style dan tema framework (`obtainStyledAttributes`).
- [x] Resource framework dan aplikasi digabung dengan package ID yang benar.
- [x] Nama LineageOS di string resource diganti (keputusan [[P2-01 System image]]); teks legalnya dibiarkan, dan LineageOS diberi kredit.
- Urutan irisan dan yang ditunda ada di [[P2-06 APK]].
- **Bukti:** nilai resource dibandingkan dengan hasil `aapt2 dump`.

**P2-07 Proxy service (XL)**
- [x] Kerangka umum proxy AIDL di `java/`. Method yang belum ada dicatat dengan nama lengkap.
- [x] Alur minimum: proses mulai, `ActivityThread`, bind application, lalu launch activity sampai resume.
- [ ] Service: activity, package, window, display, dan input. State tinggal di broker.
- [ ] Tambah method hanya ketika log menunjukkan ia dipanggil.

### Milestone 2D: Piksel dan klik

**P2-08 Render (L)**
- [x] Trait grafis milik sendiri, dengan Skia CPU di belakangnya.
- [ ] `Canvas`, `Paint`, `Path`, `Bitmap`, `Matrix`, decode gambar, `Typeface`, serta text layout dengan shaping dan pemotongan baris.
- [x] Jalur gambar software lebih dulu. `RenderNode` ditangani secukupnya supaya `View` bisa tampil.

**P2-09 Window (M)**
- [x] HWND milik broker, frame lewat shared memory (C5), di belakang trait presenter.
- [x] Mouse menjadi `MotionEvent`, keyboard menjadi `KeyEvent`, serta scroll dan fokus.
- [ ] Per-Monitor DPI v2. Resize dan pindah monitor memicu configuration change.
- Status 2027-01-02: window, mouse kiri, roda, keyboard, dan fokus sudah jalan ([[P2-09 Input]], [[0016-viewrootimpl-asli|ADR 0016]]), begitu juga resize dengan configuration change ([[P2-09 Resize]]); IME dan DPI per monitor belum ada.
- P2-09 ditunda pada 2027-01-02 untuk [[Plan input dan clipboard]].

### Gate Fase 2: lanjut atau berhenti

- [ ] **AC 1:** APK `minSdk 24` tampil, dan klik mengubah teks.
- [ ] **AC 2:** resize memicu configuration change, dan state bertahan.
- [ ] **AC 3:** perbandingan screenshot dengan Emulator API 37 didokumentasikan.
- [ ] **AC 4:** laporan gate.

Laporan gate menjawab pertanyaan ini dengan angka:

| Pertanyaan | Sinyal lanjut | Sinyal evaluasi ulang |
| --- | --- | --- |
| Berapa native method yang dipanggil saat boot dan belum ada? | Menyusut tiap minggu, sisanya jelas | Terus bertambah setiap lapisan baru dibuka |
| Berapa lama start dingin? | Ada jalur masuk akal ke 3 detik | Jauh di atas target dan profilnya rata tanpa titik panas |
| Berapa memori satu aplikasi? | Mendekati 150 MB | Jauh di atasnya karena data framework tidak bisa dibagi |
| Seberapa banyak kode framework diubah? | Hanya kelas pengganti di `java/` | Perlu patch luas yang sulit dibawa ke versi berikutnya |

Kalau hasilnya evaluasi ulang, opsi yang dibawa ke kamu: mengecilkan target aplikasi, memajukan JIT, atau menghentikan proyek.

## 9. Fase 3: Install dan aplikasi nyata

**Tujuan:** pengguna memasang aplikasi Java/Kotlin murni lewat klik dua kali, lalu membukanya dari Start Menu.
**Prasyarat:** rekomendasi lanjut dari gate Fase 2 disetujui.

**ADR:** 0015 database broker dan transaksi install, 0016 GPUI dan audit lisensi dependensinya, 0017 TLS, 0018 cakupan shell adb, 0033 storage bersama dan kepemilikan file.

### Milestone 3A: Pipeline install

**P3-01 Parsing dan verifikasi (L)**
- [ ] `orata-apk`: signature v1, v2, v3 termasuk rotasi kunci dan perlindungan penurunan versi skema.
- [ ] Split APK: base, density, dan locale. Pemeriksaan kecocokan antar split.
- [ ] `orata-installd`: menerima handle APK, menghasilkan metadata bertipe, ikon RGBA (C6), dan berkas hasil ekstraksi.
- [ ] Tolak path traversal, entri duplikat, dan arsip yang mengembang melewati batas (SEC-08).
- [ ] Alasan penolakan dibedakan: rusak, tanda tangan salah, butuh library native, atau minSdk terlalu tinggi.

**P3-02 Package manager (L)**
- [ ] Install bersifat transaksi: staging, verifikasi, lalu rename. Crash di tengah dipulihkan saat start berikutnya.
- [ ] Update mempertahankan data dan menolak penanda tangan berbeda. Hapus dengan opsi simpan data (C12).
- [ ] Resolusi intent dan visibilitas package. Izin runtime ditolak sementara (C7).

**P3-03 `orata-ui` (M)**
- [ ] Periksa lisensi seluruh pohon dependensi GPUI sebelum dipakai. Kalau ada GPL, berhenti dan tanya.
- [ ] Dialog install: nama, ikon, package name, penanda tangan, izin. Teks dari APK dibersihkan dari karakter kontrol dan pengubah arah.
- [ ] Proses UI mati setelah dialog ditutup.

**P3-04 `orata-shell` (L)**
- [ ] Shortcut dengan AppUserModelID, ikon multi-ukuran bertanda “Android”, dan argumen package name tervalidasi (SEC-06).
- [ ] Entri uninstall dan asosiasi `.apk`, semuanya di HKCU. Kalau `.apk` sudah dimiliki program lain, pengguna memilihnya lewat Open with, karena Windows melindungi pilihan default.
- [ ] Catatan setiap artefak yang dibuat, supaya uninstall bisa membersihkan semuanya dan punya tes yatim.

### Milestone 3B: Aplikasi bisa dipakai

**P3-05 Penyimpanan (L)**
- [ ] SQLite dengan binding native `android.database.sqlite`, termasuk `CursorWindow` dan WAL.
- [ ] SharedPreferences dengan rename atomik. Semantik file POSIX yang berbeda di Windows, seperti hapus file terbuka, punya tes sendiri.
- [ ] File picker Windows yang mengembalikan URI, bukan path host.

**P3-11 Storage bersama (M, setelah P3-05)**
- [ ] `/storage/emulated/0` dan `/sdcard` dipetakan broker sesuai tabel di [[PRD#Lokasi data]], memakai pemeriksaan path dari P1-04. Lokasi folder Windows diambil lewat `SHGetKnownFolderPath`, bukan ditebak dari nama pengguna.
- [ ] Subfolder `OrataPlay` dibuat saat pertama dipakai, dan dibuat ulang kalau dihapus pengguna.
- [ ] Pindah file antar folder standar tetap aman saat foldernya berada di drive berbeda: salin, periksa, baru hapus.
- [ ] File yang ditaruh pengguna lewat Explorer tidak punya aplikasi pemilik, jadi hanya terlihat oleh aplikasi berizin.
- [ ] File buatan aplikasi diberi Mark of the Web, supaya Windows memperingatkan sebelum menjalankan program yang ditaruh aplikasi.
- [ ] Uji drive tanpa ACL, OneDrive, dan Controlled folder access (C19).
- [ ] `Environment`, `StorageManager`, `getExternalFilesDir`, dan `getExternalCacheDir` memberi path dan status seperti di Android.
- [ ] Broker mencatat aplikasi pembuat setiap file. Tanpa izin, aplikasi hanya melihat file miliknya (SEC-12), sejalan dengan C7.
- [ ] Nama yang sah di Android tetapi tidak di Windows, seperti `a:b.txt` atau `CON`, punya aturan dan tes sendiri.
- [ ] Uninstall aplikasi menghapus `Android/data/<package>` dan mempertahankan file di folder standar.
- [ ] Storage bersama ditambahkan sebagai lokasi di file picker Windows (C18).
- **Bukti:** aplikasi uji menulis ke tiap folder, lalu hasilnya dibandingkan dengan emulator. Program penyerang mencoba membaca file aplikasi lain, dan keluar dari subfolder `OrataPlay` ke isi `Documents` lewat `..` dan reparse point.
- `DownloadManager` tidak termasuk. Aplikasi yang memanggilnya mendapat error yang tercatat.

**P3-06 Jaringan (L)**
- [ ] Kapabilitas internet hanya kalau manifest meminta `INTERNET` (SEC-03). Jaringan lokal mengikuti K5.
- [ ] Socket blocking dan non-blocking, polling, DNS, IPv6, TLS, `HttpURLConnection`, dan info konektivitas.
- [ ] Perluas program penyerang: loopback tetap tertutup untuk aplikasi yang punya `INTERNET`.

**P3-07 Siklus hidup dan UI (XL)**
- [ ] Back stack, launch mode, hasil activity, rotasi state, Dialog, PopupWindow, Fragment, dan RecyclerView.
- [ ] Tombol Back di title bar dan `Esc`. Intent HOME me-minimize window (FR-13).
- [ ] Aplikasi uji di `tests/apps/` untuk tiap perilaku, dibandingkan dengan emulator.

**P3-08 Uji F-Droid (M)**
- [ ] Skrip membaca indeks F-Droid, menyaring yang tanpa `lib/`, dan mengunci 20 aplikasi dengan hash-nya. Pilih daftarnya sebelum hasil diketahui.
- [ ] Definisi “fungsi utama” ditulis per aplikasi sebelum diuji.
- [ ] Setiap kegagalan dicatat penyebabnya: nama method, service, atau bug. Perbaikan dilarang memakai pengecualian per package.

### Milestone 3C: adb

**P3-09 Transport dan otorisasi (L)**
- [ ] Transport adb di 127.0.0.1, pemilihan pasangan port bebas 5554 sampai 5585.
- [ ] Terdeteksi dalam dua urutan: adb server memindai port saat start, dan kalau server sudah berjalan, `orata-adbd` memberitahunya seperti yang dilakukan emulator. Uji keduanya.
- [ ] Dialog persetujuan kunci RSA dengan fingerprint, daftar kunci, dan pencabutan. Toggle mati secara default (C9).
- [ ] `orata-adbd` berhak rendah dan selalu meminta aksi ke broker (SEC-11).

**P3-10 Layanan dasar (L)**
- [ ] Langkah pertama: rekam perintah yang benar-benar dikirim Android Studio saat Run (C8), lalu tentukan cakupan.
- [ ] `install`, `uninstall`, `logcat`, `getprop`, serta `shell` dengan `am`, `pm`, dan `cmd package`.
- [ ] `shell` adalah pengurai perintah milik sendiri. Perintah host Windows tidak pernah dijalankan.
- [ ] Konsol port genap hanya berisi perintah yang terbukti dipakai.

### Gate Fase 3

- [ ] **AC 1:** minimal 5 dari 20 aplikasi F-Droid bisa dipakai, semua kegagalan punya penyebab.
- [ ] **AC 2:** tidak ada shortcut, registry, atau file yatim. File di folder standar storage bersama tetap ada.
- [ ] **AC 3:** APK berbahaya ditolak dengan pesan jelas.
- [ ] **AC 4:** FR-01 sampai FR-04, FR-13, FR-16, dan FR-19 lolos.
- [ ] **AC 5:** muncul di `adb devices` tanpa `adb connect`, dan kunci baru berstatus `unauthorized`.
- [ ] **AC 6:** Run di Android Studio memasang, membuka, dan menampilkan log.
- [ ] **AC 7:** aplikasi uji menyimpan dan membaca lagi file di `Documents`, `Download`, `Music`, dan `Movies`. File terlihat di subfolder `OrataPlay` di Windows. Aplikasi kedua tanpa izin tidak melihatnya.

## 10. Fase 4: Multi-app dan integrasi Windows

**Tujuan:** aplikasi Android sulit dibedakan dari aplikasi Windows.
**Prasyarat:** gate Fase 3 disetujui.

**ADR:** 0019 swapchain lintas proses, 0020 URI permission, 0021 alarm dan Task Scheduler, 0022 JDWP dan interpreter, 0034 aplikasi sistem dan MediaStore, 0035 GMS dan push, 0036 `PackageInstaller`.

### Milestone 4A: Banyak window

**P4-01 DirectComposition (L)**
- [ ] Aplikasi mempresentasikan ke swapchain, handle-nya diduplikasi ke broker. Implementasi presenter lama tetap ada sebagai cadangan.
- [ ] Satu HWND dan AppUserModelID per task (FR-05), Snap, serta pindah monitor dengan DPI berbeda.
- [ ] Pemulihan saat perangkat GPU hilang. `Choreographer` mengikuti vsync.

**P4-02 Antar aplikasi (L)**
- [ ] Intent eksplisit dan implisit, pemilih aplikasi, share, content provider, serta izin URI yang dicabut tepat waktu.
- [ ] Broker mengisi identitas pemanggil dari handle pipe, bukan dari isi pesan.
- [ ] Tes serangan: memanggil komponen yang tidak diekspor, URI tanpa izin.

**P4-08 Mode ukuran tetap dan pemulihan (M)**
- [ ] Mode ponsel per aplikasi (FR-12), posisi window diingat, dan window pulih setelah crash.

### Milestone 4B: Latar belakang dan shell

**P4-03 Background (L)**
- [ ] Service, foreground service, broadcast, AlarmManager, dan JobScheduler.
- [ ] Alarm disimpan di broker dan didaftarkan ke Task Scheduler per user. Tugas menyalakan broker, broker menyalakan aplikasi, lalu semuanya keluar lagi.
- [ ] Uji sleep, restart, perubahan jam dan zona waktu, alarm terlewat, dan uninstall. Catat selisih waktu sebenarnya.

**P4-04 Toast, Jump List, deep link (M)**
- [ ] Toast dengan aksi dan balasan. Klik membuka activity yang benar, termasuk saat broker mati.
- [ ] App shortcuts menjadi Jump List. Deep link menolak skema terlarang atau yang sudah dimiliki (SEC-07).

**P4-07 Izin dan settings (M)**
- [ ] Dialog izin runtime, izin sekali pakai, pencabutan. Keputusan disimpan broker (SEC-04). Menggantikan aturan sementara C7.
- [ ] Settings di `orata-ui`: izin, mode ukuran, data aplikasi, dan USB debugging. Halamannya bisa dibuka dari Settings bawaan (C16).

### Milestone 4C: Input

**P4-05 IME (XL)**
- [ ] Text Services Framework ke `InputConnection`: komposisi, commit, seleksi, teks sekitar, dan posisi jendela kandidat.
- [ ] Uji Jepang dan Mandarin di `EditText`, serta tata letak papan ketik non-US.

**P4-06 Sentuh, clipboard, dan seret (M)**
- [ ] Multitouch, touchpad presisi, clipboard dua arah, serta drag and drop file sebagai URI.
- [ ] Aplikasi membaca clipboard hanya saat fokus.

### Milestone 4D: Developer

**P4-09 adb lanjutan (L)**
- [ ] `push`, `pull`, `forward`, `reverse`, `run-as`, `screencap`, dan `am instrument`.
- [ ] `push` dan `pull` bisa memakai `/sdcard`, lewat broker.
- [ ] `run-as` hanya untuk aplikasi debuggable. `reverse` lewat broker, dan tes SEC-03 tetap lolos saat ia aktif.

**P4-10 JDWP (XL)**
- [ ] Breakpoint, step, thread, frame, variabel, evaluasi sederhana, dan exception.
- [ ] Tidak ada biaya di interpreter saat debugger tidak tersambung. Hanya untuk aplikasi debuggable.

### Milestone 4E: Aplikasi bawaan

Dikerjakan setelah P4-02 dan P4-07, karena butuh content provider, intent antar aplikasi, dan izin runtime.

**P4-11 MediaStore dan penyedia dokumen (L)**
- [ ] Provider MediaStore sendiri (C17) untuk gambar, audio, video, dan unduhan. Indeksnya di broker dan diperbarui saat file berubah, termasuk perubahan dari Explorer.
- [ ] Metadata media dibaca di AppContainer, bukan di broker, sejalan dengan SEC-05.
- [ ] Izin `READ_MEDIA_IMAGES`, `READ_MEDIA_VIDEO`, `READ_MEDIA_AUDIO`, dan akses semua file lewat dialog P4-07.
- [ ] `ExternalStorageProvider` dari image menyajikan storage bersama ke Storage Access Framework.
- **Bukti:** hasil query MediaStore dibandingkan dengan emulator. Tes serangan membaca media tanpa izin.

**P4-12 File manager bawaan (M)**
- [ ] Jalur aplikasi sistem di package manager: dimuat dari image yang hash-nya cocok, mendapat izin sistem karena asalnya, dan tidak bisa diganti atau dihapus (SEC-13).
- [ ] DocumentsUI muncul di Start Menu sebagai “OrataPlay Files” dan membuka storage bersama.
- [ ] Lihat, buka, salin, pindah, ganti nama, bagikan, dan hapus. File dibuka dengan aplikasi Android, tidak pernah dijalankan sebagai program Windows.

**P4-13 Settings bawaan (XL)**
- [ ] Langkah pertama: inventaris service dan izin yang dipakai tiap halaman. Manifest-nya meminta lebih dari 130 izin, jadi cakupan ditetapkan sebelum menulis kode.
- [ ] Halaman minimum FR-22: aplikasi, penyimpanan, tampilan (tema dan ukuran font), bahasa, dan tentang. Perubahan berlaku di aplikasi yang terbuka.
- [ ] Menu tanpa dukungan, seperti SIM, Bluetooth, baterai, dan kunci layar, disembunyikan lewat konfigurasi atau overlay resource. Nilai palsu dilarang.
- [ ] Muncul di Start Menu sebagai “OrataPlay Settings”, supaya tidak tertukar dengan Settings milik Windows.
- Sebagian halamannya memakai Compose, jadi kelancarannya baru dinilai di Fase 5.

### Milestone 4F: GMS dan push

Dikerjakan setelah P4-03, P4-04, dan P4-12, karena butuh broadcast, toast, dan jalur aplikasi sistem.

**P4-14 Kompatibilitas GMS lewat microG (XL)**
- [ ] Langkah pertama: audit lisensi semua dependensi modul yang diambil, lalu kunci revisi GmsCore. microG sendiri Apache-2.0. Kalau ada LGPL atau GPL, berhenti dan tanya.
- [ ] Bangun GmsCore dari source dengan modul dasar, check-in, dan cloud messaging saja. Maps, lokasi, akun, dan Play Integrity tidak ikut.
- [ ] Terpasang lewat jalur aplikasi sistem P4-12, tanpa entri Start Menu. Package name-nya tidak bisa dipakai APK lain (SEC-14).
- [ ] Permission `com.google.android.c2dm.permission.SEND` dan `RECEIVE` dideklarasikan dan diberikan seperti di perangkat Android.
- [ ] Uji `GoogleApiAvailability` dan Firebase SDK tanpa penyamaran tanda tangan. Catat library mana yang menolak, lalu minta keputusan K9.
- [ ] API yang tidak ada dijawab `API_UNAVAILABLE` atau kode resmi lain dan dicatat namanya (FR-24). Hasil palsu dilarang.
- **Bukti:** aplikasi uji yang memanggil API tidak didukung tetap berjalan dan menerima kode error yang benar.

**P4-15 Push FCM (L)**
- [ ] Check-in perangkat dan pendaftaran token lewat microG, tanpa akun Google. Profil perangkat tetap mengaku sebagai OrataPlay. Kalau server menolaknya, berhenti dan tanya.
- [ ] `orata-push`: TLS ke `mtalk.google.com` port 5228 dengan cadangan 443, login MCS, heartbeat, ack, dan sambung ulang dengan jeda yang membesar. Rujukannya `McsService` dan `mcs.proto` di microG.
- [ ] Kredensial check-in diserahkan ke `orata-push` lewat broker. Koneksi MCS milik microG dimatikan, supaya tidak ada dua koneksi untuk satu perangkat.
- [ ] Pesan masuk ke broker, disimpan sampai diterima aplikasi, lalu dikirim sebagai broadcast `com.google.android.c2dm.intent.RECEIVE`. Aplikasi yang tertutup dibangunkan lewat jalur P4-03.
- [ ] Ack dikirim setelah pesan tersimpan. Pesan ganda dibuang berdasarkan ID-nya.
- [ ] Uninstall mencabut token. Proses berhenti saat aplikasi terakhir yang memakai push dihapus atau dimatikan.
- [ ] Pengaturan push di `orata-ui`: per aplikasi, seluruhnya, dan menyala saat login (K10).
- [ ] Uji sleep, ganti jaringan, port 5228 diblokir, dan broker mati. Catat jeda pengiriman sebenarnya.
- **Bukti:** server MCS tiruan untuk tes otomatis, dan proyek Firebase uji (K11) untuk gate. Program penyerang mencoba mengambil pesan dan token aplikasi lain (SEC-15).

**P4-16 `PackageInstaller` (M, setelah P4-07)**
- [ ] Sesi pemasangan, split APK, dan status hasil, memakai jalur pemeriksaan P3-01 dan transaksi P3-02.
- [ ] Izin `REQUEST_INSTALL_PACKAGES` diberikan per aplikasi lewat dialog P4-07.
- [ ] Setiap pemasangan dikonfirmasi di `orata-ui`, termasuk pembaruan. Aplikasi pemasang tidak pernah memasang diam-diam.
- **Bukti:** klien F-Droid memasang dan memperbarui aplikasi. Tes serangan: memasang tanpa izin, dan mengganti isi APK setelah dikonfirmasi.

### Gate Fase 4

- [ ] **AC 1:** tiga aplikasi aktif satu jam tanpa crash atau kenaikan memori terus-menerus.
- [ ] **AC 2:** alarm menyala tanpa proses OrataPlay yang berjalan.
- [ ] **AC 3:** Jepang dan Mandarin bekerja, termasuk posisi kandidat.
- [ ] **AC 4:** FR-05 sampai FR-12, FR-14, FR-17, FR-18, FR-20 sampai FR-24, serta PERF-01, 02, 03, 05, 06, dan 07 diukur.
- [ ] **AC 5:** breakpoint Kotlin di Android Studio berhenti dan menampilkan variabel, tes instrumentasi berjalan dari Gradle.
- [ ] **AC 6:** file dari aplikasi uji bisa dipindah dan dibuka lewat file manager bawaan. Tema dan bahasa dari Settings bawaan langsung berlaku.
- [ ] **AC 7:** APK dengan package name milik aplikasi bawaan ditolak.
- [ ] **AC 8:** aplikasi uji Firebase menerima pesan `notification` dan `data` saat terbuka dan tertutup, dan klik toast membuka activity yang benar.
- [ ] **AC 9:** APK yang menyamar sebagai `com.google.android.gms` ditolak, dan pesan push tidak bocor ke aplikasi lain.
- [ ] **AC 10:** klien F-Droid memasang dan memperbarui aplikasi, dan pemasangan tanpa konfirmasi ditolak.

## 11. Fase 5: JIT dan library x86_64

**Tujuan:** aplikasi Jetpack Compose berjalan mulus.
**Prasyarat:** gate Fase 4. [[0012-halaman-jit|ADR 0012]] sudah menyatakan halaman JIT bisa dibuat di AppContainer.

**ADR:** 0023 strategi JIT dan deoptimisasi, 0024 cache kode, 0025 library x86_64, 0026 render GPU, 0027 tinjauan lock VM tunggal.

Kerjakan spike **P5-05 di awal fase**, bersamaan dengan P5-01. Sebagian library Compose membawa kode native, jadi hasil spike ikut menentukan AC 2.

### Milestone 5A: Jawaban awal

**P5-01 Profiling (S)**
- [ ] Penghitung method dan loop, histogram opcode, dan benchmark tetap dari Fase 0.
- [ ] Optimasi interpreter yang murah lebih dulu, lalu ukur ulang.

**P5-05 Spike library x86_64 (L)**
- [ ] Muat satu `.so` kecil: segmen ELF, relokasi, simbol, dan constructor.
- [ ] Uji apakah basis register FS bertahan saat context switch di Windows, karena TLS bergantung padanya.
- [ ] Jembatan ABI System V ke Windows x64, pengganti libc minimum, `pthread`, dan unwinding C++.
- [ ] ADR lanjut atau batal. Kalau batal, usulkan memajukan translator ARM64 sesuai tabel risiko PRD.

### Milestone 5B: JIT

**P5-02 DEX ke Cranelift (XL)**
- [ ] Mulai dari method daun tanpa referensi, lalu field dan array, invoke, exception, dan monitor.
- [ ] Stack map untuk GC dan deoptimisasi ke interpreter di titik yang ditentukan. Method yang tidak didukung tetap di interpreter.
- [ ] Kode ditulis lewat mapping ganda. Tes memeriksa proteksi halaman (SEC-09).
- [ ] Generator program acak dengan perbandingan interpreter dan JIT, termasuk mode stres GC.

**P5-03 Inline cache dan inlining (L)**
- [ ] Inline cache untuk pemanggilan virtual dan interface. Inlining method kecil berdasarkan profil.
- [ ] Pembatalan kode saat kelas baru mengubah asumsi.

**P5-04 Cache kode (M)**
- [ ] Kunci cache: hash DEX, versi OrataPlay, dan fitur CPU. Cache rusak dibuang dan dikompilasi ulang.
- [ ] Cache hanya bisa ditulis oleh pihak yang ditetapkan ADR 0024, supaya satu aplikasi tidak bisa menyuntikkan kode ke aplikasi lain.

### Milestone 5C: Native dan GPU

**P5-06 JNI dan NDK dasar (XL, kalau P5-05 lanjut)**
- [ ] Tabel JNI lengkap dengan pemeriksaan referensi, `log`, `android`, dan API window serta aset.
- [ ] Jalankan ulang program penyerang sebagai kode native x86_64.

**P5-07 Render GPU (L)**
- [ ] Skia GPU di belakang trait yang sama, `RenderNode` penuh, dan jalur mundur ke CPU.
- [ ] Uji di AppContainer pada GPU Intel, AMD, dan NVIDIA kalau tersedia. Yang tidak diuji ditulis.

### Gate Fase 5

- [ ] **AC 1:** program Fase 0 sama di interpreter dan JIT, tes acak satu jam tanpa perbedaan.
- [ ] **AC 2:** aplikasi Compose memenuhi PERF-03 dan PERF-04.
- [ ] **AC 3:** SEC-09 terbukti lewat tes.
- [ ] **AC 4:** penyerang native tetap gagal.
- [ ] **AC 5:** breakpoint bekerja pada method yang sudah dikompilasi.

## 12. Fase 6: ARM64, grafis, dan media

**Tujuan:** aplikasi yang hanya punya library arm64 berjalan, termasuk sebagian game.
**Prasyarat:** gate Fase 5. Loader ELF dan JNI dari P5-05/P5-06 dipakai ulang kalau tersedia.

**ADR:** 0028 translator ARM64, 0029 ANGLE, 0030 media, 0031 WebView, 0032 update dan tanda tangan, 0037 Google Play.

### Milestone 6A: Translator

**P6-01 Evaluasi (M)**
- [ ] Bandingkan Berberis dan Digitalis: lisensi, ketergantungan pada Linux, kelengkapan instruksi, dan performa.
- [ ] Kriteria ditetapkan sebelum mengukur. Hasilnya ADR pakai atau tulis sendiri.

**P6-02 Translator (XL)**
- [ ] Integer, memori, floating point, NEON, atomik dan urutan memori, lalu exception.
- [ ] Panggilan JNI dan callback lintas ABI. Tes diferensial terhadap hasil dari ARM64 nyata atau emulator rujukan.
- [ ] Memakai halaman kode yang sama amannya dengan JIT (SEC-09).

### Milestone 6B: Grafis dan media

**P6-03 OpenGL ES (L)**
- [ ] EGL dan GLES lewat ANGLE di belakang trait sendiri, `SurfaceView`, dan `TextureView`. Uji tiga vendor GPU.

**P6-04 Media (L)**
- [ ] `MediaCodec` dan `MediaPlayer` lewat Media Foundation, audio lewat WASAPI, sinkronisasi audio dan video.
- [ ] Parsing media tetap di proses aplikasi, bukan broker.

**P6-05 WebView (L)**
- [ ] WebView2 dengan profil terpisah per aplikasi, jembatan JavaScript, dan intersepsi permintaan.
- [ ] Periksa dampak proses WebView2 terhadap SEC-01 dan SEC-03 sebelum mulai. Kalau melonggarkan sandbox, berhenti dan tanya.

**P6-06 Kamera, mikrofon, lokasi (M)**
- [ ] Lewat broker, mengikuti izin Android dan izin privasi Windows. Indikator pemakaian tetap terlihat.

### Milestone 6C: Rilis

**P6-07 Installer dan update (M)**
- [ ] Installer per user bertanda tangan, update yang diverifikasi dan bisa mundur, serta uninstall bersih. Uninstall OrataPlay tidak menghapus subfolder `OrataPlay` di folder Windows, dan menanyakan dulu sebelum menghapus `%USERPROFILE%\OrataPlay\`.
- [ ] Pemberitahuan lisensi pihak ketiga. Selesaikan K6 dan K7 sebelum rilis.

### Milestone 6D: Google Play

Dikerjakan setelah P6-02 dan P6-05, karena paketnya arm64 dan login Google kemungkinan memakai WebView.

**P6-08 Spike GMS asli dan Play Store (XL)**
- [ ] Unduh NikGapps Core untuk Android 17 secara manual. Bandingkan dengan varian CoreGo untuk memori.
- [ ] Inventaris izin sistem, service, dan library native yang dipakai GMS, Google Services Framework, dan Play Store.
- [ ] Uji berurutan: GMS boot, pendaftaran perangkat, login, buka Play Store, pasang satu aplikasi gratis. Login dilakukan pengguna sendiri, dengan akun uji.
- [ ] Perangkat tetap mengaku sebagai OrataPlay. Pendaftaran perangkat tidak bersertifikat memakai halaman resmi Google. Kalau Google menolak, berhenti dan laporkan.
- [ ] Ukur memori dan CPU GMS saat diam.
- [ ] ADR lanjut atau batal. MindTheGapps dicoba sebagai cadangan kalau NikGapps tidak cocok.

**P6-09 Setup Google Play (L, kalau P6-08 lanjut)**
- [ ] Layar "Siapkan Google Play" di `orata-ui`, saat pertama dibuka dan di settings. Sebelum mulai, layar menyebut sumber unduhan, ukuran, bahwa isinya milik Google, dan konsekuensi privasinya.
- [ ] Unduhan langsung dari hosting NikGapps, bukan dari server kita. Bisa dibatalkan dan dilanjutkan, dengan pesan jelas saat offline atau disk penuh.
- [ ] Versi, URL, dan SHA-256 dikunci di rilis OrataPlay (SEC-16). Versi baru masuk setelah diuji. Kalau filenya hilang dari hosting, pengguna bisa memilih file yang diunduh sendiri, dengan pemeriksaan yang sama.
- [ ] `orata-installd` mengunduh, membuka zip, dan memeriksa tanda tangan Google di AppContainer. Pemasangan bersifat transaksi: kalau gagal di tengah, microG tetap dipakai.
- [ ] Ganti mode: microG dan `orata-push` dihentikan, lalu aplikasi diberi tahu untuk mendaftar ulang token push. Menghapus Google Play mengembalikan microG.
- [ ] Aplikasi dari Play Store memakai jalur P4-16. Muncul di Start Menu seperti aplikasi lain.
- **Bukti:** tes dengan server tiruan untuk hash salah, tanda tangan salah, unduhan terputus, dan zip berbahaya. Alur lengkap diuji manual.

### Gate Fase 6

- [ ] **AC 1:** hasil 100 aplikasi F-Droid acak dipublikasikan per aplikasi.
- [ ] **AC 2:** satu aplikasi Flutter, satu React Native, dan satu game 2D arm64 bisa dipakai.
- [ ] **AC 3:** semua FR, SEC, dan PERF berstatus lolos atau punya alasan tertulis.
- [ ] **AC 4:** kalau P6-08 lanjut, Google Play terpasang lewat satu tombol dan satu aplikasi gratis bisa dipasang darinya. Paket yang tidak cocok ditolak tanpa merusak microG.

## 13. Fase 7: Gaming

**Tujuan:** game bisa dimainkan dengan keyboard, mouse, atau gamepad, dan game 3D merender lewat GPU.
**Prasyarat:** gate Fase 6. Game arm64 butuh translator (P6-02), dan OpenGL ES dasar dari P6-03.

**ADR:** 0038 pemetaan input, 0039 Vulkan di dalam AppContainer.

### Milestone 7A: Kontrol

**P7-01 Pemetaan keyboard dan mouse (L)**
- [ ] Tombol ke sentuh, tahan, dan geser; WASD ke joystick layar; mouse ke pandangan kamera dengan penguncian kursor dan cara keluar yang jelas.
- [ ] Editor tata letak di atas window aplikasi, disimpan per package di broker.
- [ ] Satu tombol fisik menghasilkan satu aksi. Tidak ada makro atau autoclicker ([[PRD]], otomasi untuk bot di luar cakupan).

**P7-02 Gamepad (M)**
- [ ] Pilih XInput atau GameInput. Pemetaan ke `KeyEvent`, sumbu `MotionEvent`, dan `InputDevice`.
- [ ] Pasang-cabut saat aplikasi jalan, beberapa pengontrol, dan getar. Hanya window yang fokus yang menerima input.

### Milestone 7B: Renderer

**P7-03 Vulkan (XL)**
- [ ] Lebih dulu buktikan driver Vulkan bisa dimuat di AppContainer tanpa kapabilitas baru. Kalau tidak, berhenti dan tanya.
- [ ] Loader Vulkan Android di atas `vulkan-1.dll`, ekstensi `VK_KHR_android_surface` ke surface milik OrataPlay, serta `SurfaceView`.
- [ ] Panggilan dari library arm64 lewat translator diteruskan dengan benar.

**P7-04 OpenGL ES untuk 3D (L)**
- [ ] Ukur frame time di game 3D, pilih backend ANGLE (D3D11 atau Vulkan), dan tutup celah ekstensi serta kompresi tekstur yang dipakai.

### Gate Fase 7

- [ ] **AC 1:** satu game sentuhan dimainkan penuh dengan pemetaan keyboard dan mouse, dan pemetaannya tersimpan.
- [ ] **AC 2:** satu game dimainkan dengan gamepad, termasuk stik analog dan getar.
- [ ] **AC 3:** satu aplikasi Vulkan dan satu game 3D OpenGL ES berjalan di tiga vendor GPU, frame time dilaporkan.
- [ ] **AC 4:** sandbox tidak dilonggarkan.

## 14. Pelacakan requirement

### Fungsional

| ID | Task | Gate |
| --- | --- | --- |
| FR-01 | P3-01, P3-03, P3-04 | 3 |
| FR-02 | P3-04 | 3 |
| FR-03 | P3-02, P3-04 | 3 |
| FR-04 | P3-01, P3-02 | 3 |
| FR-05 | P4-01 | 4 |
| FR-06 | P4-01, P4-02 | 4 |
| FR-07 | P4-04 | 4 |
| FR-08 | P4-03 | 4 |
| FR-09 | P4-04 | 4 |
| FR-10 | P4-04 | 4 |
| FR-11 | P4-05 | 4 |
| FR-12 | P4-08 | 4 |
| FR-13 | P3-07 | 3 |
| FR-14 | P4-07 | 4 |
| FR-15 | P6-06 | 6 |
| FR-16 | P3-09, P3-10 | 3 |
| FR-17 | P4-09 | 4 |
| FR-18 | P4-10 | 4 |
| FR-19 | P3-11 | 3 |
| FR-20 | P4-11 | 4 |
| FR-21 | P2-01, P4-12 | 4 |
| FR-22 | P2-01, P4-13 | 4 |
| FR-23 | P4-15 | 4 |
| FR-24 | P4-14 | 4 |
| FR-25 | P4-16 | 4 |
| FR-26 | P6-08, P6-09 | 6 |
| FR-27 | P7-01 | 7 |
| FR-28 | P7-02 | 7 |
| FR-29 | P6-03, P7-03, P7-04 | 7 |

### Keamanan

| ID | Dibangun di | Dibuktikan dengan |
| --- | --- | --- |
| SEC-01 | P1-02, P1-03 | Tes job object dan AC 3 Fase 1 |
| SEC-02 | P1-02, P1-04, P3-11 | Program penyerang P1-05, diperluas di P3-11 |
| SEC-03 | P1-02, P3-06, P4-09 | Program penyerang, diulang saat `reverse` aktif |
| SEC-04 | P3-02, P4-07 | Tes UI palsu yang mengirim keputusan tanpa pertanyaan |
| SEC-05 | P3-01 | Pemeriksaan pohon dependensi broker di CI |
| SEC-06 | P3-04 | Tes nama package berisi spasi, kutip, dan argumen |
| SEC-07 | P4-04 | Tes skema terlarang dan skema yang sudah dimiliki |
| SEC-08 | P3-01 | Korpus APK berbahaya dan fuzzing |
| SEC-09 | P1-06, P5-02, P6-02 | Tes proteksi halaman |
| SEC-10 | P3-09 | Tes alamat listen, status default, dan pencabutan kunci |
| SEC-11 | P3-09, P3-10, P4-09, P4-10 | Tes aksi debug ke aplikasi non-debuggable |
| SEC-12 | P3-11, P4-11 | Program penyerang yang membaca semua folder storage bersama, langsung dan lewat broker |
| SEC-13 | P4-12, P4-13 | Tes APK dengan package name aplikasi bawaan, dan tes Settings mengubah izin tanpa persetujuan |
| SEC-14 | P4-14 | Tes APK dengan package name GMS, dan tes API Play Integrity selalu menjawab error |
| SEC-15 | P4-15 | Program penyerang yang meminta pesan dan token aplikasi lain, pemeriksaan isi log, dan tes tanpa koneksi saat tidak ada pendaftar |
| SEC-16 | P6-09 | Tes paket dengan hash, tanda tangan, atau isi yang salah, dan pemeriksaan bahwa skrip di zip tidak dijalankan |

### Performa

| ID | Mulai diukur | Wajib di |
| --- | --- | --- |
| PERF-01 | Fase 1 | Gate 4 |
| PERF-02 | Fase 2 | Gate 4 |
| PERF-03 | Fase 2 | Gate 4 (3 detik), Gate 5 (1,5 detik) |
| PERF-04 | Fase 3, sebagai garis dasar | Gate 5 |
| PERF-05 | Fase 2 | Gate 4 |
| PERF-06 | Fase 1 | Gate 4 |
| PERF-07 | P4-15 | Gate 4 |

Setiap pengukuran mencatat mesin, versi, jumlah ulangan, median, dan persentil 95.

## 15. Strategi tes

| Lapisan | Isi | Kapan dijalankan |
| --- | --- | --- |
| Unit | Parser, opcode, skema IPC, pemetaan errno | Setiap commit |
| Diferensial | JVM lawan interpreter, lalu interpreter lawan JIT | Setiap commit, versi panjang terjadwal |
| Stres GC | Seluruh program uji dengan GC di setiap alokasi | Terjadwal dan sebelum gate |
| Fuzzing | DEX, ZIP, binary XML, `resources.arsc`, IPC, protokol adb, pesan MCS | Singkat di CI, panjang sebelum gate |
| Serangan | Program penyerang P1-05 yang terus diperluas | Setiap perubahan broker atau sandbox, dan setiap gate |
| Integrasi Windows | Shell, window, IME, toast, Task Scheduler | Di mesin nyata, karena runner CI terbatas |
| Kompatibilitas | Aplikasi F-Droid dan `tests/apps/` | Mulai Fase 3, setiap gate |

Pada mesin nyata, tes yang menyentuh registry, Start Menu, atau Task Scheduler memakai nama khusus tes dan membersihkan dirinya sendiri.

## 16. Risiko teratas

| Risiko | Tanda awal | Tindakan |
| --- | --- | --- |
| Framework butuh terlalu banyak native method dan service | Angka inventaris P2-02 terus naik | Gate Fase 2. Jangan menambal dengan nilai palsu |
| Layout objek harus dirombak saat `core-oj` masuk | Kelas bootstrap berbeda jauh dari `core-oj` | C1, lalu uji pemuatan `core-oj` sedini mungkin begitu image ada |
| Build LineageOS gagal di RAM 32 GB | Proses build dihentikan karena memori | Kurangi paralelisme, tambah swap, atau pindah ke server |
| Interpreter terlalu lambat untuk boot framework | Start dingin di Fase 2 jauh dari 3 detik | Snapshot heap, atau usulkan memajukan JIT |
| Bug GC yang jarang muncul | Crash acak yang sulit diulang | Mode stres GC sejak P0-05 |
| JIT atau GPU terhalang AppContainer | Spike P1-06 gagal | Berhenti dan tanya. Sandbox tidak dilonggarkan |
| TLS register FS tidak stabil di Windows | Spike P5-05 gagal | Majukan translator ARM64 |
| Lisensi dependensi bermasalah | `cargo deny` menolak dependensi GPUI atau lainnya | Ganti dependensi, atau tanya |
| Settings bawaan butuh terlalu banyak service | Inventaris awal P4-13 jauh melebihi halaman FR-22 | Sembunyikan menu lain, dan kerjakan halaman minimum saja |
| Google mengubah atau memblokir protokol FCM tidak resmi | Check-in atau login MCS mulai ditolak | Ikuti perbaikan microG. Aplikasi tetap berjalan tanpa push |
| GMS asli tidak berjalan atau login ditolak Google | Spike P6-08 gagal di boot atau login | Batalkan P6-09. microG dan `PackageInstaller` tetap tersedia |
| Driver Vulkan tidak bisa dimuat di AppContainer | Uji awal P7-03 gagal | Berhenti dan tanya. Sandbox tidak dilonggarkan |
| Anti-cheat atau Play Integrity menolak OrataPlay | Game populer keluar saat dibuka | Catat sebagai tidak didukung. Tidak diakali |
| Lingkup melebar | Task tanpa FR, SEC, atau AC | Tolak, atau ubah PRD lebih dulu |

## Langkah berikutnya

1. Mulai Fase 2 dari P2-01.
2. Siapkan mesin build LineageOS, kalau belum selesai.
