---
tags: [handbook, crate, pengujian]
---

# Crate orata-dex-testkit

> [[Home]] · [[Crate orata-dex]] · [[Format DEX]]

Membuat file DEX kecil untuk tes. Tidak ikut di produk. Sengaja tidak bergantung pada [[Crate orata-dex]], supaya salah paham tentang format tidak tersalin ke kedua sisi.

```rust
let mut class = Class::new("La;");
let code = Code::new(1, 0, |_ids| vec![0x000e]); // return-void
class.methods = vec![Method::new("run", "()V", PUBLIC, Some(code))];
let mut dex = Dex::new(39);
dex.classes = vec![class];
let bytes = build(&dex);
```

- Semua tabel index dibuat dan diurutkan otomatis.
- Closure kode dipanggil dua kali: pertama untuk mengumpulkan nama, lalu dengan index sebenarnya dari `ids`.
- `fix_checksum` dipakai setelah mengubah byte secara manual.
- Input yang salah menyebabkan panic, karena ini hanya untuk tes.
