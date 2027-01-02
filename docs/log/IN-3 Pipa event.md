---
tags: [log, fase-2]
tanggal: 2027-01-02
status: selesai
---

# IN-3 Pipa event

> [[Home]] · [[Log Kerja]] · [[Plan input dan clipboard]]

## Sebelum

**Tujuan:** native `InputChannel` (9), `InputEventReceiver` (8), `InputEventSender` (5), `InputQueue` (4), plus stub `InputWindowHandle`, `InputApplicationHandle`, dan `SurfaceControl.nativeSetInputWindowInfo`. Pemilik repo memutuskan IN-3 dikerjakan sekarang.

**Rencana:**

- Modul baru `interp/input_channel.rs`: sepasang channel adalah dua antrean di dalam VM. Event disalin dengan `KeyEvent.obtain` atau `MotionEvent.obtain`, dikirim dari `nativePollOnce` seperti vsync, dan finish kembali ke pengirim.
- Tanpa batching: tiap event dikirim langsung. Batching butuh riwayat di `motion.rs`, yang sedang ditulis ulang di task lain.
- Jalur `orata.Input` → `ViewRootImpl.enqueueInputEvent` tidak diubah.
- Tes: program Java di `fixtures/core` (kelas tersembunyi lewat stub yang tidak ikut di-dex).

**Belum diketahui:** apakah `ViewRootImpl` memakai channel kosong dari proxy session (kelihatannya ya, jadi `nativeInit` receiver harus menerimanya).

## Sesudah

**Hasil:**

- `input_channel.rs`: 26 native `InputChannel`, `InputEventReceiver`, `InputEventSender`, dan `InputQueue`; tiga stub lama `InputEventReceiver` di `framework.rs` dihapus.
- Stub `InputWindowHandle`, `InputApplicationHandle`, dan `SurfaceControl.nativeSetInputWindowInfo`.
- `natives.tsv` diperbarui dengan tangan (kolom status saja), bukan dengan `natives.py`.
- Tes `Pipa` di `platform_programs_on_core_oj`: sepasang channel lewat parcel dan `dup`, `KeyEvent` dan `MotionEvent` diterima sebagai salinan, laporan selesai kembali ke pengirim, dan `InputQueue` melaporkan selesai.

**Temuan:**

- `ViewRootImpl` membuat `InputChannel` yang tidak pernah diisi proxy window session, jadi `nativeInit` receiver menerima channel kosong.
- `nativePollOnce(0)` harus tetap mengambil event, jadi pipa diperiksa sebelum batas waktu.
- Laporan selesai bisa sampai sebelum event berikutnya diterima: tiap `nativePollOnce` menjalankan satu callback.

**Belum diuji:**

- Tes window (`cargo test -p orata-runtime`) tidak dijalankan, jadi jalur input window yang lama belum diperiksa ulang di window sungguhan.
- `InputEventSender.sendInputEvent` dari thread lain, `--gc-stress`, dan perbandingan dengan emulator.
- Tanpa batching; `onBatchedInputEventPending` tidak pernah dipanggil.
