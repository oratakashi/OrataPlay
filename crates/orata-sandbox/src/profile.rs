//! Profil AppContainer, satu per package name.

use std::fmt::Write;
use std::io;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, LocalFree};
use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows_sys::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};
use windows_sys::Win32::Security::Isolation::{
    CreateAppContainerProfile, DeleteAppContainerProfile, DeriveAppContainerSidFromAppContainerName,
};
use windows_sys::Win32::Security::{FreeSid, GetLengthSid, PSID};

use crate::{check_package_name, wide};

/// Profil AppContainer milik satu aplikasi.
pub struct Profile {
    package: String,
    name: String,
    /// Salinan SID. `u32` supaya selarasnya cocok dengan struktur `SID`.
    sid: Vec<u32>,
    sid_text: String,
}

impl Profile {
    /// Membuat profil, atau membuka yang sudah ada.
    pub fn create(package: &str) -> io::Result<Self> {
        check_package_name(package)?;
        let name = profile_name(package)?;
        let wide_name = wide(&name)?;
        let mut sid: PSID = null_mut();
        // SAFETY: nama diakhiri nol dan hidup selama panggilan, tanpa kapabilitas.
        let mut result = unsafe {
            CreateAppContainerProfile(
                wide_name.as_ptr(),
                wide_name.as_ptr(),
                wide_name.as_ptr(),
                null(),
                0,
                &mut sid,
            )
        };
        if result == (0x8007_0000 | ERROR_ALREADY_EXISTS) as i32 {
            // SAFETY: nama diakhiri nol, dan `sid` tempat hasil yang sah.
            result =
                unsafe { DeriveAppContainerSidFromAppContainerName(wide_name.as_ptr(), &mut sid) };
        }
        if result < 0 {
            return Err(io::Error::from_raw_os_error(result));
        }
        let text = sid_text(sid);
        // SAFETY: `sid` baru saja diisi Windows dan sah sampai `FreeSid`.
        let length = unsafe { GetLengthSid(sid) } as usize;
        let mut copy = vec![0u32; length.div_ceil(4)];
        // SAFETY: sumber sepanjang `length` byte, tujuan paling sedikit sepanjang itu.
        unsafe {
            sid.cast::<u8>()
                .copy_to_nonoverlapping(copy.as_mut_ptr().cast(), length)
        };
        // SAFETY: `sid` dialokasikan fungsi di atas dan tidak dipakai lagi.
        unsafe { FreeSid(sid) };
        Ok(Self {
            package: package.to_owned(),
            name,
            sid: copy,
            sid_text: text?,
        })
    }

    /// Menghapus profil beserta folder dan registry miliknya. Data di `apps\` tetap ada.
    pub fn delete(package: &str) -> io::Result<()> {
        check_package_name(package)?;
        let name = wide(profile_name(package)?)?;
        // SAFETY: nama diakhiri nol dan hidup selama panggilan.
        let result = unsafe { DeleteAppContainerProfile(name.as_ptr()) };
        if result < 0 {
            return Err(io::Error::from_raw_os_error(result));
        }
        Ok(())
    }

    pub fn package(&self) -> &str {
        &self.package
    }

    /// Nama profil, juga nama foldernya di `%LOCALAPPDATA%\Packages`.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// SID dalam bentuk `S-1-15-2-...`.
    pub fn sid_text(&self) -> &str {
        &self.sid_text
    }

    /// Berlaku selama profil ini hidup. Windows hanya membacanya.
    pub(crate) fn sid(&self) -> PSID {
        self.sid.as_ptr().cast_mut().cast()
    }
}

/// `orata.` lalu 128 bit pertama SHA-256, karena nama profil paling panjang 64 karakter.
fn profile_name(package: &str) -> io::Result<String> {
    let mut hash = [0u8; 32];
    // SAFETY: input dan output sah sepanjang yang disebut, tanpa kunci.
    let status = unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            null(),
            0,
            package.as_ptr(),
            package.len() as u32,
            hash.as_mut_ptr(),
            hash.len() as u32,
        )
    };
    if status < 0 {
        return Err(io::Error::other(format!("BCryptHash gagal: {status:#x}")));
    }
    let mut name = String::from("orata.");
    for byte in &hash[..16] {
        let _ = write!(name, "{byte:02x}");
    }
    Ok(name)
}

/// `sid` harus menunjuk SID yang sah.
pub(crate) fn sid_text(sid: PSID) -> io::Result<String> {
    let mut text = null_mut();
    // SAFETY: pemanggil menjamin `sid` sah, dan `text` tempat hasil yang sah.
    crate::check(unsafe { ConvertSidToStringSidW(sid, &mut text) })?;
    let mut length = 0;
    loop {
        // SAFETY: Windows mengembalikan teks yang diakhiri nol, dan belum terlewati.
        let next = unsafe { text.add(length) };
        // SAFETY: `next` masih di dalam teks itu.
        if unsafe { *next } == 0 {
            break;
        }
        length += 1;
    }
    // SAFETY: `length` karakter sebelum nol baru saja dibaca.
    let slice = unsafe { std::slice::from_raw_parts(text, length) };
    let result = String::from_utf16_lossy(slice);
    // SAFETY: dialokasikan `ConvertSidToStringSidW` dan tidak dipakai lagi.
    unsafe { LocalFree(text.cast()) };
    Ok(result)
}
