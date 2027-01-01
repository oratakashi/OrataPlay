//! Membuka file untuk aplikasi, dan hak akses handle yang diserahkan kepadanya
//! (docs/adr/0011-akses-file.md).

use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::ptr::{null, null_mut};

use windows_sys::Wdk::Foundation::OBJECT_ATTRIBUTES;
use windows_sys::Wdk::Storage::FileSystem::{
    FILE_COMPLETE_IF_OPLOCKED, FILE_NON_DIRECTORY_FILE, FILE_OPEN, FILE_OPEN_IF,
    FILE_SYNCHRONOUS_IO_NONALERT, NtCreateFile,
};
use windows_sys::Win32::Foundation::{
    OBJ_CASE_INSENSITIVE, OBJ_DONT_REPARSE, RtlNtStatusToDosError, STATUS_OPLOCK_BREAK_IN_PROGRESS,
    UNICODE_STRING,
};
use windows_sys::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, FILE_APPEND_DATA, FILE_FLAG_BACKUP_SEMANTICS, FILE_READ_ATTRIBUTES,
    FILE_READ_DATA, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_WRITE_DATA,
    GetFileInformationByHandle, SYNCHRONIZE,
};
use windows_sys::Win32::System::IO::IO_STATUS_BLOCK;

use crate::{check, invalid, wide};

/// Apa yang boleh dilakukan dengan file yang dibuka.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// File harus sudah ada.
    Read,
    /// Dibuat kalau belum ada, dikosongkan kalau sudah.
    Write,
    /// Dibuat kalau belum ada, isinya dipertahankan.
    ReadWrite,
}

impl Access {
    /// Tanpa hapus, ubah ACL, atau ubah pemilik.
    pub(crate) fn mask(self) -> u32 {
        let read = FILE_READ_DATA;
        let write = FILE_WRITE_DATA | FILE_APPEND_DATA;
        let data = match self {
            Self::Read => read,
            Self::Write => write,
            Self::ReadWrite => read | write,
        };
        data | FILE_READ_ATTRIBUTES | SYNCHRONIZE
    }
}

/// Membuka file biasa bernama `names` di bawah `base`.
///
/// Tidak ada reparse point yang diikuti, di tingkat mana pun di bawah `base`, jadi
/// hasilnya tidak bisa berada di luar `base`. File dengan hard link lain ditolak.
/// Setiap nama harus sudah diperiksa pemanggil: tanpa pemisah path dan tanpa `..`.
pub fn open_beneath(base: &Path, names: &[&str], access: Access) -> io::Result<File> {
    if names.is_empty()
        || names
            .iter()
            .any(|name| matches!(*name, "" | "." | "..") || name.contains(['\\', '/', ':']))
    {
        return Err(invalid("nama file tidak sah"));
    }
    let base = OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(base)?;
    // Tanpa nol penutup: panjangnya ada di `UNICODE_STRING`.
    let mut name = wide(names.join("\\"))?;
    name.pop();
    let length = u16::try_from(name.len() * 2).map_err(|_| invalid("path terlalu panjang"))?;
    let name = UNICODE_STRING {
        Length: length,
        MaximumLength: length,
        Buffer: name.as_mut_ptr(),
    };
    let attributes = OBJECT_ATTRIBUTES {
        Length: size_of::<OBJECT_ATTRIBUTES>() as u32,
        RootDirectory: base.as_raw_handle(),
        ObjectName: &name,
        Attributes: OBJ_CASE_INSENSITIVE | OBJ_DONT_REPARSE,
        SecurityDescriptor: null(),
        SecurityQualityOfService: null(),
    };
    let disposition = match access {
        Access::Read => FILE_OPEN,
        Access::Write | Access::ReadWrite => FILE_OPEN_IF,
    };
    let mut handle = null_mut();
    // SAFETY: struktur C yang sah kalau semua byte-nya nol.
    let mut result: IO_STATUS_BLOCK = unsafe { std::mem::zeroed() };
    // SAFETY: `attributes` beserta `name` dan `base` hidup selama panggilan, dan
    // tanpa atribut tambahan pointernya boleh null dengan panjang nol.
    let status = unsafe {
        NtCreateFile(
            &mut handle,
            access.mask(),
            &attributes,
            &mut result,
            null(),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            disposition,
            // `COMPLETE_IF_OPLOCKED`: aplikasi yang memegang oplock pada filenya
            // sendiri tidak boleh menahan pembukaan ini.
            FILE_NON_DIRECTORY_FILE | FILE_SYNCHRONOUS_IO_NONALERT | FILE_COMPLETE_IF_OPLOCKED,
            null(),
            0,
        )
    };
    if status < 0 {
        // SAFETY: hanya menerjemahkan angka.
        let code = unsafe { RtlNtStatusToDosError(status) };
        return Err(io::Error::from_raw_os_error(code as i32));
    }
    // SAFETY: panggilan berhasil, jadi handle baru ini milik kita.
    let file = File::from(unsafe { OwnedHandle::from_raw_handle(handle) });
    if status == STATUS_OPLOCK_BREAK_IN_PROGRESS {
        return Err(io::ErrorKind::ResourceBusy.into());
    }
    // SAFETY: struktur C yang sah kalau semua byte-nya nol.
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: handle milik `file`, dan `info` tempat hasil yang sah.
    check(unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) })?;
    // Hard link bisa menunjuk file di luar `base` yang tidak terbaca aplikasinya.
    if info.nNumberOfLinks > 1 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    // Setelah pemeriksaan, supaya file yang ditolak tidak sempat dikosongkan.
    if access == Access::Write {
        file.set_len(0)?;
    }
    Ok(file)
}
