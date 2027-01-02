---
tags: [log, input]
tanggal: 2027-01-02
status: selesai
---

# IN-4 IME

> [[Log Kerja]] · [[Plan input dan clipboard]]

## Sebelum

Bagian ini ditulis sesudah kodenya, bukan sebelumnya.

**Tujuan:** IME Windows dan keyboard layar untuk kolom teks aplikasi.

**Rencana:** `InputConnection` view yang difokus diambil di sisi aplikasi (`orata.Input`), bukan dari `IRemoteInputConnection` milik service; host memakai IMM32.

**Belum diketahui:** apakah `InputPane` menampilkan keyboard layar untuk window Win32.

## Sesudah

**Hasil:**

- IPC versi 10: `Input::Compose` dan `Commit`, `AppRequest::TextInput` dan `SoftKeyboard`.
- Host: `WM_IME_*` diteruskan sebagai komposisi, IME dilepas di luar kolom teks dan di kolom angka atau sandi, kandidat mengikuti kursor, keyboard layar lewat `IInputPane2`.
- Aplikasi: `showSoftInput` dan `hideSoftInput` diteruskan; `startInputOrWindowGainedFocus` memberi tahu tipe input.
- Lulus: clippy, tes window (posisi kursor teks terkirim dan mengikuti ketikan).

**Belum diuji:**

- Mengetik Jepang dan Mandarin: komposisi IME tidak bisa dipalsukan dengan pesan window.
- Keyboard layar di perangkat layar sentuh.
- `InputConnection` dibuat dari view yang difokus; `WebView` dan editor yang mengandalkan `restartInput` belum diperiksa.
