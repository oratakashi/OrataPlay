---
tags: [log, fase-2]
tanggal: 2027-01-02
status: selesai
---

# IN-5 Clipboard

> [[Log Kerja]] · [[Plan input dan clipboard]]

## Sebelum

**Tujuan:** salin-tempel dua arah antara aplikasi dan Windows. Broker menolak baca kalau window aplikasi tidak fokus.

**Rencana:**

- `AppRequest` clipboard di [[Crate orata-ipc]], `VERSION` naik.
- [[Crate orata-window]] membaca dan menulis `CF_UNICODETEXT`; [[Crate orata-broker]] memeriksa fokus dan ukuran.
- Diteruskan lewat [[Crate orata-runtime]] dan [[Crate orata-vm]] ke `orata.Services`.
- Tes serangan: baca tanpa fokus.

**Belum diketahui:** apakah proses AppContainer bisa membuka clipboard sendiri tanpa lewat broker. Kalau bisa, pemeriksaan di broker tidak ada gunanya.

## Sesudah

**Hasil:**

- `ClipboardRead` dan `ClipboardWrite` di [[Crate orata-ipc]] (versi 9). [[Crate orata-broker]] menolak baca kalau window aplikasi tidak fokus; teks dibatasi 512 KiB.
- `CF_UNICODETEXT` di [[Crate orata-window]], dengan akhir baris Windows. `CF_HTML` tidak dikerjakan.
- `orata.Services`: set, get, clear, dan listener. Isi bukan teks tinggal di aplikasi dan tidak mengubah clipboard Windows.
- Job aplikasi melarang akses clipboard langsung ([[0009-sandbox|ADR 0009]]).
- Tes: serangan baca tanpa fokus dan baca langsung (`attacker.rs`), batas ukuran, bolak-balik di window station terpisah, dan `IClipboard` di atas host palsu (`orata-vm/tests/clipboard.rs`).

**Temuan:**

- Sebelum ada batas UI di job, proses AppContainer bisa membaca clipboard pengguna sendiri. Tes `clipboard_is_closed_without_the_broker` gagal tanpa batas itu.
- Batas UI tetap bisa dipasang walau broker sudah di dalam dua job, di Windows 11 build 26300.

**Belum diuji:**

- Salin-tempel sungguhan dengan Notepad, dan menempel lewat Ctrl+V di window aplikasi.
- Jalur "fokus lalu berhasil baca" di broker: butuh window, sedangkan desktop sedang dipakai. `orata-runtime/tests/launch.rs` tidak dijalankan.
- Listener untuk perubahan oleh program lain selagi window tetap fokus: belum diberitahukan.
- Runner CI dan Windows 10 untuk batas UI job.
