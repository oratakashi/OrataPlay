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
| DocumentsUI | File manager dari AOSP dan LineageOS, menjadi aplikasi bawaan di Fase 4 |
| FCM | Firebase Cloud Messaging, layanan push notification dari Google |
| GApps | Paket berisi aplikasi Google untuk custom ROM, seperti NikGapps dan MindTheGapps |
| Gate | Titik berhenti di akhir fase untuk meninjau hasil, lihat [[Plan]] |
| GMS | Google Play Services, package `com.google.android.gms`. Di OrataPlay diganti microG |
| Lock word | Field di setiap objek untuk monitor dan identity hash |
| MCS | Protokol koneksi FCM antara perangkat dan server Google, dipegang `orata-push` mulai Fase 4 |
| MediaStore | Indeks gambar, audio, dan video di Android yang bisa dicari aplikasi |
| microG | Implementasi open source API GMS (Apache-2.0), lihat P4-14 di [[Plan]] |
| MUTF-8 | Varian UTF-8 yang dipakai string DEX |
| Payload | Data `switch` atau array yang disimpan di antara instruksi |
| Safepoint | Titik aman untuk berganti thread atau menjalankan GC, lihat [[0003-model-thread\|ADR 0003]] |
| Storage bersama | Folder seperti `Documents` dan `Download` yang dipakai banyak aplikasi, di `/storage/emulated/0`. Di Windows isinya ada di folder bernama `OrataPlay`, lihat [[PRD#Lokasi data]] |
| Testkit | Pembuat DEX untuk tes, lihat [[Crate orata-dex-testkit]] |
