---
tags: [adr, indeks]
aliases: [Daftar ADR, Keputusan arsitektur]
---

# Keputusan arsitektur

> [[Home]] · [[Arsitektur]] · [[Plan]]

Satu keputusan per file, dimulai dari [[Template ADR]]. Nomor tidak dipakai ulang. Isi keputusan yang sudah diterima tidak diubah, melainkan diganti oleh ADR baru.

| ADR | Keputusan singkat | Status |
| --- | --- | --- |
| [[0001-layout-objek\|0001 Layout objek]] | Referensi 32 bit, field selaras dengan `core-oj` | Diterima |
| [[0002-gc\|0002 Garbage collector]] | Mark-sweep tanpa pemindahan, root presisi | Diterima |
| [[0003-model-thread\|0003 Model thread dan monitor]] | Satu thread OS per thread Java, satu lock VM | Diterima |
| [[0004-frame-interpreter\|0004 Frame interpreter]] | Dua larik per frame: nilai dan referensi | Diterima |
| [[0005-dex-tidak-valid\|0005 Penanganan DEX tidak valid]] | Tiga lapis pemeriksaan, dengan batas biaya | Diterima |
| [[0006-bangun-thread\|0006 Satu sinyal bangun]] | Antrean masuk monitor diganti satu condvar bersama | Diterima |
| [[0007-method-handle-ditunda\|0007 VarHandle dan penundaan MethodHandle]] | `VarHandle` diimplementasikan, `MethodHandle` dan `invoke-custom` ditunda | Diterima |
| [[0008-protokol-ipc\|0008 Protokol IPC]] | Header tetap, isi `postcard`, kirim tanpa memblokir, batas per sambungan | Diterima |
| [[0009-sandbox\|0009 Sandbox]] | AppContainer tanpa kapabilitas, ACL dipasang saat folder dibuat, dua pipe anonim | Diterima |
| [[0010-broker\|0010 Broker]] | Named pipe untuk instance tunggal, satu thread pemilik state, tanpa start ulang otomatis | Diterima |
| [[0011-akses-file\|0011 Akses file]] | `NtCreateFile` tanpa reparse point relatif terhadap akar data, handle dengan hak minimum | Diterima |
| [[0012-halaman-jit\|0012 Halaman JIT]] | Satu section, view tulis dan view jalan terpisah, tanpa mengubah sandbox | Diterima |
| [[0013-binding-skia\|0013 Binding Skia]] | `skia-safe` di balik `orata-graphics`, dengan binary Skia siap pakai | Diterima |
| [[0014-dex-boot-dipetakan\|0014 DEX boot dipetakan]] | Berkas DEX framework dipetakan hanya-baca, tidak disalin ke memori privat | Diterima |
| [[0015-window-dan-frame\|0015 Window dan frame]] | `HWND` milik broker, piksel lewat section bersama, digambar GDI | Diterima |
| [[0016-viewrootimpl-asli\|0016 ViewRootImpl asli]] | `ViewRootImpl` framework dengan window session, surface, dan vsync buatan | Diterima |
