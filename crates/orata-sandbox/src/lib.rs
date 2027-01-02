//! Sandbox Windows untuk proses aplikasi (docs/adr/0009-sandbox.md).
//!
//! Transport IPC cukup dua `std::io::pipe`, satu per arah. Ujung milik anak
//! diberikan ke [`spawn`], dan anak membukanya dengan [`from_arg`].

#![cfg(windows)]

mod data;
mod file;
mod pipe;
mod process;
mod profile;
mod security;

use std::ffi::OsStr;
use std::io;
use std::os::windows::ffi::OsStrExt;

use windows_sys::core::BOOL;

pub use data::{AppDirs, DataRoot, check_package_name, is_device_name};
pub use file::{Access, open_beneath};
pub use pipe::{PipeServer, connect_pipe};
pub use process::{Child, from_arg, from_value, spawn};
pub use profile::Profile;
pub use security::user_sid;

/// Byte acak kriptografis dari OS.
pub fn random(bytes: &mut [u8]) -> io::Result<()> {
    use windows_sys::Win32::Security::Cryptography::{
        BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom,
    };
    let length = u32::try_from(bytes.len()).map_err(|_| invalid("terlalu panjang"))?;
    // SAFETY: buffer sepanjang `length`.
    let status = unsafe {
        BCryptGenRandom(
            std::ptr::null_mut(),
            bytes.as_mut_ptr(),
            length,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    match status >= 0 {
        true => Ok(()),
        false => Err(io::Error::other("BCryptGenRandom gagal")),
    }
}

/// UTF-16 diakhiri nol. Nol di tengah ditolak, karena akan memotong teks diam-diam.
fn wide(text: impl AsRef<OsStr>) -> io::Result<Vec<u16>> {
    let mut wide: Vec<u16> = text.as_ref().encode_wide().collect();
    if wide.contains(&0) {
        return Err(invalid("teks berisi karakter nol"));
    }
    wide.push(0);
    Ok(wide)
}

/// Hasil `BOOL` Win32. Harus dipanggil langsung setelah fungsinya.
fn check(ok: BOOL) -> io::Result<()> {
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

fn invalid(reason: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, reason)
}
