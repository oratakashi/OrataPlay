---
tags: [handbook, crate]
---

# Crate orata-vm

> [[Home]] · [[Arsitektur]] · [[Crate orata-dex]]

Class linker, heap, GC, interpreter, dan CLI pengembangan. Yang sudah ada: class linker, urutan inisialisasi, heap dan GC, interpreter, exception, monitor, thread, `VarHandle`, serta perintah `run`, `disasm`, dan `natives`.

`Character.getType` dan arah teks memakai crate `unicode-general-category` dan `unicode-bidi`.

## Class linker

```rust
let mut linker = Linker::new(&[boot])?;
let app = linker.add_loader(Linker::BOOT, &[dex])?;
let main = linker.load_class(app, "Ldemo/Main;")?;
```

| Modul | Isi |
| --- | --- |
| `linker` | Memuat kelas, loader induk lebih dulu, hasil (termasuk gagal) di-cache |
| `layout` | Offset field menurut [[0001-layout-objek|ADR 0001]] |
| `vtable` | Vtable, tabel interface, default dan miranda method |
| `resolve` | Resolusi field dan method, aturan akses, `select_method` untuk invoke |
| `modifiers` | Access flag yang tidak sah, di luar yang sudah ditolak [[Crate orata-dex]] |
| `init` | JLS 12.4.2. Menjalankan `<clinit>` dan menunggu thread lain disediakan lewat `InitHost` |
| `native` | Registry native method. Yang belum ada dicatat dengan nama lengkap |

Kegagalan dikembalikan sebagai `LinkError` berisi jenis exception Java. Linker tidak memakai rekursi untuk hierarki kelas.

## Heap dan GC

```rust
let mut vm = Vm::new(linker, HeapConfig::default())?;
vm.scope(|vm| {
    let node = vm.new_object(class)?;
    vm.set_field(node, field, Value::Int(1))
})?;
```

Kode di luar crate memegang `Handle`, yang menjadi root selama `scope`-nya hidup. Referensi yang harus bertahan lebih lama disimpan dengan `vm.global`.

| Modul | Isi |
| --- | --- |
| `region` | Reservasi dan commit memori OS, serta pemetaan berkas DEX boot ([[0014-dex-boot-dipetakan|ADR 0014]]). Satu-satunya `unsafe` |
| `heap` | Halaman 32 KiB per kelas ukuran, objek besar, sweep |
| `gc` | Mark, reference, finalizer, menurut [[0002-gc|ADR 0002]] |
| `vm` | Objek, array, string, field, objek `Class`, handle |

`HeapConfig { stress: true, .. }` menjalankan GC di setiap alokasi dan mengisi memori bekas dengan pola. Pakai mode ini untuk tes yang menyentuh objek.

## Interpreter

```rust
let main = vm.linker_mut().load_class(app, "Ldemo/Main;")?;
let result = vm.run(main, "answer", "()J", &[])?;
```

`run` menjalankan method static di thread Java utama, menunggu semua thread non-daemon, lalu mengembalikan hasilnya. Exception yang tidak tertangkap menjadi `RunError::Uncaught` berisi stack trace. Exception di thread lain ditulis ke stderr.

| Modul `interp` | Isi |
| --- | --- |
| `mod` | Loop `match` atas opcode, frame menurut [[0004-frame-interpreter|ADR 0004]], invoke, field, array, handler exception |
| `arith` | Aritmetika, konversi, dan `cmp` |
| `throw` | Membuat exception, stack trace, `ExceptionInInitializerError` |
| `monitor` | Thin lock, monitor penuh, identity hash |
| `lang` | Native milik [[#Kelas bootstrap|core library mini]]: string, angka, stdout, array, `System.exit` |
| `handles` | `invoke-polymorphic` ke `VarHandle` dan pembuatannya ([[0007-method-handle-ditunda|ADR 0007]]) |
| `thread` | Lock VM, safepoint, `wait`/`notify`, `sleep`, `join`, interupsi ([[0003-model-thread|ADR 0003]], [[0006-bangun-thread|ADR 0006]]) |

Method `native` yang didukung terdaftar di `natives()`. Yang belum ada dicatat dengan nama lengkap lalu melempar `UnsatisfiedLinkError`. Batas pemanggilan: 16 ribu frame per thread, dan 64 tingkat `<clinit>` bersarang.

Program pembanding JVM ada di `crates/orata-vm/tests/fixtures/interp`, dan yang khusus `VarHandle` di `fixtures/varhandle`. Setelah mengubah sumbernya:

```powershell
powershell -ExecutionPolicy Bypass -File crates/orata-vm/tests/fixtures/interp/make.ps1
```

## Kelas bootstrap

`java/bootstrap` berisi core library mini yang ditulis sendiri: sebagian `java.lang`, `java.io`, dan `java.util`. Hanya untuk tes: `orata-vm` tidak lagi membawanya, dan image `core-oj` tidak ada di CI. Batasnya:

- Yang dirujuk program uji tetapi belum ada diawali `!` di `crates/orata-vm/tests/fixtures/programs/jdk-refs.txt`. Memanggilnya melempar `NoSuchMethodError`.
- `String.split` hanya untuk pemisah satu karakter, `printStackTrace` tanpa baris frame, dan `getSimpleName` meleset untuk kelas anonim dan lokal.
- `new String(...)` dijalankan interpreter sebagai `String.create` berparameter sama.

Setelah mengubahnya:

```powershell
powershell -ExecutionPolicy Bypass -File java/bootstrap/build.ps1
```

Jawaban JVM untuk tes pemilihan method dibuat ulang dengan `crates/orata-vm/tests/fixtures/dispatch/make.ps1`.

## Program pembanding JVM

`fixtures/programs` berisi 50 program Java dan Kotlin beserta stdout dan exit code dari JVM. Tes `programs` menjalankannya dengan heap biasa, heap 4 MB, dan mode stres GC. Setelah mengubah program atau `kotlin-stdlib`:

```powershell
powershell -ExecutionPolicy Bypass -File crates/orata-vm/tests/fixtures/programs/make.ps1
```

Kalau daftar rujukan JDK berubah, jalankan tes sekali dengan `$env:ORATA_BLESS = '1'` lalu periksa bedanya. Benchmark ada di `fixtures/programs/bench`, hasilnya di [[Gate Fase 0]].

## CLI

```powershell
cargo run --release -p orata-vm -- run --boot java/bootstrap/bootstrap.dex crates/orata-vm/tests/fixtures/programs/java.dex Lambdas
```

`--data <folder>` memberi aplikasi folder data (lihat di bawah). `run` butuh boot classpath: `--boot <file.dex atau folder>` (boleh diulang, folder dibaca urut nama), atau env `ORATA_BOOT` kalau `--boot` tidak ada. Ia juga menerima `--heap-mb N`, `--trace` (setiap pemanggilan ditulis ke stderr), dan `--gc-stress`. Exit code-nya milik program; exception yang tidak tertangkap menjadi 1.

```powershell
cargo run -p orata-vm -- disasm crates/orata-dex/tests/fixtures/d8/d8-039.dex
```

`disasm` menampilkan bytecode semua method. Method yang tidak lolos pemeriksaan ditandai `# ditolak` dengan alasannya. Exit code 1 berarti file tidak bisa dibaca, 2 berarti salah pemakaian.

### Inventaris native

`orata-vm natives [--log <log>] <file.dex>...` menulis satu baris TSV per method `native`: `ada` atau `belum` di VM, dipanggil saat boot (`ya`, `-`, atau `?` tanpa log), lalu signature-nya. Log bisa berupa stderr biasa (native yang belum ada) atau `run --trace` (semua panggilan). Untuk seluruh image P2-01, jalankan dari root repo; tanpa argumen log, skrip mem-boot VM dengan image itu dan menandai semua panggilan sebelum `main` aplikasi:

```powershell
python tools/system-image/natives.py \\wsl.localhost\Ubuntu-24.04\home\oratakashi\android\orata-image tools/system-image/natives.tsv
```

### Boot classpath asli (P2-03)

Folder `boot` milik system image berisi DEX semua boot jar. Di atasnya ke-50 program uji Fase 0 memberi stdout dan exit code yang sama dengan JVM. CI tidak punya image, jadi jalur ini diuji lokal:

```powershell
$env:ORATA_BOOT = "\\wsl.localhost\Ubuntu-24.04\home\oratakashi\android\orata-image\boot"; cargo test -p orata-vm --test programs on_core_oj
```

Memuat semua boot jar memakan sekitar 0,6 detik per proses pada build release, dan 7 detik pada build debug.

Native-nya dibagi per berkas di `src/interp/`:

- `core.rs`: `Unsafe`, `String`, `Character`, `Class`, dan `Thread`.
- `reflect.rs`: `java.lang.reflect`. Akses (`private`, `final`) tidak diperiksa.
- `java.lang.reflect.Proxy` (P2-07): `generateProxy` menyusun kelas tanpa DEX lewat `Linker::define_proxy`, dengan konstruktor salinan dari `Proxy` dan method native yang diteruskan ke `Proxy.invoke` (`reflect.rs`). Anotasi `Throws` belum dibaca, jadi checked exception yang tidak dideklarasikan tidak dibungkus `UndeclaredThrowableException`.
- `java/framework/java/orata/Services.java` (P2-07): mengisi cache `ServiceManager` untuk `activity`, `activity_task`, `package`, `window`, `display`, dan `input`. Tiap service adalah `Proxy` yang ditemukan lewat `queryLocalInterface`, jadi tidak ada transaksi Binder. Method yang belum ada dicatat dengan nama lengkap dan melempar `UnsupportedOperationException`.
- `java/framework/java/orata/AppMain.java` dan `ActivityManager.java` (P2-07): proses aplikasi menjalankan langkah `ActivityThread.main`, dan `attachApplication` dibalas dengan `bindApplication` yang asli. `handleBindApplication` berjalan penuh sampai `Application.onCreate` (tes `Launch`). Yang dibutuhkan di jalan: `orata.DisplayManager` (satu layar tetap), dan `NetworkSecurityConfigProvider` pengganti yang kosong sampai Fase 3.
- Activity (P2-07): `ActivityManager` mengirim `ClientTransaction` berisi launch lalu resume, jalur yang dipakai system server. Activity yang dijalankan adalah `<activity>` pertama di manifest. `Launch` selesai sesudah resume: activity memanggil `finish()`, jadi window tidak ditambahkan. `run --apk` memuat `classes*.dex` ke loader aplikasi.
- Compat change yang mati dibaca `ActivityManager` dari `compatconfig` di `system`, `system_ext`, dan `apex`, jadi `--system` juga butuh folder itu.
- `launch.rs`: jalur yang sama untuk `orata-vm run` dan [[Crate orata-runtime]]. Laporan state activity dari `IActivityClientController` diteruskan ke `Options::activity`.
- `graphics.rs` (P2-08, hanya Windows): `Bitmap` ARGB_8888, `Canvas.drawColor`, `drawRect` berisi penuh, dan warna serta anti-alias `Paint`, ukuran teks, lebar, ascent, descent, dan `drawText` dengan Roboto dari image (`Typeface` diabaikan), serta `save`, `restore`, `translate`, `scale`, `rotate`, `skew`, dan `clipRect`, metrik yang dipakai `TextView`, persegi bersudut bulat dan `ColorFilter` satu warna yang dipakai `Button`, decode gambar (`BitmapFactory` dari `byte[]` dan `ImageDecoder` dari resource) dan `drawBitmap`, `Matrix`, serta `MeasuredText` dan `LineBreaker` (pemotong baris greedy di `interp/lines.rs`, dipakai `StaticLayout`), di atas [[Crate orata-graphics]].
- Nine-patch (P2-09): `ImageDecoder` dari aliran aset dan `Canvas.drawPatch`; yang diskala belum didukung.
- `annotations.rs`: `Field.getAnnotation` dan `Method.getDefaultValue`. Anotasi kelas, method, dan parameter belum.
- `nodes.rs`: properti `RenderNode`. Native gambar lain (`Paint`, `Path`, `Matrix`, `VectorDrawable`) hanya memberi handle sampai P2-08.
- `files.rs` membaca `/system` dan `/apex` dari folder `--system` (hanya baca). `mapped.rs` melayani `FileChannel.map` dan `libcore.io.Memory` di atas file itu, sehingga data ICU dari image terbaca. Folder `--system` harus berisi `apex/com.android.i18n/etc/icu`, `system/etc`, dan `system/fonts`.
- `throw.rs` juga melayani `Throwable.nativeGetStackTrace`, sehingga `printStackTrace` dan `getStackTrace` jalan.
- `platform.rs`: `Runtime`, `Thread.holdsLock`, `System.mapLibraryName`, dan `SystemProperties` (P2-04). Properti disimpan di memori: identitas `OrataPlay` dan versi Android; `build.prop` image belum dibaca.
- `os.rs`: `VMRuntime`, identitas di `libcore.io.Linux`, dan `StringFactory`.
- `framework.rs`: `MessageQueue`, `SystemClock`, `Log` (ke stderr), `Trace` (mati), dan stub `Binder`/`Process` yang dipakai `Looper` (P2-05). Antrean yang menunggu melepas lock VM, jadi tidak memakai CPU.
- `parcel.rs`: `android.os.Parcel` (P2-05), dengan tata letak byte seperti Android. Binder dan file descriptor disimpan sebagai referensi objek dan menjadi root GC.
- `assets.rs`: native `ApkAssets`, `StringBlock`, dan `AssetManager` (P2-06) di atas [[Crate orata-apk]]. `run --system <folder image>` (atau `ORATA_SYSTEM`) menunjuk folder berisi `system/framework`, dan sekaligus menyisipkan kelas pengganti dari `java/framework` di depan boot classpath.
- `vsync.rs`: vsync untuk `DisplayEventReceiver` dari dalam `nativePollOnce`, dan input window ke `orata.Input` (P2-09).
- `input_channel.rs`: `InputChannel`, `InputEventSender`, `InputEventReceiver`, dan `InputQueue` (IN-3). Sepasang channel adalah dua antrean di dalam VM, dikirim dari `nativePollOnce` penerima. Tanpa batching, dan jalur input window tidak lewat sini.
- `motion.rs`: native `MotionEvent`, satu pointer tanpa riwayat.
- `Class.isInstance` dan `isAssignableFrom` milik `core-oj` diganti native VM di `linker.rs`: badan aslinya membaca `ifTable`, yang tidak diisi.
- `linker.rs` juga mengganti `Editor.startDragAndDrop` dengan native kosong: seret-pindah teks butuh `performDrag` dan `DragEvent`, yang belum ada.
- Tiap window punya bitmap sendiri (menurut nomor `BLASTBufferQueue`). Sesudah satu window menggambar, `orata.Input.compose` mengirim posisi semua window yang terlihat, dan `graphics.rs` menumpuknya menjadi satu frame.
- Mouse sampai ke aplikasi sebagai `SOURCE_MOUSE`, dan teks yang diketik lewat `InputConnection.commitText`. Toast diabaikan. Teks clipboard dibagi dengan Windows lewat `Options::clipboard`; isi lain tinggal di aplikasi, dan tanpa host (`orata-vm run`) semuanya di dalam aplikasi (`orata.Services`, IN-5). Perubahan dari luar baru diberitahukan ke listener saat window mendapat fokus lagi.
- `Unsafe.park` bangun sendiri tiap 1 ms; `unpark` tidak berbuat apa-apa.
- `xml_block.rs`: native `XmlBlock` untuk `XmlResourceParser`, di atas `Block` milik `orata-apk`.
- `regex.rs`: `java.util.regex` di atas `fancy-regex` (P2-07). Perbedaan dengan ICU ditulis di kepala file.
- `fonts.rs`: native pembuat font dan `Typeface`. Hanya susunannya yang disimpan; berkas font belum dibaca (P2-08).
- `theme.rs`: style dan tema, serta `nativeApplyStyle`, `nativeResolveAttrs`, dan `nativeRetrieveAttributes` dengan urutan pencarian AOSP.
  `overlay.tsv` di sebelahnya mengganti string bernama LineageOS (dicocokkan menurut package dan nama, berlaku untuk semua locale). Teks legal LineageOS sengaja tidak diganti. Tes `lineage_names_are_all_replaced` memeriksa image kalau `ORATA_SYSTEM` diisi; tambahkan barisnya kalau image baru membawa nama lain.
- `asset_files.rs`: `AssetManager.open`, `openNonAsset`, dan `list`. `run --apk <file>` memetakan satu APK ke `/data/app/base.apk`; path lain di luar folder image ditolak.
- `files.rs`: file di `libcore.io.Linux` dan `java.io` (P2-04), dengan errno Linux. Lihat bagian di bawah.
- `charset.rs`: pengganti ICU4C untuk enam charset standar Java.

`run --data <folder>` menjadikan folder itu `/data/data/app`, sekaligus folder kerja aplikasi. Tanpa opsi itu semua akses file gagal dengan `EACCES`, begitu juga path di luar folder itu, `..`, dan nama yang tidak sah di NTFS. VM masih membuka file sendiri; di sandbox pembukaan harus lewat broker ([[0011-akses-file|ADR 0011]]), yang belum disambungkan.

`Unsafe` menolak offset di luar objek dengan `IllegalArgumentException` (ART tidak memeriksanya). API yang tidak ada di core library mini diuji oleh `platform_programs_on_core_oj` dengan program di `tests/fixtures/core`; jawaban JVM-nya dibuat ulang dengan `make.ps1` di folder itu, sedangkan `Props.txt`, `Loop.txt`, `Parcels.txt`, `Pipa.txt`, `Res.txt`, `Xml.txt`, `Theme.txt`, dan `App.txt` ditulis tangan.

API tersembunyi yang harus di-`extends` diberi stub kompilasi di `tests/fixtures/core/stubs`; stubnya tidak ikut masuk `core.dex`.

Banyak yang masih stub dan ditandai `shortcut:`, di antaranya anotasi kelas dalam, konstanta `OsConstants`, dan file sungguhan.

## Rancangan

[[0001-layout-objek|layout objek]], [[0002-gc|GC]], [[0003-model-thread|thread]], [[0004-frame-interpreter|frame]], [[0005-dex-tidak-valid|DEX tidak valid]], [[0006-bangun-thread|bangun thread]], dan [[0007-method-handle-ditunda|VarHandle]].

Tes `workspace_policy` di crate ini menegakkan aturan repo: larangan `unsafe`, lint bersama, dan tautan dokumen. Lihat [[Alur Kerja]].
