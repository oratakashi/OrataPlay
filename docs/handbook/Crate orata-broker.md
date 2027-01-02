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
- Permintaan `Activity` menyimpan activity terakhir tiap proses. `app_exit` mencatatnya, dan tiap state dicatat sekali per proses (P2-07).
- Permintaan `Window` membuat window aplikasi lewat [[Crate orata-window]] dan menjawab dengan handle frame-nya; `Present` menggambar ulang. Permintaan `Window` berikutnya mengganti framenya sesudah resize. Input window diteruskan sebagai `BrokerEvent::Input`. Menutup window mematikan prosesnya (P2-09).
- `ClipboardRead` hanya dijawab selama window aplikasi itu fokus menurut `GetForegroundWindow`; `ClipboardWrite` tidak butuh fokus, seperti Android. Akses pertama tiap jenis dicatat (`clipboard_read`, `clipboard_denied`, `clipboard_write`) (IN-5).
- Permintaan `Open` dijawab dengan handle file di folder `data` milik peminta. Path-nya path Android, seperti `/data/data/<package>/x`. Aturannya di [[0011-akses-file|ADR 0011]].
- Skema pesan aplikasi, `AppRequest` dan `BrokerEvent`, ada di [[Crate orata-ipc]].

## Yang perlu diingat

- Aplikasi dijalankan dengan argumen `--ipc <masuk> <keluar>`, berisi handle pipe.
- Data ada di `%LOCALAPPDATA%\OrataPlay\`, log di `logs\broker.log`.
- `tests/broker.rs` menjalankan dirinya sendiri sebagai broker dan sebagai aplikasi, dengan nama pipe dan folder sendiri. Tes ini menunggu broker menganggur, jadi butuh puluhan detik. Fixture-nya di `tests/common/`.
- `tests/attacker.rs` adalah program penyerang: aplikasi jahat di bawah broker sungguhan. Setiap serangan punya kontrol positif di luar sandbox. Jalankan setelah mengubah broker atau sandbox, dan tambahkan serangan di sana saat ada jalan masuk baru.
- Program penyerang menaruh file berawalan `orata-attack-` di `Documents` dan folder Startup, membukanya, lalu menghapusnya. Tes internet menyambung ke `1.1.1.1:443` dan meresolusi `example.com`. Tanpa internet tes itu dilewati, kecuali di CI.

Aturan lengkapnya di [[0010-broker|ADR 0010]].
