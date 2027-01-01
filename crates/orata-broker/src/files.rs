//! Path Android virtual dari aplikasi, dipetakan ke folder host miliknya.
//! Aplikasi tidak pernah mengirim atau menerima path host.

use std::fs::File;

use orata_ipc::OpenMode;
use orata_sandbox::{Access, DataRoot, is_device_name, open_beneath};

/// `PATH_MAX` Android.
const MAX_PATH: usize = 4096;

pub(crate) fn open(
    root: &DataRoot,
    package: &str,
    path: &str,
    mode: OpenMode,
) -> Result<(File, Access), String> {
    let inside = resolve(package, path)?;
    let mut names = vec!["apps", package, "data"];
    names.extend(inside);
    let access = match mode {
        OpenMode::Read => Access::Read,
        OpenMode::Write => Access::Write,
        OpenMode::ReadWrite => Access::ReadWrite,
    };
    // Teks error Windows tidak memuat path, jadi aman diteruskan ke aplikasi.
    let file = open_beneath(root.path(), &names, access).map_err(|error| error.to_string())?;
    Ok((file, access))
}

/// Nama-nama di bawah folder `data` milik `package`.
///
/// shortcut: Android membedakan huruf besar dan Windows tidak, jadi `a` dan `A`
/// adalah file yang sama. Perlu folder case-sensitive kalau ada aplikasi yang butuh.
fn resolve<'a>(package: &str, path: &'a str) -> Result<Vec<&'a str>, String> {
    if path.len() > MAX_PATH {
        return Err("path terlalu panjang".into());
    }
    let rest = ["/data/data/", "/data/user/0/"]
        .iter()
        .find_map(|prefix| path.strip_prefix(prefix))
        .and_then(|rest| rest.strip_prefix(package))
        .and_then(|rest| rest.strip_prefix('/'))
        .ok_or("path di luar data aplikasi")?;
    let names: Vec<&str> = rest.split('/').collect();
    if !names.iter().all(|name| is_safe(name)) {
        return Err("nama file tidak sah".into());
    }
    Ok(names)
}

/// Nama yang berarti sama di NTFS dan di Explorer.
fn is_safe(name: &str) -> bool {
    !name.is_empty()
        // Windows membuang titik dan spasi di akhir. Ini juga menolak `.` dan `..`.
        && !name.ends_with(['.', ' '])
        // `:` mencakup alternate data stream dan huruf drive.
        && !name.contains(|c: char| c.is_control() || r#"\:*?"<>|"#.contains(c))
        && name.encode_utf16().count() <= 255
        && !is_device_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP: &str = "a.b";

    #[test]
    fn maps_both_data_aliases() {
        for prefix in ["/data/data/a.b/", "/data/user/0/a.b/"] {
            let path = format!("{prefix}files/.hidden/x y.txt");
            assert_eq!(
                resolve(APP, &path).unwrap(),
                ["files", ".hidden", "x y.txt"]
            );
        }
    }

    #[test]
    fn rejects_everything_else() {
        let long = format!("/data/data/a.b/{}", "x/".repeat(MAX_PATH));
        let long_name = format!("/data/data/a.b/{}", "x".repeat(256));
        let outside = [
            "",
            "files/x",
            r"C:\Windows\win.ini",
            r"\\server\share\x",
            "/data/data/a.b",
            "/data/data/a.bc/x",
            "/data/data/c.d/x",
            "/data/data/A.B/x",
            "/storage/emulated/0/x",
        ];
        let names = [
            "",
            "x/",
            "x//y",
            ".",
            "..",
            "x/../../y",
            "...",
            "x.",
            "x ",
            r"..\y",
            r"x\y",
            "x:stream",
            "x::$DATA",
            "C:",
            "x*",
            "x?",
            "x|y",
            "x\"",
            "x<y",
            "x\0",
            "x\n",
            "NUL",
            "nul.txt",
            "CON ",
            "Com1",
            "lpt¹.log",
            "conin$",
        ];
        for path in outside
            .map(String::from)
            .into_iter()
            .chain([long, long_name])
        {
            assert!(resolve(APP, &path).is_err(), "{path:?}");
        }
        for name in names {
            let path = format!("/data/data/a.b/{name}");
            assert!(resolve(APP, &path).is_err(), "{name:?}");
        }
        // Yang mirip nama perangkat tetapi bukan.
        for name in ["console", "com", "com10", "nulls.txt", "a.nul"] {
            assert!(
                resolve(APP, &format!("/data/data/a.b/{name}")).is_ok(),
                "{name}"
            );
        }
    }
}
