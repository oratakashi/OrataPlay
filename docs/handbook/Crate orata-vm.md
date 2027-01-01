---
tags: [handbook, crate]
---

# Crate orata-vm

> [[Home]] · [[Arsitektur]] · [[Crate orata-dex]]

Class linker, heap, GC, interpreter, dan CLI pengembangan. VM-nya sendiri belum ada, baru kerangka CLI.

Rancangannya: [[0001-layout-objek|layout objek]], [[0002-gc|GC]], [[0003-model-thread|thread]], [[0004-frame-interpreter|frame]], dan [[0005-dex-tidak-valid|DEX tidak valid]].

Tes `workspace_policy` di crate ini menegakkan aturan repo: larangan `unsafe`, lint bersama, dan tautan dokumen. Lihat [[Alur Kerja]].
