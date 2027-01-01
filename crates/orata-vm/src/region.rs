//! Wilayah alamat yang dicadangkan sekali dan di-commit sedikit demi sedikit (ADR 0002).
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

#[cfg(windows)]
mod os {
    use std::ptr::{NonNull, null};

    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_NOACCESS, PAGE_READWRITE, VirtualAlloc,
        VirtualFree,
    };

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
