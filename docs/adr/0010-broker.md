---
tags: [adr]
aliases: [ADR 0010]
---

# ADR 0010: Broker

- **Status:** Diterima
- **Tanggal:** 2027-01-01
- **Task:** P1-03

## Konteks

Broker adalah satu-satunya proses tepercaya, jadi harus tetap jalan apa pun yang dilakukan aplikasi. Harus ada satu per pengguna, dan tidak boleh tersisa saat tidak ada pekerjaan (PERF-06 di [[PRD]]).

## Keputusan

**Instance tunggal:** named pipe `\\.\pipe\OrataPlay-<SID pengguna>`. Instance pertama membuatnya dengan `FILE_FLAG_FIRST_PIPE_INSTANCE`, yang berikutnya menyambung, mengirim argumennya dalam satu frame `orata-ipc`, dan keluar dengan hasilnya. Kalau instance utama keluar sebelum membalas, pemanggil mencoba lagi dan bisa menggantikannya.

Pipe hanya memberi akses ke pengguna dan SYSTEM, jadi AppContainer tidak bisa membukanya. Klien memeriksa pemilik pipe, supaya argumen tidak sampai ke proses pengguna lain yang lebih dulu membuat nama itu.

**State:** semua milik satu thread. Thread pipe dan pengawas proses hanya mengirim kejadian lewat kanal terbatas, jadi tidak ada lock.

**Proses:** `Starting` sampai handshake selesai, lalu `Running`, dan hilang dari tabel setelah mati. `Stopping` menandai proses yang dimatikan broker.

- Mati dengan kode selain 0 tanpa diminta dihitung crash. Handshake yang tidak selesai dalam 10 detik dimatikan dan dihitung crash.
- Tiga crash dalam 60 detik membuat start berikutnya ditolak. Broker **tidak** menyalakan ulang sendiri: yang membutuhkan aplikasinya yang meminta lagi.

**Pesan antar aplikasi:** aplikasi meminta `Send`, broker mengisi pengirimnya dari sambungan. Penerima yang antreannya penuh tidak dimatikan, pengirimnya yang ditolak. Aplikasi yang tidak membaca balasannya sendiri dimatikan.

**Keluar:** setelah 10 detik tanpa aplikasi dan tanpa perintah.

**Log:** `logs\broker.log`, satu objek JSON per baris, dirotasi tiap 1 MiB dengan tiga file lama. Isi pesan aplikasi tidak dicatat. Permintaan dan event yang tidak dikenal dicatat sekali per proses, supaya aplikasi tidak bisa membuang riwayat log dengan membanjirinya (P1-05).

## Alternatif

- **Named mutex ditambah pipe.** Dua objek untuk hal yang sudah dijamin flag pipe.
- **Named pipe dengan `Peer`.** Handle sinkron tidak bisa dibaca dan ditulis bersamaan, sedangkan satu perintah hanya butuh bergantian.
- **Runtime async.** Sama seperti di [[0008-protokol-ipc|ADR 0008]].
- **Start ulang otomatis.** Android tidak menyalakan ulang aplikasi yang crash begitu saja. Aturan untuk service ditambahkan saat service ada.

## Konsekuensi

- Binary `orata-broker.exe` belum punya perintah. Install dan launch menyusul di Fase 3, sebagai perintah di `handler`.
- `Apps::start` menerima path exe dari pemanggil. Nanti package manager yang menentukannya.
- Riwayat crash hilang saat broker keluar karena menganggur.
- Pemeriksaan pemilik pipe belum diuji dengan pengguna kedua.

## Terkait

[[ADR]], [[Crate orata-broker]]
