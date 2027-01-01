---
tags: [handbook, dex]
---

# Format DEX

> [[Home]] · [[Crate orata-dex]] · [[Glosarium]]

Ringkasan hal yang mudah keliru. Acuan resminya adalah spesifikasi DEX di source.android.com dan `libdexfile` di ART.

## Versi

| Versi | Catatan |
| --- | --- |
| 035 | Paling umum untuk minSdk lama |
| 036 | Ditolak, sama seperti ART |
| 037 | Default method. Supertype harus didefinisikan lebih dulu di file |
| 038, 039 | Method handle, call site, `const-method-handle` |
| 040 | Nama boleh berisi spasi |
| 041 | Container: beberapa DEX dalam satu file, berbagi data |

`d8` 9.2.4 dengan `--min-api 36` masih menghasilkan versi 039. Versi 041 keluar kalau Java dijalankan dengan `-Dcom.android.tools.r8.dexContainerExperiment=1`.

## Jebakan

- **Offset di versi 041** dihitung dari awal container, bukan dari header DEX itu sendiri. Header-nya 0x78 byte, bukan 0x70.
- **String** memakai MUTF-8. U+0000 ditulis dua byte, dan karakter di luar BMP ditulis sebagai dua surrogate masing-masing tiga byte. Urutan tabelnya per code unit UTF-16.
- **Anggota kelas** disimpan sebagai selisih index, dan harus selalu naik.
- **Item data boleh dipakai bersama.** `d8` menggabungkan kode yang sama. Karena itu validasi punya batas biaya, lihat [[0005-dex-tidak-valid|ADR 0005]].
- **Payload** `switch` dan array diletakkan di antara instruksi, di alamat genap. `d8` menambah `nop` di depannya kalau perlu, di kode yang tidak pernah dijalankan.
- **Offset lompatan** di payload `switch` dihitung dari instruksi `switch`, bukan dari payload.
- **Signature SHA-1** di header tidak diverifikasi ART, dan tidak juga oleh kita. Yang diperiksa checksum Adler-32.
