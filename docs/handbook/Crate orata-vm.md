---
tags: [handbook, crate]
---

# Crate orata-vm

> [[Home]] · [[Arsitektur]] · [[Crate orata-dex]]

Class linker, heap, GC, interpreter, dan CLI pengembangan. VM-nya sendiri belum ada.

## CLI

```powershell
cargo run -p orata-vm -- disasm crates/orata-dex/tests/fixtures/d8/d8-039.dex
```

`disasm` menampilkan bytecode semua method. Method yang tidak lolos pemeriksaan ditandai `# ditolak` dengan alasannya. Exit code 1 berarti file tidak bisa dibaca, 2 berarti salah pemakaian.

## Rancangan

[[0001-layout-objek|layout objek]], [[0002-gc|GC]], [[0003-model-thread|thread]], [[0004-frame-interpreter|frame]], dan [[0005-dex-tidak-valid|DEX tidak valid]].

Tes `workspace_policy` di crate ini menegakkan aturan repo: larangan `unsafe`, lint bersama, dan tautan dokumen. Lihat [[Alur Kerja]].
