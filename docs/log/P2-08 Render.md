---
tags: [log]
---

# P2-08 Render

> [[Home]] · [[Log Kerja]] · [[Plan]]

## Sebelum (2027-01-02)

Branch `p2-08-render`, di atas `p2-07-broker` (belum di-push).

Tujuan task: `Canvas`, `Paint`, `Path`, `Bitmap`, `Matrix`, decode gambar, `Typeface`, dan text layout di atas Skia CPU, di belakang trait milik sendiri.

Keputusan yang harus diambil lebih dulu: dari mana Skia didapat. `skia-safe` 0.159.0 (MIT) mengunduh binary Skia siap pakai dari GitHub `rust-skia/skia-binaries` saat build. Binary itu tidak diperiksa `cargo-deny`.

## Sesudah irisan 1 (2027-01-02)

Pemilik repo menyetujui binary siap pakai ([[0013-binding-skia|ADR 0013]]).

- [[Crate orata-graphics]] baru. Program `Draw` membuat bitmap, mengisi warna, menggambar persegi setengah transparan, dan membaca pikselnya.
- Stub `Paint` lama diganti state sungguhan untuk warna dan flags.
- Belum: transformasi, clip, stroke, shader, `Path`, decode gambar, teks, dan `Choreographer`. Bitmap dan paint tidak pernah dibebaskan.
- `cargo test --workspace`, clippy, dan `cargo deny` lulus. Inventaris: 761 dari 6303 native ada. Memori `Launch` 144 MB private, sama seperti sebelumnya; `orata-vm.exe` 8,1 MB.
