---
tags: [handbook, crate]
---

# Crate orata-vm

> [[Home]] · [[Arsitektur]] · [[Crate orata-dex]]

Class linker, heap, GC, interpreter, dan CLI pengembangan. Yang sudah ada: class linker, urutan inisialisasi, heap dan GC, registry native method, dan `disasm`. Belum ada yang bisa dijalankan.

## Class linker

```rust
let mut linker = Linker::new(&[boot])?;
let app = linker.add_loader(Linker::BOOT, &[dex])?;
let main = linker.load_class(app, "Ldemo/Main;")?;
```

| Modul | Isi |
| --- | --- |
| `linker` | Memuat kelas, loader induk lebih dulu, hasil (termasuk gagal) di-cache |
| `layout` | Offset field menurut [[0001-layout-objek|ADR 0001]] |
| `vtable` | Vtable, tabel interface, default dan miranda method |
| `resolve` | Resolusi field dan method, aturan akses, `select_method` untuk invoke |
| `modifiers` | Access flag yang tidak sah, di luar yang sudah ditolak [[Crate orata-dex]] |
| `init` | JLS 12.4.2. Menjalankan `<clinit>` dan menunggu thread lain disediakan lewat `InitHost` |
| `native` | Registry native method. Yang belum ada dicatat dengan nama lengkap |

Kegagalan dikembalikan sebagai `LinkError` berisi jenis exception Java. Linker tidak memakai rekursi untuk hierarki kelas.

## Heap dan GC

```rust
let mut vm = Vm::new(linker, HeapConfig::default())?;
vm.scope(|vm| {
    let node = vm.new_object(class)?;
    vm.set_field(node, field, Value::Int(1))
})?;
```

Kode di luar crate memegang `Handle`, yang menjadi root selama `scope`-nya hidup. Referensi yang harus bertahan lebih lama disimpan dengan `vm.global`.

| Modul | Isi |
| --- | --- |
| `region` | Reservasi dan commit memori OS. Satu-satunya `unsafe` |
| `heap` | Halaman 32 KiB per kelas ukuran, objek besar, sweep |
| `gc` | Mark, reference, finalizer, menurut [[0002-gc|ADR 0002]] |
| `vm` | Objek, array, string, field, objek `Class`, handle |

`HeapConfig { stress: true, .. }` menjalankan GC di setiap alokasi dan mengisi memori bekas dengan pola. Pakai mode ini untuk tes yang menyentuh objek.

## Kelas bootstrap

`java/bootstrap` berisi kelas `java.lang` minimal yang ditulis sendiri. P0-08 melengkapinya. Setelah mengubahnya:

```powershell
powershell -ExecutionPolicy Bypass -File java/bootstrap/build.ps1
```

Jawaban JVM untuk tes pemilihan method dibuat ulang dengan `crates/orata-vm/tests/fixtures/dispatch/make.ps1`.

## CLI

```powershell
cargo run -p orata-vm -- disasm crates/orata-dex/tests/fixtures/d8/d8-039.dex
```

`disasm` menampilkan bytecode semua method. Method yang tidak lolos pemeriksaan ditandai `# ditolak` dengan alasannya. Exit code 1 berarti file tidak bisa dibaca, 2 berarti salah pemakaian.

## Rancangan

[[0001-layout-objek|layout objek]], [[0002-gc|GC]], [[0003-model-thread|thread]], [[0004-frame-interpreter|frame]], dan [[0005-dex-tidak-valid|DEX tidak valid]].

Tes `workspace_policy` di crate ini menegakkan aturan repo: larangan `unsafe`, lint bersama, dan tautan dokumen. Lihat [[Alur Kerja]].
