---
tags: [handbook]
---

# Glosarium

> [[Home]] · [[Arsitektur]] · [[Format DEX]]

| Istilah | Arti |
| --- | --- |
| AppContainer | Sandbox proses di Windows. Setiap aplikasi Android mendapat satu |
| ART | Runtime Android asli. Acuan perilaku, lihat [[0001-layout-objek\|ADR 0001]] |
| Broker | Proses tepercaya yang mengatur semua proses lain, lihat [[Arsitektur]] |
| Code unit | Satuan 16 bit. Instruksi DEX dan `char` Java sama-sama berukuran ini |
| `core-oj` | Core library Java dari LineageOS, menggantikan library mini di Fase 2 |
| `d8` | Compiler Android yang mengubah `.class` menjadi DEX |
| DEX | Format bytecode Android, lihat [[Format DEX]] |
| Gate | Titik berhenti di akhir fase untuk meninjau hasil, lihat [[Plan]] |
| Lock word | Field di setiap objek untuk monitor dan identity hash |
| MUTF-8 | Varian UTF-8 yang dipakai string DEX |
| Payload | Data `switch` atau array yang disimpan di antara instruksi |
| Safepoint | Titik aman untuk berganti thread atau menjalankan GC, lihat [[0003-model-thread\|ADR 0003]] |
| Testkit | Pembuat DEX untuk tes, lihat [[Crate orata-dex-testkit]] |
