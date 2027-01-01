---
tags: [log]
tanggal: 2027-01-01
status: berjalan
---

# P2-01 System image

> [[Log Kerja]] · [[Plan]]

## Sebelum

**Tujuan:** menyiapkan mesin build LineageOS 24.0 lebih awal (diizinkan [[Plan]]), lalu sync dan mencoba build `lineage_sdk_phone_x86_64`. Skrip ekstraksi image belum termasuk.

**Rencana:**

1. Periksa CPU, RAM, disk, dan paket di WSL2 Ubuntu 24.04.
2. Bandingkan dengan syarat build resmi.
3. Minta persetujuan sebelum mengubah konfigurasi WSL, memasang paket, atau mengunduh.
4. Pasang dependency dan `repo`, sync, build, lalu simpan `repo manifest -r`.

**Belum diketahui:**

- Apakah RAM 32 GB cukup (AOSP menyebut minimum 64 GB).
- Ukuran unduhan dan lama build.

## Sesudah

**Hasil:**

- Paket apt dipasang user. `repo` ada di `~/bin/repo`, `git lfs install` sudah dijalankan.
- `C:\Users\Oratakashi\.wslconfig` dibuat: RAM 24 GB, swap 32 GB di `D:\WSL\swap.vhdx`. Belum berlaku sampai WSL di-restart (`wsl --shutdown`), dan itu harus dilakukan sebelum build.
- Source di-init di `~/android/lineage` (ext4, `D:\WSL\Ubuntu-24.04\ext4.vhdx`). `repo sync` berjalan dari `~/android/sync.sh`, lognya `~/android/sync.log`. Sync bisa dilanjutkan dengan menjalankan skrip itu lagi.
- `repo` dijalankan dengan `PATH=/usr/local/bin:/usr/bin:/bin`, supaya tidak memakai `git` dan `python3` dari Nix.

**Temuan:**

- Sebelum diubah, WSL2 hanya mendapat 15 GB RAM dan 4 GB swap. CPU 20 thread.
- Disk ext4 di WSL menyisakan 931 GB (virtual), D: kosong 1,1 TB.
- `sudo` meminta password, jadi pemasangan paket apt dijalankan user.
- `repo` dan `ccache` belum terpasang, begitu juga sebagian besar paket build.
- Syarat resmi LineageOS 21 ke atas: RAM 64 GB dan disk 400 GB. Panduannya hanya diuji di Ubuntu 20.04 ([sumber wiki](https://github.com/LineageOS/lineage_wiki/blob/main/_includes/templates/device_build_before_init.md)). Situs wiki menolak pengambilan otomatis, jadi dibaca dari repo sumbernya.
- Target emulator di wiki: `breakfast sdk_phone_x86_64 eng` lalu `mka` ([emulator.md](https://github.com/LineageOS/lineage_wiki/blob/main/pages/emulator.md)). Belum dipastikan sama dengan `lineage_sdk_phone_x86_64` di [[PRD]].
- Ukuran unduhan tidak disebut di sumber mana pun. AOSP memperkirakan 250 GB untuk checkout.
- Swap bawaan WSL berada di `%TEMP%` (C:, sisa 52 GB), jadi swap besar harus dipindah ke D:.

**Build:**

- Dimulai 2027-01-01 lewat `~/android/build.sh` (`breakfast sdk_phone_x86_64 eng`, lalu `m -j8`). Log lengkap di `~/android/build.log`.
- Source hasil sync sekitar 200 GB (selesai dalam 72 menit).
- `.wslconfig` sudah berlaku: WSL melihat RAM 23 GB dan swap 32 GB.
- PC freeze saat build pertama dan di-restart paksa. Penyebabnya belum dipastikan. Beban diturunkan (`.wslconfig` 18 GB dan 14 CPU, `m -j6`), `out/` dihapus, lalu build diulang.
- Atas permintaan user (PC sedang idle), pengaturan dikembalikan ke 24 GB, 20 CPU, `-j8`. Dengan 18 GB, analisis Soong melambat karena memori (swap 15 GB terpakai).
- Build berhasil (exit 0), selesai 2027-01-02 02:39 WIB, lama 4 jam 30 menit dengan RAM 24 GB, 20 CPU, `-j8`. Sebagian output tahap awal dipakai ulang dari percobaan sebelumnya.
- Product `lineage_sdk_phone_x86_64` (sama dengan target [[PRD]]), varian `eng`, Android 17, build ID `CP2A.260605.016`.
- Image ada di `~/android/lineage/out/target/product/emu64x/`.
- Disk: source sekitar 200 GB, `out/` 112 GB.
- Revisi semua 1243 project terkunci di `tools/system-image/manifest.xml` (`repo manifest -r`).

**Belum dikerjakan:** skrip ekstraksi di `tools/`, dan pencatatan lisensi.

**Belum diuji:** image belum dibooting. Build dari nol dengan `out/` kosong belum diukur.
