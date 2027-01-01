//! Folder data OrataPlay dan ACL-nya (PRD bagian Lokasi data).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, MAX_PATH};
use windows_sys::Win32::Storage::FileSystem::{
    CreateDirectoryW, GetVolumeInformationW, GetVolumePathNameW,
};
use windows_sys::Win32::System::SystemServices::FILE_PERSISTENT_ACLS;

use crate::profile::Profile;
use crate::security::{Descriptor, user_sid};
use crate::{check, invalid, wide};

/// Akar data, biasanya `%LOCALAPPDATA%\OrataPlay`.
pub struct DataRoot {
    root: PathBuf,
    /// ACE untuk pengguna dan SYSTEM, dipakai setiap folder.
    owner: String,
}

/// Folder milik satu aplikasi.
pub struct AppDirs {
    /// Hanya bisa dibaca aplikasinya.
    pub code: PathBuf,
    /// Bisa dibaca dan ditulis aplikasinya, tetapi tidak dieksekusi.
    pub data: PathBuf,
}

impl DataRoot {
    /// Membuat `root` beserta `image`, `apps`, `state`, dan `logs`. Folder induk
    /// `root` harus sudah ada, di filesystem yang mendukung ACL.
    pub fn create(root: impl Into<PathBuf>) -> io::Result<Self> {
        let root = root.into();
        require_acls(&root)?;
        let user = user_sid()?;
        let data = Self {
            root,
            owner: format!("(A;OICI;FA;;;{user})(A;OICI;FA;;;SY)"),
        };
        data.make(&data.root, "")?;
        // `AC` adalah ALL APPLICATION PACKAGES: image dibaca semua aplikasi.
        data.make(&data.root.join("image"), "(A;OICI;FRFX;;;AC)")?;
        for name in ["apps", "state", "logs"] {
            data.make(&data.root.join(name), "")?;
        }
        Ok(data)
    }

    pub fn path(&self) -> &Path {
        &self.root
    }

    pub fn image(&self) -> PathBuf {
        self.root.join("image")
    }

    pub fn state(&self) -> PathBuf {
        self.root.join("state")
    }

    /// Membuat `apps\<package>` beserta `code` dan `data` untuk profil ini.
    pub fn app(&self, profile: &Profile) -> io::Result<AppDirs> {
        // Nama paket sudah diperiksa `Profile::create`, jadi aman sebagai nama folder.
        let app = self.root.join("apps").join(profile.package());
        let dirs = AppDirs {
            code: app.join("code"),
            data: app.join("data"),
        };
        let sid = profile.sid_text();
        self.make(&app, "")?;
        self.make(&dirs.code, &format!("(A;OICI;FRFX;;;{sid})"))?;
        self.make(&dirs.data, &format!("(A;OICI;FRFWSD;;;{sid})"))?;
        Ok(dirs)
    }

    /// Folder lahir dengan ACL-nya, tanpa warisan. Yang sudah ada tidak diubah,
    /// supaya isi buatan aplikasi tidak pernah ditelusuri saat menulis ACL.
    fn make(&self, path: &Path, extra: &str) -> io::Result<()> {
        let descriptor = Descriptor::new(&format!("D:P{}{extra}", self.owner))?;
        let attributes = descriptor.attributes();
        let name = wide(path)?;
        // SAFETY: nama diakhiri nol, dan `attributes` hidup selama panggilan.
        let made = check(unsafe { CreateDirectoryW(name.as_ptr(), &attributes) });
        match made {
            Err(error) if error.raw_os_error() == Some(ERROR_ALREADY_EXISTS as i32) => {
                // Windows tidak membedakan huruf besar, Android membedakannya. Tanpa
                // ini, dua paket berbeda bisa berbagi satu folder.
                if fs::canonicalize(path)?.file_name() != path.file_name() {
                    return Err(io::Error::new(
                        io::ErrorKind::AlreadyExists,
                        format!("{} sudah ada dengan huruf lain", path.display()),
                    ));
                }
                Ok(())
            }
            other => other,
        }
    }
}

/// Package name Android. Nilainya berasal dari APK dan dipakai sebagai nama folder.
pub fn check_package_name(package: &str) -> io::Result<()> {
    let segment = |segment: &str| {
        segment.starts_with(|c: char| c.is_ascii_alphabetic())
            && segment
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    };
    if package.len() <= 255
        && package.contains('.')
        && package.split('.').all(segment)
        && !is_device_name(package)
    {
        Ok(())
    } else {
        Err(invalid("package name tidak sah"))
    }
}

/// Nama yang oleh Win32 dibaca sebagai perangkat, dengan atau tanpa ekstensi.
pub fn is_device_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default();
    let stem = stem.trim_end_matches(' ').to_ascii_lowercase();
    let port = stem
        .strip_prefix("com")
        .or_else(|| stem.strip_prefix("lpt"));
    matches!(
        stem.as_str(),
        "con" | "prn" | "aux" | "nul" | "conin$" | "conout$"
    ) || port.is_some_and(|number| {
        let mut chars = number.chars();
        matches!(chars.next(), Some('0'..='9' | '¹' | '²' | '³')) && chars.next().is_none()
    })
}

/// Di filesystem tanpa ACL, seperti exFAT, semua aplikasi bisa membaca semuanya.
fn require_acls(root: &Path) -> io::Result<()> {
    let existing = root
        .ancestors()
        .find(|path| path.exists())
        .ok_or_else(|| invalid("akar data tidak punya folder induk"))?;
    let path = wide(existing)?;
    let mut volume = [0u16; MAX_PATH as usize + 1];
    // SAFETY: `path` diakhiri nol dan panjang `volume` diberikan dengan benar.
    check(unsafe { GetVolumePathNameW(path.as_ptr(), volume.as_mut_ptr(), volume.len() as u32) })?;
    let mut flags = 0;
    // SAFETY: `volume` diisi dan diakhiri nol; keluaran yang tidak diminta null.
    check(unsafe {
        GetVolumeInformationW(
            volume.as_ptr(),
            null_mut(),
            0,
            null_mut(),
            null_mut(),
            &mut flags,
            null_mut(),
            0,
        )
    })?;
    if flags & FILE_PERSISTENT_ACLS == 0 {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            format!("{} ada di filesystem tanpa ACL", root.display()),
        ));
    }
    Ok(())
}
