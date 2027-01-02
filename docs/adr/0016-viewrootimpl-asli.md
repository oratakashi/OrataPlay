---
tags: [adr]
aliases: [ADR 0016]
---

# ADR 0016: ViewRootImpl asli dengan window manager di dalam proses

- **Status:** Diterima
- **Tanggal:** 2027-01-02
- **Task:** P2-09

## Konteks

View yang tidak menempel ke window tidak menjalankan `post`, sedangkan klik, animasi, dan banyak kode aplikasi bergantung padanya. Irisan pertama P2-09 menggambar decor view sendiri tanpa `ViewRootImpl`.

## Keputusan

- `ViewRootImpl` milik framework dijalankan apa adanya. Yang diganti adalah sisi di bawahnya: `IWindowSession` di dalam proses (`orata.WindowSession`), `SurfaceControl` dan `BLASTBufferQueue` kosong, dan vsync 60 Hz dari `nativePollOnce`.
- Gambarnya lewat jalur software. `Surface.lockCanvas` mengarahkan canvas ke bitmap window, `unlockCanvasAndPost` mengirimnya ke broker.
- Mouse dari broker dikirim sebagai `BrokerEvent::Pointer`, lalu `orata.Input` membuat `MotionEvent` dan memberikannya ke `ViewRootImpl.enqueueInputEvent`. `InputChannel` tidak dipakai.

## Alternatif

- **Meneruskan `MotionEvent` ke decor view tanpa window.** `performClick` dikirim lewat `post`, jadi klik tidak pernah terjadi, dan `invalidate` tidak menggambar ulang.
- **Jalur `HardwareRenderer`.** Butuh display list dan renderer GPU (Fase 7).

## Konsekuensi

- Method `void` `IWindowSession` yang belum ada diabaikan diam-diam. Yang mengembalikan nilai tetap melempar exception.
- Ripple bermotif butuh akselerasi hardware, jadi dilewati framework sendiri dan dicatat sebagai error di log.
- Antrean thread utama diperiksa 60 kali per detik selama ada window, karena pengirim mouse belum bisa membangunkan VM.
- Exception yang tidak tertangkap di thread utama sekarang mengakhiri proses.

## Terkait

[[ADR]], [[0015-window-dan-frame|ADR 0015]], [[Crate orata-window]]
