---
tags: [log, fase-1]
tanggal: 2027-01-01
status: selesai
---

# Perbaikan tes autostart di CI

> [[Log Kerja]] · [[P1-05 Program penyerang]]

## Sebelum

CI PR 15 gagal di `autostart_is_closed`: `set_autostart` mendapat `NotFound` di kontrol positifnya. Tes itu lolos di dua run sebelumnya dengan image runner yang sama, dan tidak diubah oleh [[P1-06 Spike halaman JIT]].

**Tujuan:** tes autostart tidak bergantung pada apa yang kebetulan sudah ada di profil pengguna.

**Rencana:**

1. Reproduksi dengan mengarahkan tes sementara ke kunci registry yang tidak ada. Kunci `Run` yang asli tidak disentuh.
2. Buat kunci dan folder Startup kalau belum ada, lalu jalankan lagi.

**Belum diketahui:**

- Kenapa profil runner kadang punya kunci `Run` dan kadang tidak.

## Sesudah

**Hasil:**

- Tes autostart sekarang membuat kunci `Run` dan folder Startup kalau belum ada.
- Kegagalan CI direproduksi persis (`NotFound` di baris yang sama), dan hilang setelah perbaikan. Penyerang di sandbox tetap ditolak.
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, dan `cargo deny check` lolos di Windows.

**Temuan:**

- Profil pengguna di runner tidak selalu punya `HKCU\...\Run`, walau image-nya sama.

**Belum diuji:**

- Kenapa keberadaannya berbeda antar run.
