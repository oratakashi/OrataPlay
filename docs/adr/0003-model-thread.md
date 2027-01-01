---
tags: [adr]
aliases: [ADR 0003]
---

# ADR 0003: Model thread dan monitor

- **Status:** Diterima
- **Tanggal:** 2027-01-01
- **Task:** P0-01, diimplementasikan di P0-06

## Konteks

PRD menetapkan satu thread OS per thread Java dengan satu lock VM yang dilepas saat blocking. Eksekusi paralel ditinjau lagi setelah Fase 5.

## Keputusan

**Lock VM:** dipegang selama menjalankan kode Java atau menyentuh heap. Kode native melepasnya sebelum operasi yang bisa menunggu (I/O, sleep, monitor, `join`) dan mengambilnya kembali sebelum menyentuh objek. Status itu diwakili tipe Rust, sehingga akses heap tanpa lock tidak bisa di-compile.

**Giliran:** thread yang menunggu lock menyalakan flag permintaan. Interpreter memeriksa flag itu di lompatan mundur dan saat invoke, yaitu titik yang sama dengan safepoint. Pemegang lock menyerahkannya langsung ke penunggu paling lama setelah kuantum berakhir. Kuantum awalnya 5 ms dan disetel lewat pengukuran. Penyerahan langsung mencegah satu thread mengambil lock lagi terus-menerus.

**Monitor:** thin lock di lock word menyimpan ID thread dan jumlah rekursi. Ia menjadi monitor penuh saat ada perebutan, `wait`, rekursi melewati batas, atau objek sudah punya identity hash. Lock word diubah sambil memegang lock VM, jadi tidak perlu operasi atomik. Monitor penuh punya antrean masuk dan antrean tunggu sendiri.

**`wait`, `notify`, interupsi:** `wait` melepas monitor dan lock VM, lalu tidur di primitive milik thread itu. `notify` memindahkan penunggu ke antrean masuk. Interupsi membangunkan `wait`, `sleep`, dan `park`. `IllegalMonitorStateException` dilempar sesuai spesifikasi.

**Model memori:** perpindahan lock VM memberi urutan yang lebih kuat daripada `volatile`. Interpreter tetap membedakan akses `volatile` supaya JIT nanti tidak bergantung pada kebetulan ini.

**Stack:** pemanggilan Java ke Java memakai stack VM per thread, bukan rekursi fungsi Rust. Batasnya menghasilkan `StackOverflowError`. Pemanggilan native yang kembali ke Java memang berekursi, sehingga punya batas kedalaman terpisah.

**Keluar:** proses berakhir saat thread non-daemon terakhir selesai. Exception yang tidak tertangkap dicetak dan menghasilkan exit code bukan nol.

## Alternatif

- **Eksekusi paralel penuh.** Butuh heap, class linker, dan monitor yang aman untuk paralel sejak awal. PRD menundanya.
- **Green thread.** Berbenturan dengan native method yang blocking dan dengan thread UI Win32.

## Konsekuensi

- Dua thread yang sama-sama sibuk tidak memakai dua core.
- Race pada program Java yang keliru lebih jarang muncul dibanding Android asli.
- Native method yang lupa melepas lock akan membekukan seluruh VM. Mode debug mencatat lock yang dipegang terlalu lama.

## Terkait

[[ADR]], [[0001-layout-objek|ADR 0001]], [[0002-gc|ADR 0002]], [[Crate orata-vm]]
