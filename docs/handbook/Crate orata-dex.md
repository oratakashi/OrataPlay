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

Sebelum sebuah method dijalankan, panggil `dex.verify_code(&code)` sekali. Instruksinya dibaca dengan `code.instructions.items()`, dan `dex.disassemble(pc, item)` menampilkannya sebagai teks.

## Isi

| Modul | Tugas |
| --- | --- |
| `container` | Header, checksum, dan container v41 |
| `file` | Tabel string, tipe, proto, field, method, kelas |
| `class`, `code`, `debug`, `value` | Item di bagian data |
| `opcode` | Tabel tunggal semua opcode: format, index, alur, register lebar |
| `instruction` | Decoder instruksi dan payload |
| `verify` | Pemeriksaan method, lapis 2 di [[0005-dex-tidak-valid\|ADR 0005]] |
| `disasm` | Bentuk teks, mengikuti `dexdump` |
| `names`, `mutf8`, `reader` | Aturan nama, string, dan pembacaan byte |
| `validate` | Aturan antar item, dan batas biaya |

## Aturan

- Lint crate melarang indexing langsung, `unwrap`, `expect`, `panic!`, dan aritmetika yang bisa overflow di luar tes.
- Semua kegagalan adalah `DexError`.
- Tidak diperiksa di sini: signature SHA-1, data `hiddenapi`, dan kombinasi access flag.

## Pengujian

Fixture dari ART, [[Crate orata-dex-testkit|testkit]], mutasi acak yang hasilnya tetap, dan [[Fuzzing]]. Hasilnya di [[P0-02 Parser DEX]] dan [[P0-03 Decoder dan disassembler]].

Fixture di `tests/fixtures/d8` dibuat dari sumber Kotlin dan Java dengan `make.ps1`, lalu dibandingkan dengan `dexdump`. Jalankan skrip itu hanya kalau sumbernya berubah. Tool yang dibutuhkan ada di [[Setup Lingkungan]].
