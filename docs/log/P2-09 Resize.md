---
tags: [log]
task: P2-09
status: selesai
---

# P2-09 Resize

## Sebelum (2027-01-02)

Bagian ini baru ditulis sesudah pekerjaannya. Tujuannya AC 2 gate Fase 2: resize memicu configuration change, dan state bertahan lewat `onSaveInstanceState`.

## Sesudah (2027-01-02)

Window bisa ditarik dan di-maximize. Sesudah tepinya dilepas, broker mengirim ukuran baru (protokol versi 7), `orata.ActivityManager` mengirim `ConfigurationChangeItem` lalu `ActivityRelaunchItem` dan `ResumeActivityItem`, dan aplikasi meminta frame baru ke broker.

- `android:configChanges` di manifest dihormati (`ActivityConfigurationChangeItem`), tetapi jalur itu belum diuji.
- Tes `crates/orata-runtime/tests/launch.rs` meninggikan window sungguhan; status 0 mensyaratkan activity sudah dibuat ulang, tinggi 720dp, dan teksnya selamat.
- Belum: Per-Monitor DPI (pindah monitor tidak memicu apa-apa), dan `Display` yang sudah di-cache aplikasi bisa masih memegang ukuran lama.
