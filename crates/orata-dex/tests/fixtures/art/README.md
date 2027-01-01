# Fixture dari ART

File di sini diekstrak dari base64 di `libdexfile/dex/dex_file_loader_test.cc` dan `dex_file_verifier_test.cc`, repo `LineageOS/android_art`, cabang `lineage-24.0`, commit `747707d6ce1c145f2249f120c692e0aeb2b8a257`. Hak cipta The Android Open Source Project, lisensi Apache-2.0. Isinya tidak diubah.

- `valid/`: diterima oleh ART.
- `invalid/`: ditolak oleh ART.

- `opcodes.txt`: ringkasan `libdexfile/dex/dex_instruction_list.h` dari cabang yang sama. Satu baris per opcode: nilai, nama, format, index, alur, dan pemeriksaan register.

Nama file mengikuti nama konstanta di source ART. `raw_container_dex.dex` adalah isi ZIP di konstanta itu.
