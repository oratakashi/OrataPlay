---
tags: [plan, fase-2]
tanggal: 2027-01-02
status: menunggu persetujuan
---

# Plan input dan clipboard

> [[Home]] · [[Plan]] · [[Plan native input dan clipboard]]

Cakupan: semua native method untuk keyboard (fisik dan layar), mouse, dan clipboard, beserta sisi host yang membuatnya berfungsi. P2-09 ditunda di branch `p2-09-ninepatch`.

## Keadaan sekarang

Dari `tools/system-image/natives.tsv`. "Ada" hanya berarti terdaftar di VM; sebagian masih stub kosong.

| Kelas | Ada | Belum | Catatan |
| --- | --- | --- | --- |
| `MotionEvent` | 43 | 9 | Satu pointer, tanpa riwayat |
| `KeyEvent` | 2 | 1 | `nativeKeyCodeToString` stub |
| `KeyCharacterMap` | 9 | 5 | Semua yang "ada" stub |
| `InputEventReceiver` | 3 | 5 | Stub; event disuntik lewat `ViewRootImpl.enqueueInputEvent` |
| `VelocityTracker` | 0 | 7 | Dipakai scroll dan fling |
| `MotionPredictor` | 0 | 5 | Opsional |
| `InputChannel` | 0 | 9 | Transport event Android |
| `InputEventSender` | 0 | 5 | Sisi pengirim |
| `InputQueue` | 0 | 4 | Dipakai `NativeActivity` |
| `NativeActivity.onInputQueue*` | 0 | 2 | NDK |
| `InputApplicationHandle`, `InputWindowHandle`, `SurfaceControl.nativeSetInputWindowInfo` | 0 | 3 | Sisi system server |

Total di tabel: 57 ada, 55 belum.

**Clipboard tidak punya native method.** Di Android ia service Binder (`IClipboard`), jadi yang ditambal adalah proxy di `orata.Services` dan broker. Begitu juga keyboard layar: `IInputMethodManager` dan `InputConnection`, semuanya Java.

## Urutan pengerjaan

Satu task satu branch. Tiap task selesai kalau tesnya lulus, inventaris diperbarui, dan klik atau ketik di window sungguhan diperiksa.

### IN-1 Keyboard fisik (M)

- [x] `KeyCharacterMap`: 14 native. Peta US bawaan di VM untuk `getCharacter`, `getDisplayLabel`, `getNumber`, `getMatch`, `getEvents`; sisanya (parcel, overlay, equals) sesuai satu peta itu.
- [x] Karakter untuk `KeyEvent.getUnicodeChar` mengikuti layout Windows yang aktif: host mengirim karakter bersama tombolnya. Sekarang view tanpa `InputConnection` dan game yang memakai `onKeyDown` tidak mendapat huruf.
- [x] `KeyEvent`: `nativeKeyCodeFromString`, `nativeKeyCodeToString`, `nativeNextId` yang unik.
- [x] `keys.rs`: tanda baca, numpad, Insert, Win, media. `WM_SYSKEYDOWN` supaya Alt sampai. Meta Caps/Num Lock dan sisi kanan, scan code, dan hitungan tombol berulang.
- **Bukti:** tabel tombol ke keycode dan karakter dibandingkan dengan emulator API 37.
- Status 2027-01-02: selesai ([[IN-1 Keyboard]]), kecuali pembandingan dengan emulator.

### IN-2 Mouse (M)

- [x] `VelocityTracker`: 7 native. Dari kode terlihat `ScrollView` akan memanggilnya saat diseret; belum dicoba, jadi tes ini ditulis lebih dulu.
- [x] `MotionEvent`: 9 native sisanya, plus riwayat (`nativeAddBatch`, `nativeGetHistorySize`) dan transformasi matrix untuk view yang diskalakan atau diputar.
- [x] Host: tombol kanan, tengah, back/forward; hover tanpa tombol ditekan; roda horizontal; meta state pada event mouse (Shift+klik, Ctrl+roda).
- [x] Kursor mengikuti `PointerIcon` (`IInputManager.setPointerIcon`), misalnya I-beam di kolom teks.
- [x] `MotionPredictor`: 5 native yang menjawab "prediksi tidak tersedia".
- **Bukti:** tes per sumbu dan tombol, dibandingkan dengan emulator.
- Status 2027-01-02: selesai ([[IN-2 Mouse]]), kecuali pembandingan dengan emulator.

### IN-3 Pipa event asli (L, perlu keputusan)

- [x] `InputChannel` (9), `InputEventReceiver` (8), `InputEventSender` (5), `InputQueue` (4).
- [x] `InputWindowHandle`, `InputApplicationHandle`, `nativeSetInputWindowInfo` (3): stub, karena posisi window diurus broker.

Jalur sekarang sudah bekerja tanpa ini. Gunanya: batching, urutan finish event, dan aplikasi yang memakai `InputEventReceiver` sendiri. **Rekomendasi:** kerjakan hanya kalau log aplikasi nyata memanggilnya. `NativeActivity` dan `InputQueue` menunggu NDK (Fase 5).

- Status 2027-01-02: selesai ([[IN-3 Pipa event]]), dikerjakan atas keputusan pemilik repo. Tanpa batching; `InputQueue` melaporkan event selesai tanpa ditangani sampai NDK ada.

### IN-4 Keyboard layar dan IME (XL)

- [x] `IInputMethodManager`: `startInputOrWindowGainedFocus` menyimpan `InputConnection` dan `EditorInfo`, `showSoftInput` dan `hideSoftInput` diteruskan ke broker.
- [x] Host: IME Windows (`WM_IME_*` atau TSF) menjadi `setComposingText` dan `commitText`, dengan posisi jendela kandidat mengikuti kursor.
- [x] Touch keyboard Windows muncul saat kolom teks difokus.
- [x] Protokol IPC: komposisi teks, dan tipe input (angka, password).
- **Bukti:** mengetik Jepang dan Mandarin (FR-11). Ini memajukan pekerjaan Fase 4.
- Status 2027-01-02: kode selesai ([[IN-4 IME]]); mengetik Jepang dan Mandarin belum diuji.

### IN-5 Clipboard (M)

- [x] `AppRequest` clipboard di `orata-ipc`; broker membaca dan menulis clipboard Windows (`CF_UNICODETEXT`; `CF_HTML` belum).
- [x] Broker menolak baca kalau window aplikasi itu tidak fokus (P4-06). Pemeriksaan di broker, bukan di aplikasi. Ukuran dibatasi.
- [x] `orata.Services`: method `IClipboard` yang sekarang lokal diteruskan ke broker, termasuk `clearPrimaryClip` dan listener perubahan.
- [ ] Gambar dan URI menunggu content provider.
- **Bukti:** salin-tempel dua arah dengan Notepad; tes serangan membaca tanpa fokus.
- Status 2027-01-02: selesai ([[IN-5 Clipboard]]), kecuali `CF_HTML` dan percobaan dengan Notepad.

### IN-6 Menu seleksi dan klik kanan (L)

- [x] Menu salin/tempel melayang dan menu klik kanan, dengan window yang menumpuk.
- [ ] Seret-pindah teks (`performDrag` dan `DragEvent`).
- [ ] Drawable vektor digambar; sekarang ikonnya kosong.
- Status 2027-01-03: menu selesai ([[IN-6 Menu seleksi]]); dua butir di atas belum.

## Saran urutan

IN-1, IN-2, IN-5, IN-6, IN-4, lalu IN-3 kalau perlu. Ctrl+C dan Ctrl+V sudah jalan di dalam aplikasi, jadi IN-5 bisa dipindah ke depan kalau salin-tempel dengan Windows paling mendesak.

## Keputusan yang ditunggu

1. IN-3: tunda sampai ada yang memakai (rekomendasi), atau kerjakan sekarang demi "semua native"?
2. IN-4: IME penuh sekarang, atau tetap di Fase 4?
