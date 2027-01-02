---
tags: [log, fase-2]
tanggal: 2027-01-02
status: selesai
---

# IN-1 Keyboard

> [[Log Kerja]] · [[Plan input dan clipboard]]

## Sebelum

**Tujuan:** task IN-1 di [[Plan input dan clipboard]], di branch `in-1-keyboard` dari `p2-09-ninepatch`.

**Keputusan pemilik repo (2027-01-02):** kerjakan IN-1 sampai IN-6 berurutan, commit tiap task. Itu juga menjawab dua keputusan di plan: IN-3 dan IN-4 dikerjakan sekarang.

**Rencana:** `KeyCharacterMap` di VM (peta US, ditambah karakter dari layout Windows yang dikirim host bersama tombolnya), `KeyEvent` native, peta virtual-key lengkap, meta state dan pengulangan.

**Belum diketahui:** apakah `TextView` bisa memasukkan huruf dari `KeyEvent` tanpa native atau service tambahan.

## Sesudah

**Hasil:**

- 17 native `KeyCharacterMap` dan `KeyEvent` di `keyboard.rs` (peta US), nama 341 keycode di `keycodes.rs`.
- Tombol membawa huruf dari layout Windows, scan code, dan tanda pengulangan (protokol IPC versi 8). `EditText` memasukkan hurufnya dari `KeyEvent`, seperti keyboard fisik di Android.
- `keys.rs`: tanda baca, numpad, Insert, Win, kunci, media, dan sisi kanan. Alt sampai ke aplikasi; Alt+F4 dan Alt+Spasi tetap milik Windows. Escape yang tidak dipakai menjadi Back.
- Lulus: tes window (termasuk mengetik lewat tombol), program `core-oj` termasuk `Launch`, tes unit, clippy.

**Temuan:**

- `nativeGetMappedKey` mengembalikan 0 (`KEYCODE_UNKNOWN`) dan `nativeGetKeyboardType` mengembalikan `NUMERIC`. Keduanya diperbaiki.
- Image di `~/android/orata-image` (WSL) diekstrak sebelum `compatconfig` ikut disalin, sehingga aplikasi contoh crash di `WindowExtensionsHelper`. Perlu diekstrak ulang; tes di sini memakai ekstraksi sementara.
- `WM_KEYUP` buatan tes tanpa bit "dilepas" membuat `WM_CHAR` kedua.

**Belum diuji:**

- Perbandingan dengan emulator API 37 (AVD API 37 belum ada).
- Layout non-US dan dead key di window sungguhan; hanya tes unit.
- Karakter `alt` dari `Virtual.kcm` (misalnya Alt+C) tidak ada di peta.
