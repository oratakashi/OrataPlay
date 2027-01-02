//! Memori dari OS: wilayah heap yang dicadangkan sekali dan di-commit sedikit demi sedikit
//! (ADR 0002), dan berkas yang dipetakan (ADR 0014).
//! Satu-satunya modul di crate ini yang memakai `unsafe`.

use std::ptr::NonNull;

pub(crate) struct Region {
    base: NonNull<u8>,
    reserved: usize,
    /// Byte dari `base` yang bisa dibaca dan ditulis.
    committed: usize,
}

// SAFETY: wilayah ini dimiliki penuh oleh `Region`. Akses ubahnya lewat `&mut self`.
unsafe impl Send for Region {}

impl Region {
    /// `reserve` harus kelipatan ukuran halaman OS dan lebih dari nol.
    pub(crate) fn new(reserve: usize) -> Option<Self> {
        Some(Self {
            base: os::reserve(reserve)?,
            reserved: reserve,
            committed: 0,
        })
    }

    /// Memperbesar bagian yang bisa dipakai sampai `len` byte. Memori baru bernilai nol.
    pub(crate) fn commit(&mut self, len: usize) -> bool {
        if len <= self.committed {
            return true;
        }
        if len > self.reserved {
            return false;
        }
        // SAFETY: `committed < len <= reserved`, jadi alamatnya di dalam wilayah.
        let start = unsafe { self.base.add(self.committed) };
        // SAFETY: rentangnya di dalam wilayah yang dicadangkan oleh `os::reserve`.
        let done = unsafe { os::commit(start, len - self.committed) };
        if done {
            self.committed = len;
        }
        done
    }

    pub(crate) fn bytes(&self) -> &[u8] {
        // SAFETY: `committed` byte pertama sudah di-commit dan terisi, dan peminjaman
        // `&self` mencegah penulisan selama slice hidup.
        unsafe { std::slice::from_raw_parts(self.base.as_ptr(), self.committed) }
    }

    pub(crate) fn bytes_mut(&mut self) -> &mut [u8] {
        // SAFETY: sama seperti `bytes`, dan `&mut self` menjamin slice ini satu-satunya.
        unsafe { std::slice::from_raw_parts_mut(self.base.as_ptr(), self.committed) }
    }
}

impl Drop for Region {
    fn drop(&mut self) {
        // SAFETY: `base` dan `reserved` berasal dari `os::reserve`, dilepas sekali.
        unsafe { os::release(self.base, self.reserved) }
    }
}

/// Isi sebuah berkas, hanya dibaca.
///
/// Di Windows dipetakan, bukan disalin: halamannya milik berkas, jadi tidak menambah memori
/// privat dan dipakai bersama oleh proses yang memetakan berkas yang sama (ADR 0014).
#[cfg(windows)]
pub(crate) struct Mapped {
    base: NonNull<u8>,
    len: usize,
    /// Dibuka tanpa izin tulis untuk pihak lain, jadi isinya tetap selama pemetaan hidup.
    _file: std::fs::File,
}

#[cfg(windows)]
impl Mapped {
    pub(crate) fn open(path: &std::path::Path) -> std::io::Result<Self> {
        use std::os::windows::fs::OpenOptionsExt;

        const FILE_SHARE_READ: u32 = 1;
        let file = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(path)?;
        let len = usize::try_from(file.metadata()?.len()).map_err(std::io::Error::other)?;
        let base = os::map(&file)?;
        Ok(Self {
            base,
            len,
            _file: file,
        })
    }
}

#[cfg(windows)]
impl std::ops::Deref for Mapped {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        // SAFETY: pemetaan mencakup `len` byte, hanya-baca, dan berkasnya tidak bisa diubah
        // selama `_file` terbuka.
        unsafe { std::slice::from_raw_parts(self.base.as_ptr(), self.len) }
    }
}

#[cfg(windows)]
impl Drop for Mapped {
    fn drop(&mut self) {
        // SAFETY: `base` dari `os::map`, dilepas sekali.
        unsafe { os::unmap(self.base) }
    }
}

/// Dipakai fuzzing di Linux, jadi cukup dibaca biasa.
#[cfg(unix)]
pub(crate) struct Mapped(Vec<u8>);

#[cfg(unix)]
impl Mapped {
    pub(crate) fn open(path: &std::path::Path) -> std::io::Result<Self> {
        std::fs::read(path).map(Self)
    }
}

#[cfg(unix)]
impl std::ops::Deref for Mapped {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.0
    }
}

#[cfg(windows)]
mod os {
    use std::ptr::{NonNull, null};

    use std::os::windows::io::AsRawHandle;

    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Memory::{
        CreateFileMappingW, FILE_MAP_READ, MEM_COMMIT, MEM_RELEASE, MEM_RESERVE,
        MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile, PAGE_NOACCESS, PAGE_READONLY, PAGE_READWRITE,
        UnmapViewOfFile, VirtualAlloc, VirtualFree,
    };

    /// Memetakan seluruh isi `file`. Gagal untuk berkas kosong.
    pub(super) fn map(file: &std::fs::File) -> std::io::Result<NonNull<u8>> {
        let handle = file.as_raw_handle();
        // SAFETY: `handle` milik `file` yang masih terbuka; atribut dan nama tidak dipakai.
        let mapping = unsafe { CreateFileMappingW(handle, null(), PAGE_READONLY, 0, 0, null()) };
        if mapping.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        // SAFETY: `mapping` sah, dan panjang 0 berarti seluruh berkas.
        let view = unsafe { MapViewOfFile(mapping, FILE_MAP_READ, 0, 0, 0) };
        let error = std::io::Error::last_os_error();
        // SAFETY: tampilan menahan pemetaannya sendiri, jadi handle-nya boleh ditutup.
        unsafe { CloseHandle(mapping) };
        NonNull::new(view.Value.cast()).ok_or(error)
    }

    /// # Safety
    /// `base` harus hasil `map` yang belum dilepas.
    pub(super) unsafe fn unmap(base: NonNull<u8>) {
        let view = MEMORY_MAPPED_VIEW_ADDRESS {
            Value: base.as_ptr().cast(),
        };
        // SAFETY: dijamin pemanggil.
        unsafe { UnmapViewOfFile(view) };
    }

    pub(super) fn reserve(len: usize) -> Option<NonNull<u8>> {
        // SAFETY: alamat dipilih sistem, jadi tidak menyentuh memori yang sudah ada.
        let base = unsafe { VirtualAlloc(null(), len, MEM_RESERVE, PAGE_NOACCESS) };
        NonNull::new(base.cast())
    }

    /// # Safety
    /// Rentang harus di dalam wilayah hasil `reserve`.
    pub(super) unsafe fn commit(start: NonNull<u8>, len: usize) -> bool {
        let start = start.as_ptr().cast();
        // SAFETY: dijamin pemanggil.
        !unsafe { VirtualAlloc(start, len, MEM_COMMIT, PAGE_READWRITE) }.is_null()
    }

    /// # Safety
    /// `base` harus hasil `reserve` yang belum dilepas.
    pub(super) unsafe fn release(base: NonNull<u8>, _len: usize) {
        // SAFETY: dijamin pemanggil.
        unsafe { VirtualFree(base.as_ptr().cast(), 0, MEM_RELEASE) };
    }
}

/// Dipakai fuzzing di Linux.
#[cfg(unix)]
mod os {
    use std::ptr::{NonNull, null_mut};

    pub(super) fn reserve(len: usize) -> Option<NonNull<u8>> {
        let flags = libc::MAP_PRIVATE | libc::MAP_ANON;
        // SAFETY: alamat dipilih sistem, jadi tidak menyentuh memori yang sudah ada.
        let base = unsafe { libc::mmap(null_mut(), len, libc::PROT_NONE, flags, -1, 0) };
        if base == libc::MAP_FAILED {
            return None;
        }
        NonNull::new(base.cast())
    }

    /// # Safety
    /// Rentang harus di dalam wilayah hasil `reserve` dan selaras halaman.
    pub(super) unsafe fn commit(start: NonNull<u8>, len: usize) -> bool {
        let access = libc::PROT_READ | libc::PROT_WRITE;
        // SAFETY: dijamin pemanggil.
        unsafe { libc::mprotect(start.as_ptr().cast(), len, access) == 0 }
    }

    /// # Safety
    /// `base` dan `len` harus dari `reserve` yang belum dilepas.
    pub(super) unsafe fn release(base: NonNull<u8>, len: usize) {
        // SAFETY: dijamin pemanggil.
        unsafe { libc::munmap(base.as_ptr().cast(), len) };
    }
}
