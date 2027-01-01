---
tags: [log, fase-1, gate]
tanggal: 2027-01-01
status: selesai
disetujui: 2027-01-01
---

# Gate Fase 1

> [[Log Kerja]] · [[Plan#Gate Fase 1]] · [[P1-06 Spike halaman JIT]]

## Sebelum

P1-01 sampai P1-06 sudah di `main` (PR 15). Branch `gate-fase-1` dari `main`.

**Tujuan:** menjalankan semua acceptance criteria Fase 1, melaporkan hasil spike JIT dan pengukuran awal PERF-01, lalu berhenti menunggu persetujuan.

**Rencana:**

1. Semua pemeriksaan di [[Alur Kerja]], termasuk suite penyerang dan tes broker untuk ketiga AC.
2. Fuzzing `ipc_decode` 30 menit ([[Fuzzing]]). Kode DEX dan VM tidak berubah sejak [[Gate Fase 0]].
3. Ukur memori privat broker saat diam (PERF-01) dan proses yang tersisa setelahnya (PERF-06), pada build release.

**Belum diketahui:**

- Memori broker, karena belum pernah diukur.

## Sesudah

Dijalankan 1 Jan 2027 pada commit `924890a`, Windows 11 Pro 10.0.26300, Intel i7-12700F, RAM 31,8 GB, Rust 1.99.1. **Disetujui 1 Jan 2027.**

### Acceptance criteria

| AC | Hasil |
| --- | --- |
| 1. Program penyerang gagal membaca `Documents`, data aplikasi lain, dan `state`, serta gagal menghubungi loopback host | Lolos: 11 tes di `tests/attacker.rs`, masing-masing dengan kontrol positif di luar sandbox. Internet, DNS, proses lain, proses anak, named pipe, autostart, dan IPC rusak juga gagal menembus |
| 2. Dua proses aplikasi berjalan bersamaan dan bertukar pesan lewat broker | Lolos: `apps_exchange_messages` |
| 3. Mematikan broker mengakhiri semua anak, dan aplikasi yang crash tidak menjatuhkan broker | Lolos: `killing_broker_kills_apps`, `broker_death_kills_child`, dan `crash_is_detected_and_limited` |

### Pengukuran

Build release, 10 kali jalan.

| Metrik | Keadaan | Median | p95 | Target |
| --- | --- | --- | --- | --- |
| PERF-01, private bytes broker | tanpa aplikasi | 2,43 MiB | 2,49 MiB | ≤ 20 MB |
| PERF-01, private bytes broker | dua aplikasi diam | 2,88 MiB | 3,04 MiB | ≤ 20 MB |
| PERF-01, private working set | tanpa aplikasi | 1,83 MiB | 1,88 MiB | - |
| PERF-01, private working set | dua aplikasi diam | 2,09 MiB | 2,20 MiB | - |
| PERF-06, proses tersisa | setelah aplikasi berhenti | 0 | 0 | 0 |

Tanpa aplikasi, `orata-broker.exe` keluar sendiri setelah 10,08 detik (median). Angka dengan dua aplikasi diambil dari broker di program tes `broker.rs`, karena `orata-broker.exe` belum punya perintah untuk menjalankan aplikasi. Aplikasinya juga program tes, bukan `orata-vm`.

### Spike JIT

Halaman JIT dengan mapping ganda bisa dibuat di AppContainer tanpa kapabilitas baru ([[0012-halaman-jit|ADR 0012]]). Sandbox tidak berubah.

### Pemeriksaan lain

- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (termasuk mode stres GC), dan `cargo deny check` lolos.
- Tes sandbox juga dijalankan dari drive exFAT, sehingga penolakan folder tanpa ACL ikut teruji.
- Fuzzing `ipc_decode` (`-fork=6`) **dihentikan sebelum 30 menit** karena membuat mesin terasa macet, dan tidak diulang atas permintaan pemilik proyek. Hitungan terakhirnya 1.650 detik dan sekitar 73 juta run, dengan crash, hang, dan OOM 0. Fuzzing bukan bagian dari AC Fase 1, dan CI tetap menjalankan 60 detik per target.

### Tujuan fase

Tujuan Fase 1 menyebut VM dari Fase 0 berjalan di proses terisolasi. Tidak ada task atau AC yang memintanya, jadi dicek sekali pakai: `orata-vm.exe` release di AppContainer menjalankan `ExitCode` (keluar 3 dari thread kedua), `KtThreads`, `Casts` (dalam mode stres GC), dan gagal dengan exit code 1 untuk kelas yang tidak ada. Yang **belum** ada: `orata-vm` belum bicara IPC dengan broker, output-nya tidak sampai ke mana pun di dalam sandbox, dan pemeriksaan ini tidak menjadi tes tetap.

### Belum diuji

- Isolasi jaringan saat Windows Firewall dimatikan.
- Jaringan lokal (LAN) dan menerima sambungan dari luar.
- Memori broker saat dibanjiri, dan banjir `Send` yang sah ke aplikasi lain.
- Clipboard, pesan window, dan global atom. Job belum membatasi UI ([[0009-sandbox|ADR 0009]]).
- Symlink file sebagai reparse point.
- Pemeriksaan pemilik pipe dengan pengguna kedua.
- Mesin lain, selain runner CI `windows-latest`.
