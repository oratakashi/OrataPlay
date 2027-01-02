---
tags: [adr]
aliases: [ADR 0009]
---

# ADR 0009: Profil, ACL, dan mitigasi sandbox

- **Status:** Diterima
- **Tanggal:** 2027-01-01
- **Task:** P1-02

## Konteks

Proses aplikasi menjalankan kode tak tepercaya. Ia hanya boleh menjangkau folder miliknya dan handle yang diberikan broker, dan harus mati bersama broker (SEC-01, SEC-02 di [[PRD]]). Interpreter nanti ditambah JIT, jadi mitigasi tidak boleh melarang kode dinamis.

## Keputusan

**Profil:** AppContainer tanpa kapabilitas, bernama `orata.` ditambah 32 karakter hex pertama SHA-256 dari package name.

**Proses:** semuanya dipasang lewat attribute list `CreateProcessW`, jadi tidak ada saat proses berjalan di luar batasnya: AppContainer, job, daftar handle, dan mitigasi.

- Job per aplikasi, dengan `KILL_ON_JOB_CLOSE`, paling banyak satu proses, dan `DIE_ON_UNHANDLED_EXCEPTION`. Proses anak juga dilarang lewat `CHILD_PROCESS_POLICY`.
- Mitigasi: relokasi paksa, ASLR bottom-up dan high entropy, heap rusak mengakhiri proses, handle ketat, tanpa extension point, tanpa DLL dari jaringan atau berintegritas rendah, dan System32 didahulukan.
- Lingkungan induk tidak diteruskan. Hanya `LOCALAPPDATA`, `SystemRoot`, `TEMP`, dan `TMP`. Windows mengarahkan tiga di antaranya ke folder profil.
- Tanpa console (`DETACHED_PROCESS`).
- Job juga membatasi UI: baca dan tulis clipboard dilarang (ditambahkan di IN-5). AppContainer saja tidak menutupnya: program penyerang bisa membaca clipboard pengguna sebelum batas ini ada. Aplikasi hanya lewat broker, yang memeriksa fokus.

**Transport IPC:** dua `std::io::pipe`, satu per arah. Ini memenuhi kebutuhan baca dan tulis bersamaan di [[0008-protokol-ipc|ADR 0008]] tanpa named pipe atau overlapped I/O. Lawan yang diam diputus dengan mematikan prosesnya.

**ACL:** setiap folder dibuat dengan DACL tanpa warisan, berisi pengguna dan SYSTEM, ditambah:

| Folder | Tambahan |
| --- | --- |
| akar, `apps\`, `apps\<package>\`, `state\`, `logs\` | tidak ada |
| `image\` | ALL APPLICATION PACKAGES: baca dan eksekusi |
| `code\` | SID aplikasi: baca dan eksekusi |
| `data\` | SID aplikasi: baca, tulis, hapus, tanpa eksekusi |

Folder yang sudah ada tidak diubah ACL-nya, supaya broker tidak pernah menelusuri isi buatan aplikasi. Folder yang hanya beda huruf besar ditolak, karena Windows menyamakannya sedangkan Android tidak. Lokasi data di filesystem tanpa ACL ditolak.

## Alternatif

- **Named pipe dengan overlapped I/O.** Lebih banyak `unsafe` untuk hasil yang sama.
- **Satu job untuk semua aplikasi.** Mematikan satu aplikasi jadi butuh handle proses dan kode terpisah.
- **LPAC** (lepas dari ALL APPLICATION PACKAGES). Lebih ketat, tetapi akses yang hilang harus diganti kapabilitas, yang menurut [[PRD]] bagian 2 harus ditanyakan dulu. Ditinjau lagi setelah framework berjalan.
- **Pembatasan UI lain di job** (desktop, global atom, dan sebagainya). Belum dipakai. Alasan lama menolak semua pembatasan UI, bahwa Windows menolaknya kalau broker sudah di dalam job, diuji di IN-5: di Windows 11 build 26300 tes penyerang lulus di dalam dua job luar tanpa batas UI. Runner CI dan Windows 10 belum diuji; kalau ditolak di sana, `spawn` gagal dan aplikasi tidak jalan.
- **Mematikan win32k, Control Flow Guard, atau hanya DLL bertanda tangan Microsoft.** Belum diketahui dampaknya ke grafis, JIT, dan Skia atau ANGLE.

## Konsekuensi

- Broker harus membuat proses lewat `orata-sandbox` saja. Selama `CreateProcessW`, handle yang diwariskan juga bisa terbawa proses yang dibuat thread lain tanpa daftar handle.
- File yang dipindah ke `code\` atau `data\` membawa ACL lamanya. Installer di P3-02 harus menulis atau menyalin, bukan memindah.
- `data\` tanpa hak eksekusi. Library native di Fase 5 diekstrak ke `code\`, atau keputusan ini ditinjau.
- Package manager harus menolak dua package name yang hanya beda huruf besar.

## Terkait

[[ADR]], [[Crate orata-sandbox]]
