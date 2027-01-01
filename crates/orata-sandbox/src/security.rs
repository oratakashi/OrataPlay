//! SID pengguna dan security descriptor dari SDDL.

use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

use crate::profile::sid_text;
use crate::{check, wide};

/// Security descriptor yang dialokasikan Windows.
pub(crate) struct Descriptor(*mut std::ffi::c_void);

impl Descriptor {
    pub(crate) fn new(sddl: &str) -> io::Result<Self> {
        let sddl = wide(sddl)?;
        let mut descriptor = null_mut();
        // SAFETY: `sddl` diakhiri nol, dan `descriptor` tempat hasil yang sah.
        check(unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                SDDL_REVISION_1,
                &mut descriptor,
                null_mut(),
            )
        })?;
        Ok(Self(descriptor))
    }

    /// Berlaku selama `self` hidup. Handle yang dibuat tidak bisa diwarisi.
    pub(crate) fn attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.0,
            bInheritHandle: 0,
        }
    }
}

impl Drop for Descriptor {
    fn drop(&mut self) {
        // SAFETY: dialokasikan fungsi konversi dan tidak dipakai lagi.
        unsafe { LocalFree(self.0) };
    }
}

/// SID pengguna yang menjalankan proses ini, dalam bentuk `S-1-5-...`.
pub fn user_sid() -> io::Result<String> {
    let mut token = null_mut();
    // SAFETY: tidak ada argumen.
    let process = unsafe { GetCurrentProcess() };
    // SAFETY: handle proses sendiri selalu sah, dan `token` tempat hasil yang sah.
    check(unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) })?;
    // SAFETY: handle baru milik kita, ditutup oleh `OwnedHandle`.
    let token = unsafe { OwnedHandle::from_raw_handle(token) };
    // `TOKEN_USER` beserta SID-nya paling besar beberapa puluh byte.
    let mut buffer = [0u64; 32];
    let mut length = 0;
    // SAFETY: `buffer` selaras dan panjangnya diberikan dengan benar.
    check(unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TokenUser,
            buffer.as_mut_ptr().cast(),
            size_of_val(&buffer) as u32,
            &mut length,
        )
    })?;
    // SAFETY: panggilan berhasil, jadi awal `buffer` berisi `TOKEN_USER`.
    let user = unsafe { &*buffer.as_ptr().cast::<TOKEN_USER>() };
    sid_text(user.User.Sid)
}
