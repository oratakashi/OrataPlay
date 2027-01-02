---
tags: [handbook]
---

# Arsitektur

> [[Home]] · Sumber: [[PRD#3. Arsitektur]] · Keputusan: [[ADR]]

## Gagasan utama

Broker adalah satu-satunya proses tepercaya. Semua yang menyentuh data dari APK berjalan di AppContainer, termasuk parser DEX.

```mermaid
flowchart TD
  shell[Start Menu, .apk, toast] --> broker[orata-broker]
  broker --> ui[orata-ui]
  broker --> installd[orata-installd]
  broker --> adbd[orata-adbd]
  broker --> push[orata-push]
  broker --> a[orata-runtime: app A]
  broker --> b[orata-runtime: app B]
```

## Yang sudah ada

| Crate | Status | Catatan |
| --- | --- | --- |
| [[Crate orata-dex]] | Parser, decoder, dan pemeriksaan method | Tanpa `unsafe`, tanpa akses OS |
| [[Crate orata-dex-testkit]] | Lengkap untuk kebutuhan sekarang | Hanya untuk tes |
| [[Crate orata-vm]] | Class linker, heap, GC, interpreter, thread, `VarHandle`, dan CLI `run` serta `disasm` | Core library dari system image lewat `--boot`, resource framework lewat `--system`; `java/bootstrap` hanya untuk tes |
| [[Crate orata-apk]] | Pembaca ZIP, binary XML, dan `resources.arsc` | Belum ada signature dan ekstraksi |
| [[Crate orata-ipc]] | Framing, handshake, permintaan, event, batas, dan pembatalan | Transportnya dua pipe anonim. Skema baru untuk pesan antar aplikasi |
| [[Crate orata-sandbox]] | AppContainer, ACL folder, job object, dan pewarisan handle | Dipakai broker; `orata-vm` memakai daftar nama perangkatnya |
| [[Crate orata-broker]] | Instance tunggal, siklus hidup proses, pesan antar aplikasi, akses file, state activity, dan log | Binary-nya belum punya perintah |
| [[Crate orata-graphics]] | Gambar 2D di atas Skia CPU | Warna, persegi, teks satu baris, transformasi, clip, gambar, dan teks beberapa baris; path belum |
| [[Crate orata-runtime]] | Proses aplikasi di AppContainer: VM, framework, dan laporan ke broker | `ViewRootImpl` menggambar ke window dan menerima input; belum ada perintah yang menjalankannya |
| [[Crate orata-window]] | Window Win32 milik broker dan frame di memori bersama | Bisa di-resize; mouse, keyboard, dan bentuk kursor |

Crate lain dibuat saat fasenya tiba, sesuai [[Plan]].

## Perjalanan sebuah file DEX

1. `orata-dex` memeriksa struktur file dan menolak yang rusak. Aturannya di [[0005-dex-tidak-valid|ADR 0005]].
2. `orata-dex` memeriksa instruksi setiap method sekali, sebelum eksekusi pertamanya.
3. Class linker di `orata-vm` membuat kelas dengan layout dari [[0001-layout-objek|ADR 0001]].
4. Interpreter menjalankan method di frame dari [[0004-frame-interpreter|ADR 0004]], di thread dari [[0003-model-thread|ADR 0003]].
5. GC dari [[0002-gc|ADR 0002]] membersihkan objek yang tidak terpakai.

Langkah 3 dan 5 sudah ada. Pemanggilan langkah 2 dan seluruh langkah 4 masih rancangan.
