//! Named pipe yang hanya bisa dibuka pengguna ini, untuk pemanggilan broker kedua.
//!
//! Handle-nya sinkron, jadi baca dan tulis harus bergantian.

use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{ERROR_PIPE_CONNECTED, INVALID_HANDLE_VALUE, LocalFree};
use windows_sys::Win32::Security::Authorization::{GetSecurityInfo, SE_KERNEL_OBJECT};
use windows_sys::Win32::Security::OWNER_SECURITY_INFORMATION;
use windows_sys::Win32::Storage::FileSystem::{
    FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX, SECURITY_IDENTIFICATION,
};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE,
    PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};

use crate::profile::sid_text;
use crate::security::{Descriptor, user_sid};
use crate::{check, wide};

/// Satu instance yang menunggu satu klien.
pub struct PipeServer(OwnedHandle);

impl PipeServer {
    /// `first` gagal dengan `PermissionDenied` kalau nama itu sudah dipakai, jadi
    /// hanya satu proses yang bisa menjadi pemiliknya.
    pub fn new(name: &str, first: bool) -> io::Result<Self> {
        let user = user_sid()?;
        // Pemilik ditulis eksplisit, karena proses elevated memakai `Administrators`.
        let descriptor = Descriptor::new(&format!("O:{user}D:P(A;;GA;;;{user})(A;;GA;;;SY)"))?;
        let attributes = descriptor.attributes();
        let name = wide(name)?;
        let first = if first {
            FILE_FLAG_FIRST_PIPE_INSTANCE
        } else {
            0
        };
        // SAFETY: nama diakhiri nol, dan `attributes` hidup selama panggilan.
        let pipe = unsafe {
            CreateNamedPipeW(
                name.as_ptr(),
                PIPE_ACCESS_DUPLEX | first,
                PIPE_TYPE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                PIPE_UNLIMITED_INSTANCES,
                4096,
                4096,
                0,
                &attributes,
            )
        };
        if pipe == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: handle baru milik kita.
        Ok(Self(unsafe { OwnedHandle::from_raw_handle(pipe) }))
    }

    /// Menunggu klien.
    pub fn accept(self) -> io::Result<File> {
        // SAFETY: handle pipe milik `self`, tanpa overlapped.
        let ok = unsafe { ConnectNamedPipe(self.0.as_raw_handle(), null_mut()) };
        if let Err(error) = check(ok)
            // Klien sudah tersambung sebelum kita menunggu.
            && error.raw_os_error() != Some(ERROR_PIPE_CONNECTED as i32)
        {
            return Err(error);
        }
        Ok(File::from(self.0))
    }
}

/// Membuka pipe milik pengguna ini. Gagal dengan `NotFound` kalau tidak ada.
pub fn connect_pipe(name: &str) -> io::Result<File> {
    let pipe = OpenOptions::new()
        .read(true)
        .write(true)
        // Server hanya boleh tahu siapa kita, bukan bertindak sebagai kita.
        .security_qos_flags(SECURITY_IDENTIFICATION)
        .open(name)?;
    let mut owner = null_mut();
    let mut descriptor = null_mut();
    // SAFETY: handle pipe milik `pipe`, dan kedua keluaran tempat hasil yang sah.
    let status = unsafe {
        GetSecurityInfo(
            pipe.as_raw_handle(),
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut owner,
            null_mut(),
            null_mut(),
            null_mut(),
            &mut descriptor,
        )
    };
    if status != 0 {
        return Err(io::Error::from_raw_os_error(status as i32));
    }
    let owner = sid_text(owner);
    // SAFETY: dialokasikan `GetSecurityInfo`; `owner` di dalamnya sudah disalin.
    unsafe { LocalFree(descriptor) };
    // Pengguna lain bisa lebih dulu membuat nama yang sama.
    if owner? != user_sid()? {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "pipe milik pengguna lain",
        ));
    }
    Ok(pipe)
}
