---
tags: [log]
tanggal: 2027-01-02
status: berjalan
---

# P2-06 APK

> [[Log Kerja]] · [[Plan]]

## Sebelum

**Tujuan:** irisan pertama P2-06: crate `orata-apk` yang membaca ZIP dan binary XML.

**Rencana:**

1. APK contoh dibuat dengan `aapt2`, dan keluaran `aapt2 dump xmltree` disimpan sebagai pembanding.
2. Pembaca ZIP (central directory, stored dan deflate, dengan batas ukuran) dan parser binary XML, `#![forbid(unsafe_code)]`.
3. Tes terhadap keluaran `aapt2`, tes file rusak, dan target fuzzing.

**Dependensi baru:** `miniz_oxide` (MIT, Zlib, atau Apache-2.0) untuk inflate.

**Di luar irisan ini:** `resources.arsc`, signature, split, dan ekstraksi ke disk (P3-01).

## Sesudah

**Hasil:** `orata-apk` membaca ZIP dan binary XML. Keluarannya untuk manifest dan satu layout sama persis dengan `aapt2 dump xmltree`. File terpotong dan byte yang dirusak satu per satu tidak membuat panic. Target fuzzing `apk_parse` ditambahkan ke CI.

**Temuan:** `aapt2` mencetak dimensi negatif sebagai angka tak bertanda (`-1px` jadi `16777215.000000px`); parser ini membacanya bertanda seperti Android. Karakter di luar BMP disimpan sebagai CESU-8.

**Belum diuji:** fuzzing tidak dijalankan lokal (berjalan di CI). Belum diuji pada APK besar dari aplikasi nyata.

## Irisan 2: resources.arsc

### Sebelum

**Tujuan:** membaca `resources.arsc` dan memilih nilai yang cocok dengan konfigurasi perangkat.

**Rencana:**

1. Resource contoh diperluas (locale, density, night, style dengan parent, array, plurals), lalu `aapt2 dump resources` disimpan sebagai pembanding.
2. Parser tabel di `orata-apk`, dan pemilihan konfigurasi mengikuti `ResTable_config` di AOSP (`ResourceTypes.cpp`).
3. Tes, file rusak, dan fuzzing.

**Di luar irisan ini:** tema dengan overlay, penggabungan resource framework dan aplikasi, dan native `AssetManager`.

### Sesudah

**Hasil:** `table` dan `config` di `orata-apk`. Dump tabel contoh sama persis dengan `aapt2 dump resources`, dan pemilihan nilai diuji untuk konfigurasi ponsel dan tablet.

**Dicoba pada `framework-res.apk`:** 271.782 entri terbaca dalam 0,3 detik (release), dan 2081 file binary XML terbaca tanpa gagal. Dari sini ketahuan tabelnya punya delapan chunk package dengan ID yang sama; sekarang digabung. Nilainya belum dibandingkan dengan `aapt2`.

**Batas:** tanpa data CLDR, pemilihan locale hanya menimbang bahasa, region persis, dan script yang tertulis. Pemilihan konfigurasi diuji dengan tes tulisan tangan, belum dibandingkan dengan perangkat Android.

**Belum dikerjakan:** tema dan overlay, penggabungan framework dan aplikasi, dan native `AssetManager`.

## Rencana sisa P2-06

Disusun setelah irisan 1 dan 2. Satu irisan satu commit, dan satu PR untuk seluruh P2-06.

Yang sudah ada: `orata-apk` membaca ZIP, binary XML, dan `resources.arsc`, serta memilih nilai menurut konfigurasi. Yang belum: framework belum bisa memakainya, karena sekitar 96 native di `android.content.res` (`ApkAssets` 12, `AssetManager` 56, `StringBlock` 5, `XmlBlock` 23) belum ada.

### Irisan 3: resource sistem

- `orata-vm` memakai `orata-apk`. Opsi `run` baru menunjuk folder image, supaya `/system/framework/framework-res.apk` dan resource LineageOS bisa dibuka.
- Native `ApkAssets`, `StringBlock`, dan bagian `AssetManager` untuk muat, konfigurasi, nilai, bag, dan nama. Konfigurasi dari `nativeSetConfiguration` diteruskan ke `Config`.
- **Bukti:** program Java membaca `Resources.getSystem()` (string, warna, dimensi, array, plurals), dan sampel nilai `framework-res` dicocokkan dengan `aapt2 dump resources`.
- **Diukur:** waktu dan memori membaca tabel. Kalau terlalu besar, pembacaan dibuat malas.

### Irisan 4: XML

- Native `XmlBlock` di atas parser yang ada.
- **Bukti:** `Resources.getXml` berjalan atas layout framework, dan urutan event serta atributnya cocok dengan `aapt2 dump xmltree`.

### Irisan 5: style dan tema

- Penggabungan style, parent, dan `?attr` di `orata-apk`, mengikuti `AttributeResolution.cpp` dan `Theme` di `AssetManager2.cpp`. Urutannya: atribut XML, style di XML, style default, lalu tema.
- Native `ApplyStyle`, `RetrieveAttributes`, `ResolveAttrs`, dan `Theme*`.
- **Bukti:** `obtainStyledAttributes` atas tema framework memberi nilai yang sama dengan hasil menelusuri `aapt2 dump` secara manual.

### Irisan 6: resource aplikasi

- APK aplikasi dimuat di samping framework dengan package ID `0x7f`, dan referensi silang antar keduanya jalan.
- Folder `assets/`: buka, baca, dan daftar.
- **Bukti:** `contoh.apk` dibaca lewat `AssetManager`, termasuk style yang parent-nya milik framework.

### Irisan 7: overlay nama

Keputusan di [[P2-01 System image]]: nama LineageOS di `Settings.apk` (68 string) dan `org.lineageos.platform-res.apk` (258 string) diganti lewat overlay resource di P2-06, tanpa patch source dan build ulang.

- Overlay milik OrataPlay yang menimpa string berdasarkan nama resource, dimuat di atas resource aslinya.
- **Bukti:** nilai yang dibaca lewat `AssetManager` tidak lagi memuat nama LineageOS.

### Ditunda, kalau disetujui

- Overlay RRO bawaan (idmap) dari partisi `product`. Ini berbeda dari overlay nama di irisan 7. Nilai framework yang diganti overlay akan berbeda dari perangkat LineageOS.
- Data CLDR untuk pemilihan locale.
- Chunk di balik feature flag, dan package dinamis (shared library).
- Akses APK lewat broker, bersama utang akses file P2-04.

### Risiko

- `OverlayConfig` dan `DisplayMetrics` saat `Resources.getSystem()` mungkin memanggil native atau service yang belum ada. Baru ketahuan saat irisan 3 dijalankan.
- Tema bergantung pada urutan gabung yang rinci; salah sedikit hanya terlihat di tampilan, yang baru ada di fase berikutnya.

## Irisan 3: resource sistem

### Sebelum

Rencana di atas disetujui user.

**Tujuan:** `Resources.getSystem()` membaca nilai dari `framework-res.apk`.

**Rencana:** program uji `Res` untuk menemukan native yang kurang, opsi `run --system <folder image>`, lalu native `ApkAssets`, `StringBlock`, dan `AssetManager` di `orata-vm` di atas `orata-apk`. Nilai dicocokkan dengan `aapt2 dump resources`, dan waktu serta memori membaca tabel diukur.

**Belum diketahui:** native atau service lain apa yang diminta `Resources.getSystem()`.

### Sesudah

**Hasil:** `Resources.getSystem()` jalan di VM: string, warna, dimensi, integer, boolean, array, nama, `getIdentifier`, dan `NotFoundException`. Nilai program `Res` dicocokkan dengan `aapt2 dump resources framework-res.apk`.

**Ukuran:** memori puncak (working set) proses `Res` 154 MB dan 0,84 detik, dibanding 97 MB dan 0,75 detik untuk program tanpa resource. Dengan tabel yang dibaca seluruhnya di depan angkanya 207 MB dan 1,07 detik, jadi `table` diubah menjadi malas. PERF-02 (private memory, 150 MB) belum diukur dengan benar.

**Kelas pengganti:** `java/framework` berisi `OverlayConfig` yang tidak memindai overlay. Aslinya menghitung sidik jari partisi dengan `MessageDigest`, yang menarik Conscrypt beserta native kriptonya.

**Temuan:**

- `getQuantityString` belum jalan: `PluralRules` memakai `java.util.regex`, dan native regex (`com.android.icu.util.regex`) belum ada sama sekali.
- `Class.getDeclaredClasses` mengembalikan daftar kosong, karena anotasi DEX belum dibaca.

**Belum dikerjakan:** bag belum digabung dengan parent-nya, span teks diabaikan, dan locale selain bawaan belum diuji lewat `AssetManager`.

## Irisan 4: XML

### Sebelum

**Tujuan:** `Resources.getXml` dan layout framework bisa dibaca lewat `XmlResourceParser`.

**Rencana:** parser binary XML di `orata-apk` dipecah menjadi deret event yang menyimpan indeks string (yang diminta `XmlBlock`), pohon `Document` dibangun di atasnya, lalu native `XmlBlock`, `nativeOpenXmlAsset`, dan `nativeOpenXml`. Perilakunya mengikuti `android_util_XmlBlock.cpp` dan `ResXMLParser`. Program uji `Xml` mencetak event sebuah layout, dicocokkan dengan `aapt2 dump xmltree`.

### Sesudah

**Hasil:** `Resources.getXml` jalan: nama, kedalaman, nomor baris, dan atribut `simple_list_item_1` dan `simple_list_item_2` cocok dengan `aapt2 dump xmltree`.

**Ikut berubah:** `zip::Archive` sekarang membaca lewat seek (`Archive::new`), karena `nativeOpenXml` membuka entri setelah APK dimuat dan menyimpan 38 MB per APK tidak masuk akal.

**Belum dikerjakan:** feature flag di XML diabaikan. `XmlBlock` dari byte array (`nativeCreate`) dan atribut `class`/`style` belum punya program uji.

## Perbaikan temuan fuzzing (PR 24)

### Sebelum

Job `fuzz` gagal: `attempt to add with overflow` di `table.rs`, dari offset tipe di header package.

### Sesudah

Offset dijumlahkan tanpa meluap. Tes `extreme_fields_never_panic` menimpa tiap kata 32-bit dengan nilai ekstrem; tes itu mereproduksi panic-nya sebelum diperbaiki.

## Irisan 5: style dan tema

### Sebelum

**Tujuan:** `obtainStyledAttributes` dan tema framework jalan, jadi atribut layout seperti `?android:attr/textColorPrimary` teresolusi.

**Rencana:** bag digabung dengan parent-nya, native tema (`ApplyStyle`, `GetAttribute`, `Copy`, `Rebase`), lalu `nativeApplyStyle`, `nativeResolveAttrs`, dan `nativeRetrieveAttributes` dengan urutan pencarian `AttributeResolution.cpp`: atribut XML, style dari XML, style bawaan, lalu tema. Program uji `Theme` dicocokkan dengan `aapt2 dump resources`. Branch `p2-06-tema`, dari `main` setelah PR 24.

### Sesudah

**Hasil:** tema framework jalan: `resolveAttribute`, `obtainStyledAttributes` dari style, dari XML, dan dari style bawaan, `obtainAttributes`, serta salin tema. Nilai program `Theme` cocok dengan `aapt2 dump resources`. Bag sekarang digabung dengan parent-nya.

**Ikut ditambah:** `VMRuntime.newNonMovableArray` dan `addressOf`, yang dipakai `TypedArray`. Alamat yang diterima balik diperiksa: harus `int[]` hidup.

**Ukuran:** program `Theme` 122 MB puncak (working set), 0,52 detik.

**Belum dikerjakan:** tema tidak pernah dibebaskan, cookie tidak dipetakan ulang saat tema disalin antar `AssetManager`, dan `resolveAttributes` serta `rebase` belum punya program uji.

## Irisan 6: resource aplikasi dan `assets/`

### Sebelum

**Tujuan:** aplikasi membaca resource miliknya sendiri (package 0x7f, termasuk style yang parent-nya framework) dan file di `assets/`.

**Rencana:** `run --apk <file>` memetakan satu APK ke `/data/app/base.apk`; path lain di luar image tetap ditolak. Native aset (`open`, `openNonAsset`, `list`, `read`, `seek`) mengikuti `android_util_AssetManager.cpp`. APK tanpa `resources.arsc` tetap bisa dibuka. Program uji `App` memakai APK contoh buatan `aapt2`.

### Sesudah

**Hasil:** `run --apk` jalan: string, array, dimensi, style dengan parent framework, atribut buatan aplikasi, layout, serta `open`, `list`, dan baca aset. Diuji program `App` di atas `fixtures/app/app.apk`.

**Temuan:** `aapt2 -A` di Windows menulis `\` di nama entri aset, jadi fixture memasukkan aset lewat `jar`.

**Belum dikerjakan:** isi aset dimuat utuh ke memori, `openFd` tidak ada, dan `run` belum memuat `classes.dex` dari APK.

## Irisan 7: overlay nama

### Sebelum

**Temuan:** angka "68 dan 258" dari [[P2-01 System image]] adalah jumlah nilai lintas locale. Nama resource yang terlihat pengguna hanya 10: 1 di `Settings.apk` dan 9 di `org.lineageos.platform-res.apk`. Nilai `config_*` berisi nama kelas, bukan teks.

**Rencana:** daftar nama dan teks pengganti di `overlay.tsv`, dicocokkan berdasarkan nama saat APK dimuat, berlaku untuk semua locale. Tanpa APK overlay, supaya cookie di sisi Java tidak berubah. Satu tes memeriksa tidak ada string bernama LineageOS yang terlewat di image.

### Sesudah

**Hasil:** 10 string diganti menjadi OrataPlay. `Res` membacanya lewat `Resources.getSystem()`, dan tes `lineage_names_are_all_replaced` lulus terhadap image (`org.lineageos.platform-res.apk` dan `Settings.apk`).

**Akibat:** teks pengganti hanya bahasa Inggris, jadi 10 string itu tidak diterjemahkan di locale lain. Logo dan nama di gambar belum diperiksa.

P2-06 selesai dengan irisan ini.

## Judul legal dan kredit LineageOS

### Sebelum

**Diputuskan user:** yang berhubungan dengan legal LineageOS tetap memakai nama LineageOS, dan proyek memberi kredit ke mereka.

### Sesudah

`lineagelicense_title` tidak lagi diganti, jadi yang diganti tinggal 9 string. Kredit untuk LineageOS dan AOSP ditulis di `README.md` (baru) dan [[Home]]. [[PRD]] dan [[Plan]] menyebut pengecualian teks legal dan kredit.

