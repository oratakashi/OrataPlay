---
tags: [handbook, crate]
---

# Crate orata-sandbox

> [[Home]] · [[Arsitektur]] · [[0009-sandbox|ADR 0009]]

Semua urusan Windows untuk mengurung proses aplikasi: profil AppContainer, ACL folder data, job object, dan pewarisan handle. Juga pembukaan file untuk aplikasi, dan named pipe milik pengguna untuk instance tunggal broker.

## Pemakaian

- `DataRoot::create` menyiapkan `image`, `apps`, `state`, dan `logs`.
- `Profile::create` membuat atau membuka profil sebuah package name, dan `Profile::delete` menghapusnya.
- `DataRoot::app` membuat `code` dan `data` milik profil itu.
- `spawn` menjalankan exe di AppContainer. Anak hanya mewarisi handle yang diberikan, dan membukanya dengan `from_arg`.
- `Child` yang dibuang mematikan prosesnya.
- `open_beneath` membuka file di bawah sebuah folder tanpa mengikuti reparse point, dan `Child::give` menduplikasi handle-nya ke proses anak, yang membukanya dengan `from_value`. Lihat [[0011-akses-file|ADR 0011]].
- `PipeServer` dan `connect_pipe` membuat dan membuka pipe yang hanya bisa dipakai pengguna ini. Dipakai [[Crate orata-broker]].

Untuk IPC, buat dua `std::io::pipe`, berikan satu ujung masing-masing ke `spawn`, lalu pakai ujung sisanya di `Peer::accept` dari [[Crate orata-ipc]].

## Yang perlu diingat

- Exe dan semua yang dibacanya harus ada di folder yang memberi akses ke SID aplikasi, biasanya `code`.
- Memakai handle yang tidak sah mematikan proses anak, karena mitigasi handle ketat.
- Job melarang baca dan tulis clipboard, karena AppContainer saja tidak ([[0009-sandbox|ADR 0009]]).
- Anak tidak punya console, jadi `println!` di sana hilang.
- Kode JIT bisa dibuat di dalam AppContainer dengan mapping ganda. Caranya ada di [[0012-halaman-jit|ADR 0012]], dan belum ada API-nya di crate ini.
- Tesnya (`tests/sandbox.rs`) berjalan tanpa hak admin, memakai `%TEMP%`, dan membuat profil `dev.orata.sandboxtest.*` yang dihapus setelahnya. Satu program itu berperan sebagai broker dan sebagai aplikasi.

Rincian ACL dan mitigasi ada di [[0009-sandbox|ADR 0009]].
