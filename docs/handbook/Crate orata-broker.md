---
tags: [handbook, crate]
---

# Crate orata-broker

> [[Home]] · [[Arsitektur]] · [[0010-broker|ADR 0010]]

Proses tepercaya: satu instance per pengguna, tabel proses aplikasi, penerusan pesan antar aplikasi, dan akses file. Tanpa `unsafe`; urusan Windows ada di [[Crate orata-sandbox]].

## Isi

- `run` menjadi instance utama atau meneruskan argumen ke yang sudah ada. Perintah dijalankan `handler` milik pemanggil.
- `Apps::start`, `stop`, dan `send` adalah yang bisa dilakukan sebuah perintah.
- `orata-broker.exe` belum mengenal perintah apa pun.
- Permintaan `Open` dijawab dengan handle file di folder `data` milik peminta. Path-nya path Android, seperti `/data/data/<package>/x`. Aturannya di [[0011-akses-file|ADR 0011]].
- Skema pesan aplikasi, `AppRequest` dan `BrokerEvent`, ada di [[Crate orata-ipc]].

## Yang perlu diingat

- Aplikasi dijalankan dengan argumen `--ipc <masuk> <keluar>`, berisi handle pipe.
- Data ada di `%LOCALAPPDATA%\OrataPlay\`, log di `logs\broker.log`.
- `tests/broker.rs` menjalankan dirinya sendiri sebagai broker dan sebagai aplikasi, dengan nama pipe dan folder sendiri. Tes ini menunggu broker menganggur, jadi butuh puluhan detik.

Aturan lengkapnya di [[0010-broker|ADR 0010]].
