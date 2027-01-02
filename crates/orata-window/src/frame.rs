//! Piksel satu frame RGBA di section tanpa berkas.
//!
//! Lawan bisa menulis kapan saja, jadi isinya tidak pernah dipinjam sebagai slice: hanya
//! disalin lewat pointer.

use std::io;
use std::os::windows::io::{AsHandle, AsRawHandle, BorrowedHandle, FromRawHandle, OwnedHandle};
use std::ptr::{NonNull, null};

use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_WRITE, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile, PAGE_READWRITE,
    UnmapViewOfFile,
};

/// Sisi terpanjang sebuah frame. Ukurannya datang dari aplikasi.
pub const MAX_SIDE: u32 = 4096;

pub struct Frame {
    section: OwnedHandle,
    view: NonNull<u8>,
    width: u32,
    height: u32,
}

// SAFETY: tampilan milik `Frame` dan hanya diakses lewat salinan pointer.
unsafe impl Send for Frame {}

impl Frame {
    /// Section baru berukuran `width` x `height`, terisi nol.
    pub fn create(width: u32, height: u32) -> io::Result<Self> {
        let size = size(width, height)?;
        // SAFETY: tanpa berkas, nama, dan atribut keamanan; ukurannya di bawah 4 GiB.
        let section = unsafe {
            CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                null(),
                PAGE_READWRITE,
                0,
                size as u32,
                null(),
            )
        };
        if section.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: handle baru milik kita.
        let section = unsafe { OwnedHandle::from_raw_handle(section) };
        Self::open(section, width, height)
    }

    /// Memetakan `section`. Gagal kalau section-nya lebih kecil dari ukuran yang diminta.
    pub fn open(section: OwnedHandle, width: u32, height: u32) -> io::Result<Self> {
        let size = size(width, height)?;
        // SAFETY: handle milik `section`, dan Windows memeriksa `size` terhadap section-nya.
        let view = unsafe { MapViewOfFile(section.as_raw_handle(), FILE_MAP_WRITE, 0, 0, size) };
        let view = NonNull::new(view.Value.cast()).ok_or_else(io::Error::last_os_error)?;
        Ok(Self {
            section,
            view,
            width,
            height,
        })
    }

    pub fn section(&self) -> BorrowedHandle<'_> {
        self.section.as_handle()
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Byte seluruh frame.
    fn len(&self) -> usize {
        self.width as usize * self.height as usize * 4
    }

    /// Menyalin `pixels` ke frame. `false` kalau panjangnya bukan satu frame.
    pub fn write(&mut self, pixels: &[u8]) -> bool {
        if pixels.len() != self.len() {
            return false;
        }
        // SAFETY: tampilan sepanjang `len` byte, dan `pixels` bukan bagian darinya.
        unsafe {
            self.view
                .as_ptr()
                .copy_from_nonoverlapping(pixels.as_ptr(), pixels.len())
        };
        true
    }

    /// Salinan isi frame.
    pub fn read(&self) -> Vec<u8> {
        let mut pixels = vec![0; self.len()];
        let into = pixels.as_mut_ptr();
        // SAFETY: tampilan dan `pixels` sama-sama sepanjang `len` byte dan tidak bertumpuk.
        unsafe { into.copy_from_nonoverlapping(self.view.as_ptr(), pixels.len()) };
        pixels
    }
}

impl Drop for Frame {
    fn drop(&mut self) {
        let view = MEMORY_MAPPED_VIEW_ADDRESS {
            Value: self.view.as_ptr().cast(),
        };
        // SAFETY: `view` dari `MapViewOfFile`, dilepas sekali.
        unsafe { UnmapViewOfFile(view) };
    }
}

fn size(width: u32, height: u32) -> io::Result<usize> {
    let side = 1..=MAX_SIDE;
    if side.contains(&width) && side.contains(&height) {
        Ok(width as usize * height as usize * 4)
    } else {
        Err(io::Error::other("ukuran frame ditolak"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_view_sees_the_pixels() {
        let mut app = Frame::create(2, 1).unwrap();
        let section = app.section().try_clone_to_owned().unwrap();
        let broker = Frame::open(section, 2, 1).unwrap();
        assert!(app.write(&[1, 2, 3, 4, 5, 6, 7, 8]));
        assert_eq!(broker.read(), [1, 2, 3, 4, 5, 6, 7, 8]);
        assert!(!app.write(&[0; 4]));
        let section = app.section().try_clone_to_owned().unwrap();
        // Lebih besar dari section-nya.
        assert!(Frame::open(section, 4096, 4096).is_err());
        assert!(Frame::create(0, 1).is_err());
        assert!(Frame::create(1, MAX_SIDE + 1).is_err());
    }
}
