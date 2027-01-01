---
tags: [handbook, crate]
---

# Crate orata-dex

> [[Home]] · [[Arsitektur]] · [[Format DEX]] · [[Crate orata-dex-testkit]]

Parser dan validator DEX. Tanpa `unsafe` dan tanpa akses OS, karena inputnya tidak tepercaya.

## Memakai

```rust
let container = DexContainer::parse(&bytes)?;
for dex in container.dex_files() {
    for class in dex.class_defs() {
        let class = class?;
        println!("{}", dex.type_descriptor(class.class)?);
    }
}
```

`parse` memeriksa seluruh struktur sekaligus. Sesudahnya accessor membaca langsung dari data asal dan tidak gagal untuk index yang berasal dari DEX itu sendiri.

## Isi

| Modul | Tugas |
| --- | --- |
| `container` | Header, checksum, dan container v41 |
| `file` | Tabel string, tipe, proto, field, method, kelas |
| `class`, `code`, `debug`, `value` | Item di bagian data |
| `names`, `mutf8`, `reader` | Aturan nama, string, dan pembacaan byte |
| `validate` | Aturan antar item, dan batas biaya |

## Aturan

- Lint crate melarang indexing langsung, `unwrap`, `expect`, `panic!`, dan aritmetika yang bisa overflow di luar tes.
- Semua kegagalan adalah `DexError`.
- Tidak diperiksa di sini: signature SHA-1, data `hiddenapi`, dan kombinasi access flag.

## Pengujian

Fixture dari ART, [[Crate orata-dex-testkit|testkit]], mutasi acak yang hasilnya tetap, dan [[Fuzzing]]. Hasilnya di [[P0-02 Parser DEX]].
