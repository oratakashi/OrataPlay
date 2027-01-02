---
tags: [handbook, crate]
---

# Crate orata-ipc

> [[Home]] · [[Arsitektur]] · [[0008-protokol-ipc|ADR 0008]]

Protokol antara broker dan proses lain: framing, handshake versi, permintaan dan balasan, event satu arah, batas waktu, dan pembatalan. Tanpa `unsafe` dan tanpa akses OS. Transportnya dua pipe anonim, lihat [[Crate orata-sandbox]].

## Pemakaian

- Broker memanggil `Peer::accept`, aplikasi `Peer::connect`, dengan `Read` dan `Write` apa pun. Keduanya mengembalikan `Peer` (sisi kirim) dan `Receiver<Message>`.
- `Peer::request` menunggu balasan, `Peer::call` mengembalikan `Call` yang bisa dibatalkan, `Peer::event` satu arah.
- `Request` dijawab dengan `reply` atau `reject`. Dibuang tanpa dijawab berarti ditolak.
- `Message::Closed` membawa alasan sambungan berakhir, untuk log.
- Skema pesan aplikasi ada di `AppRequest` dan `BrokerEvent`. Pengirim diisi broker, bukan aplikasi.
- `ClipboardRead` dan `ClipboardWrite` membawa teks paling besar `CLIPBOARD_LIMIT` (512 KiB) (IN-5).
- `encode_frame` dan `read_frame` bisa dipakai tanpa `Peer`, seperti pada pipe instance tunggal di [[Crate orata-broker]].

## Yang perlu diingat

- Penerima pesan harus terus dibaca, atau dibuang. Kalau dibiarkan penuh, balasan juga tertahan.
- `Busy` berarti lawan tidak membaca. Broker sebaiknya memutusnya.
- Thread pembaca baru selesai setelah transport ditutup.

Angka batas dan format frame ada di [[0008-protokol-ipc|ADR 0008]]. Fuzz target-nya `ipc_decode`, lihat [[Fuzzing]].
