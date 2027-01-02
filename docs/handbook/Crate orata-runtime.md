---
tags: [handbook, crate]
---

# Crate orata-runtime

> [[Home]] · [[Arsitektur]] · [[Crate orata-broker]] · [[Crate orata-vm]]

Proses aplikasi (P2-07). Dijalankan broker di AppContainer dengan `--ipc <masuk> <keluar>`, menjalankan `orata.AppMain`, dan melaporkan state activity ke broker.

## Letak file

Semua path diturunkan dari letak exe, di dalam folder data OrataPlay:

| Path | Isi |
| --- | --- |
| `apps\<paket>\code\` | exe dan `base.apk`, hanya dibaca |
| `apps\<paket>\data\` | data aplikasi, dan `runtime.log` berisi stderr |
| `image\` | hasil `extract.py`; `image\boot\` berisi boot classpath |

## Yang perlu diingat

- Proses ini tidak punya console, jadi `System.out` hilang. Stack trace ada di `runtime.log`.
- Sesudah activity resume, decor view digambar ke bitmap 360 x 640 dan dikirim ke window milik broker, sekali saja. `ViewRootImpl` tidak dipakai, jadi `invalidate` sesudahnya belum terlihat.
- Pesan dari broker ke aplikasi belum dipakai.
- `tests/launch.rs` menjalankan broker sungguhan dan menyalin image ke folder sementara. Butuh `ORATA_BOOT` dan `ORATA_SYSTEM`; CI melewatinya.
