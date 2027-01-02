//! File untuk `libcore.io.Linux` (P2-04), di balik folder data yang ditentukan pemanggil.
//! Tanpa folder itu semua path ditolak.
//!
//! shortcut: VM membuka file sendiri. Di sandbox ia tidak punya hak itu; pembukaan harus
//! lewat broker (ADR 0011) begitu VM dijalankan di bawahnya.

use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::time::UNIX_EPOCH;

use super::thread::Cx;
use super::{Exec, Unwind};
use crate::InvokeKind;
use crate::class::ClassId;
use crate::heap::ObjRef;
use crate::vm::VmError;

/// Folder data aplikasi menurut aplikasi; juga folder kerjanya.
pub(crate) const APP_DIR: &str = "/data/data/app";

/// Errno bionic beserta teksnya.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Errno(u32, &'static str);

const ENOENT: Errno = Errno(2, "No such file or directory");
const EIO: Errno = Errno(5, "I/O error");
const EBADF: Errno = Errno(9, "Bad file descriptor");
const EACCES: Errno = Errno(13, "Permission denied");
const EBUSY: Errno = Errno(16, "Device or resource busy");
const EEXIST: Errno = Errno(17, "File exists");
const EXDEV: Errno = Errno(18, "Cross-device link");
const ENOTDIR: Errno = Errno(20, "Not a directory");
const EISDIR: Errno = Errno(21, "Is a directory");
const EINVAL: Errno = Errno(22, "Invalid argument");
const EMFILE: Errno = Errno(24, "Too many open files");
const ENOSPC: Errno = Errno(28, "No space left on device");
const EROFS: Errno = Errno(30, "Read-only file system");
const ENAMETOOLONG: Errno = Errno(36, "File name too long");
const ENOTEMPTY: Errno = Errno(39, "Directory not empty");

const ALL: &[Errno] = &[
    ENOENT,
    EIO,
    EBADF,
    EACCES,
    EBUSY,
    EEXIST,
    EXDEV,
    ENOTDIR,
    EISDIR,
    EINVAL,
    EMFILE,
    ENOSPC,
    EROFS,
    ENAMETOOLONG,
    ENOTEMPTY,
];

/// Kode error Win32 ke errno. Yang tidak dikenal menjadi `EIO`.
fn errno_of(error: &io::Error) -> Errno {
    match error.raw_os_error() {
        Some(2 | 3) => ENOENT,
        Some(4) => EMFILE,
        Some(5) => EACCES,
        Some(17) => EXDEV,
        Some(19) => EROFS,
        Some(32 | 33) => EBUSY,
        Some(39 | 112) => ENOSPC,
        Some(80 | 183) => EEXIST,
        Some(87 | 123 | 131) => EINVAL,
        Some(145) => ENOTEMPTY,
        Some(206) => ENAMETOOLONG,
        Some(267) => ENOTDIR,
        _ => EIO,
    }
}

/// Descriptor yang terbuka. 0 sampai 2 milik stdin, stdout, dan stderr.
#[derive(Default)]
pub(crate) struct Files {
    pub(crate) root: Option<PathBuf>,
    /// Folder image: `/system` dan `/apex` terbaca dari sini, tidak bisa ditulis.
    pub(crate) image: Option<PathBuf>,
    open: HashMap<i32, File>,
}

impl Files {
    /// Path host kalau `path` ada di bawah `/system` atau `/apex` image.
    fn in_image(&self, path: &str) -> Option<PathBuf> {
        let relative = path.strip_prefix('/')?;
        let mut names = relative.split('/').filter(|&n| !n.is_empty() && n != ".");
        let top = names.next()?;
        if top != "system" && top != "apex" {
            return None;
        }
        let mut host = self.image.as_ref()?.join(top);
        for name in names {
            // Termasuk `..`, yang diakhiri titik.
            if !is_safe(name) {
                return None;
            }
            host.push(name);
        }
        Some(host)
    }

    /// Seperti [`Self::resolve`], untuk operasi yang hanya membaca.
    fn readable(&self, path: &str) -> Result<PathBuf, Errno> {
        self.in_image(path).map_or_else(|| self.resolve(path), Ok)
    }

    /// Path menurut aplikasi ke path host di bawah folder data.
    ///
    /// shortcut: `..` ditolak, padahal Linux mengizinkannya; pemeriksaan per nama ini
    /// tidak melihat symlink atau junction yang sudah ada di folder data.
    fn resolve(&self, path: &str) -> Result<PathBuf, Errno> {
        if self.in_image(path).is_some() {
            return Err(EROFS);
        }
        if path.is_empty() {
            return Err(ENOENT);
        }
        let relative = match path.strip_prefix('/') {
            None => path,
            Some(_) => match path.strip_prefix(APP_DIR) {
                Some("") => "",
                Some(rest) => rest.strip_prefix('/').ok_or(EACCES)?,
                None => return Err(EACCES),
            },
        };
        let mut host = self.root.clone().ok_or(EACCES)?;
        for name in relative.split('/').filter(|&n| !n.is_empty() && n != ".") {
            if !is_safe(name) {
                return Err(EACCES);
            }
            host.push(name);
        }
        Ok(host)
    }

    fn open(&mut self, path: &str, flags: u32) -> Result<i32, Errno> {
        // Selain `O_RDONLY` tanpa membuat atau mengosongkan file.
        let writes = flags & (3 | 64 | 512) != 0;
        let host = match writes {
            true => self.resolve(path)?,
            false => self.readable(path)?,
        };
        if host.is_dir() {
            return Err(EISDIR);
        }
        let (access, create, exclusive) = (flags & 3, flags & 64 != 0, flags & 128 != 0);
        let (truncate, append) = (flags & 512 != 0, flags & 1024 != 0);
        // `std` menuntut hak tulis untuk membuat atau mengosongkan file.
        let write = access != 0 || create || truncate;
        let file = OpenOptions::new()
            .read(access != 1)
            .write(write)
            .append(append)
            .create(create && !exclusive)
            .create_new(create && exclusive)
            .truncate(truncate && !append)
            .open(host)
            .map_err(|error| errno_of(&error))?;
        let mut fd = 3;
        while self.open.contains_key(&fd) {
            fd += 1;
        }
        self.open.insert(fd, file);
        Ok(fd)
    }

    fn file(&mut self, fd: i32) -> Result<&mut File, Errno> {
        self.open.get_mut(&fd).ok_or(EBADF)
    }

    fn read(&mut self, fd: i32, buffer: &mut [u8]) -> Result<usize, Errno> {
        let read = match fd {
            0 => io::stdin().read(buffer),
            _ => self.file(fd)?.read(buffer),
        };
        read.map_err(|error| errno_of(&error))
    }

    fn write(&mut self, fd: i32, bytes: &[u8]) -> Result<usize, Errno> {
        match fd {
            // Pipa yang ditutup pembaca bukan kesalahan program.
            1 => {
                let _ = io::stdout().write_all(bytes);
            }
            2 => {
                let _ = io::stderr().write_all(bytes);
            }
            _ => self
                .file(fd)?
                .write_all(bytes)
                .map_err(|error| errno_of(&error))?,
        }
        Ok(bytes.len())
    }

    fn seek(&mut self, fd: i32, offset: i64, whence: u32) -> Result<u64, Errno> {
        let to = match whence {
            0 => SeekFrom::Start(u64::try_from(offset).map_err(|_| EINVAL)?),
            1 => SeekFrom::Current(offset),
            2 => SeekFrom::End(offset),
            _ => return Err(EINVAL),
        };
        self.file(fd)?.seek(to).map_err(|error| errno_of(&error))
    }

    fn truncate(&mut self, fd: i32, length: i64) -> Result<(), Errno> {
        let length = u64::try_from(length).map_err(|_| EINVAL)?;
        self.file(fd)?
            .set_len(length)
            .map_err(|error| errno_of(&error))
    }

    fn sync(&mut self, fd: i32) -> Result<(), Errno> {
        self.file(fd)?.sync_all().map_err(|error| errno_of(&error))
    }

    fn remove(&self, path: &str) -> Result<(), Errno> {
        let host = self.resolve(path)?;
        let removed = if host.is_dir() {
            fs::remove_dir(host)
        } else {
            fs::remove_file(host)
        };
        removed.map_err(|error| errno_of(&error))
    }

    fn rename(&self, from: &str, to: &str) -> Result<(), Errno> {
        fs::rename(self.resolve(from)?, self.resolve(to)?).map_err(|error| errno_of(&error))
    }

    fn mkdir(&self, path: &str) -> Result<(), Errno> {
        fs::create_dir(self.resolve(path)?).map_err(|error| errno_of(&error))
    }

    /// Nama-nama di dalam folder, urut nama.
    fn list(&self, path: &str) -> Result<Vec<String>, Errno> {
        let failed = |error: io::Error| errno_of(&error);
        let mut names = Vec::new();
        for entry in fs::read_dir(self.readable(path)?).map_err(failed)? {
            names.push(
                entry
                    .map_err(failed)?
                    .file_name()
                    .to_string_lossy()
                    .into_owned(),
            );
        }
        names.sort();
        Ok(names)
    }

    fn status(&self, path: &str) -> Result<Status, Errno> {
        let found = fs::metadata(self.readable(path)?).map_err(|error| errno_of(&error))?;
        Ok(Status::new(&found))
    }

    fn descriptor_status(&mut self, fd: i32) -> Result<Status, Errno> {
        if (0..3).contains(&fd) {
            // Perangkat karakter.
            return Ok(Status {
                mode: 0o020_600,
                size: 0,
                modified: 0,
            });
        }
        let found = self.file(fd)?.metadata();
        Ok(Status::new(&found.map_err(|error| errno_of(&error))?))
    }
}

/// Isi `StructStat` yang diketahui.
struct Status {
    mode: u32,
    size: u64,
    /// Detik sejak 1970.
    modified: u64,
}

impl Status {
    fn new(found: &fs::Metadata) -> Self {
        let directory = found.is_dir();
        let since = found.modified().ok();
        let since = since.and_then(|time| time.duration_since(UNIX_EPOCH).ok());
        Self {
            mode: if directory { 0o040_700 } else { 0o100_600 },
            size: if directory { 4096 } else { found.len() },
            modified: since.map_or(0, |since| since.as_secs()),
        }
    }
}

/// Nama yang berarti sama di NTFS dan tidak keluar dari foldernya.
fn is_safe(name: &str) -> bool {
    #[cfg(windows)]
    if orata_sandbox::is_device_name(name) {
        return false;
    }
    !name.ends_with(['.', ' '])
        && !name.contains(|c: char| c.is_control() || r#"\:*?"<>|"#.contains(c))
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Fs {
    Open,
    Close,
    Read,
    Write,
    Seek,
    Truncate,
    Sync,
    FileStatus,
    PathStatus,
    Remove,
    Rename,
    MakeDir,
    Access,
    ErrnoText,
    /// `UnixFileSystem.getBooleanAttributes0`.
    Attributes,
    List,
    /// `UnixFileSystem.createDirectory0`.
    CreateDirectory,
    CreateExclusively,
    LastModified,
    /// `UnixFileSystem.canonicalize0`.
    Canonicalize,
    /// `FileInputStream.available0`.
    Available,
    Nothing,
}

macro_rules! natives {
    ($(($class:literal, $name:literal, $native:ident)),* $(,)?) => {
        &[$((concat!($class, ";.", $name), Fs::$native)),*]
    };
}

pub(super) const NATIVES: &[(&str, Fs)] = natives![
    (
        "Llibcore/io/Linux",
        "open:(Ljava/lang/String;II)Ljava/io/FileDescriptor;",
        Open
    ),
    (
        "Llibcore/io/Linux",
        "close:(Ljava/io/FileDescriptor;)V",
        Close
    ),
    (
        "Llibcore/io/Linux",
        "readBytes:(Ljava/io/FileDescriptor;Ljava/lang/Object;II)I",
        Read
    ),
    (
        "Llibcore/io/Linux",
        "writeBytes:(Ljava/io/FileDescriptor;Ljava/lang/Object;II)I",
        Write
    ),
    (
        "Llibcore/io/Linux",
        "lseek:(Ljava/io/FileDescriptor;JI)J",
        Seek
    ),
    (
        "Llibcore/io/Linux",
        "ftruncate:(Ljava/io/FileDescriptor;J)V",
        Truncate
    ),
    (
        "Llibcore/io/Linux",
        "fsync:(Ljava/io/FileDescriptor;)V",
        Sync
    ),
    (
        "Llibcore/io/Linux",
        "fdatasync:(Ljava/io/FileDescriptor;)V",
        Sync
    ),
    (
        "Llibcore/io/Linux",
        "fstat:(Ljava/io/FileDescriptor;)Landroid/system/StructStat;",
        FileStatus
    ),
    (
        "Llibcore/io/Linux",
        "stat:(Ljava/lang/String;)Landroid/system/StructStat;",
        PathStatus
    ),
    // shortcut: folder data tidak bisa memuat symlink buatan aplikasi, jadi sama dengan `stat`.
    (
        "Llibcore/io/Linux",
        "lstat:(Ljava/lang/String;)Landroid/system/StructStat;",
        PathStatus
    ),
    ("Llibcore/io/Linux", "remove:(Ljava/lang/String;)V", Remove),
    (
        "Llibcore/io/Linux",
        "rename:(Ljava/lang/String;Ljava/lang/String;)V",
        Rename
    ),
    ("Llibcore/io/Linux", "mkdir:(Ljava/lang/String;I)V", MakeDir),
    ("Llibcore/io/Linux", "access:(Ljava/lang/String;I)Z", Access),
    (
        "Llibcore/io/Linux",
        "strerror:(I)Ljava/lang/String;",
        ErrnoText
    ),
    // shortcut: fdsan tidak ada; pemilik descriptor tidak dilacak.
    (
        "Llibcore/io/Linux",
        "android_fdsan_exchange_owner_tag:(Ljava/io/FileDescriptor;JJ)V",
        Nothing
    ),
    (
        "Llibcore/io/Linux",
        "android_fdsan_get_owner_tag:(Ljava/io/FileDescriptor;)J",
        Nothing
    ),
    // Hanya satu thread VM yang berjalan pada satu waktu, jadi tidak ada yang tertahan di fd.
    (
        "Llibcore/io/AsynchronousCloseMonitor",
        "signalBlockedThreads:(Ljava/io/FileDescriptor;)V",
        Nothing
    ),
    ("Ljava/io/FileDescriptor", "isSocket:(I)Z", Nothing),
    ("Ljava/io/UnixFileSystem", "initIDs:()V", Nothing),
    (
        "Ljava/io/UnixFileSystem",
        "getBooleanAttributes0:(Ljava/lang/String;)I",
        Attributes
    ),
    (
        "Ljava/io/UnixFileSystem",
        "canonicalize0:(Ljava/lang/String;Z)Ljava/lang/String;",
        Canonicalize
    ),
    (
        "Ljava/io/UnixFileSystem",
        "list0:(Ljava/io/File;)[Ljava/lang/String;",
        List
    ),
    (
        "Ljava/io/UnixFileSystem",
        "createDirectory0:(Ljava/io/File;)Z",
        CreateDirectory
    ),
    (
        "Ljava/io/UnixFileSystem",
        "createFileExclusively0:(Ljava/lang/String;)Z",
        CreateExclusively
    ),
    (
        "Ljava/io/UnixFileSystem",
        "getLastModifiedTime0:(Ljava/io/File;)J",
        LastModified
    ),
    ("Ljava/io/FileInputStream", "initIDs:()V", Nothing),
    ("Ljava/io/FileInputStream", "available0:()I", Available),
];

impl Cx<'_, '_, '_, '_> {
    pub(super) fn file_native(
        &mut self,
        native: Fs,
        arguments: &[(u32, ObjRef)],
    ) -> Exec<(u64, ObjRef)> {
        let word = |at: usize| arguments.get(at).map_or(0, |a| a.0);
        let long = |at: usize| (u64::from(word(at)) | u64::from(word(at + 1)) << 32) as i64;
        let object = |at: usize| arguments.get(at).map_or(ObjRef::NULL, |a| a.1);
        let nothing = (0, ObjRef::NULL);
        match native {
            Fs::Nothing => Ok(nothing),
            Fs::Open => {
                let path = self.text(object(1))?;
                let opened = self.files().open(&path, word(2));
                let fd = self.errno("open", opened)?;
                self.new_descriptor(fd)
            }
            Fs::Close => {
                let (field, fd) = self.descriptor(object(1))?;
                if self.files().open.remove(&fd).is_none() && !(0..3).contains(&fd) {
                    return self.errno("close", Err(EBADF));
                }
                self.vm().write_raw(object(1), field, b'I', u32::MAX.into());
                Ok(nothing)
            }
            Fs::Read => {
                let (_, fd) = self.descriptor(object(1))?;
                // Memeriksa batas buffer sebelum ada yang dibaca dari file.
                let (offset, count) = (word(3) as i32, word(4) as i32);
                self.byte_range(object(2), offset, count)?;
                let mut buffer = vec![0; count as usize];
                let read = self.files().read(fd, &mut buffer);
                let read = self.errno("read", read)?;
                for (index, &byte) in (offset..).zip(&buffer[..read]) {
                    let slot = self.vm().element(object(2), index);
                    let (at, ty) = self.check(slot)?;
                    self.vm().write_raw(object(2), at, ty, byte.into());
                }
                Ok((read as u64, ObjRef::NULL))
            }
            Fs::Write => {
                let (_, fd) = self.descriptor(object(1))?;
                let bytes = self.byte_range(object(2), word(3) as i32, word(4) as i32)?;
                let written = self.files().write(fd, &bytes);
                let written = self.errno("write", written)?;
                Ok((written as u64, ObjRef::NULL))
            }
            Fs::Seek => {
                let (_, fd) = self.descriptor(object(1))?;
                let sought = self.files().seek(fd, long(2), word(4));
                Ok((self.errno("lseek", sought)?, ObjRef::NULL))
            }
            Fs::Truncate => {
                let (_, fd) = self.descriptor(object(1))?;
                let done = self.files().truncate(fd, long(2));
                self.errno("ftruncate", done)?;
                Ok(nothing)
            }
            Fs::Sync => {
                let (_, fd) = self.descriptor(object(1))?;
                let done = self.files().sync(fd);
                self.errno("fsync", done)?;
                Ok(nothing)
            }
            Fs::FileStatus => {
                let (_, fd) = self.descriptor(object(1))?;
                let found = self.files().descriptor_status(fd);
                let found = self.errno("fstat", found)?;
                self.new_status(&found)
            }
            Fs::PathStatus => {
                let path = self.text(object(1))?;
                let found = self.files().status(&path);
                let found = self.errno("stat", found)?;
                self.new_status(&found)
            }
            Fs::Remove => {
                let path = self.text(object(1))?;
                let done = self.files().remove(&path);
                self.errno("remove", done)?;
                Ok(nothing)
            }
            Fs::Rename => {
                let (from, to) = (self.text(object(1))?, self.text(object(2))?);
                let done = self.files().rename(&from, &to);
                self.errno("rename", done)?;
                Ok(nothing)
            }
            Fs::MakeDir => {
                let path = self.text(object(1))?;
                let done = self.files().mkdir(&path);
                self.errno("mkdir", done)?;
                Ok(nothing)
            }
            Fs::Access => {
                let path = self.text(object(1))?;
                let found = self.files().status(&path);
                self.errno("access", found)?;
                Ok((1, ObjRef::NULL))
            }
            Fs::ErrnoText => {
                let number = word(1);
                let known = ALL.iter().find(|errno| errno.0 == number);
                let text = known.map_or_else(
                    || format!("Unknown error {number}"),
                    |errno| errno.1.to_owned(),
                );
                self.string_result(&text.encode_utf16().collect::<Vec<_>>())
            }
            // Bit `FileSystem.BA_*`: ada, file biasa, folder, tersembunyi.
            Fs::Attributes => {
                let path = self.text(object(1))?;
                let bits = match self.files().status(&path) {
                    Ok(found) if found.mode & 0o040_000 != 0 => 0x01 | 0x04,
                    Ok(_) => 0x01 | 0x02,
                    Err(_) => 0,
                };
                Ok((bits, ObjRef::NULL))
            }
            Fs::CreateDirectory => {
                let path = self.file_path(object(1))?;
                let made = self.files().mkdir(&path).is_ok();
                Ok((made.into(), ObjRef::NULL))
            }
            Fs::CreateExclusively => {
                let path = self.text(object(1))?;
                // O_WRONLY | O_CREAT | O_EXCL.
                match self.files().open(&path, 1 | 64 | 128) {
                    Ok(fd) => {
                        self.files().open.remove(&fd);
                        Ok((1, ObjRef::NULL))
                    }
                    Err(EEXIST | EISDIR) => Ok(nothing),
                    Err(errno) => {
                        let message = Some(errno.1.to_owned());
                        Err(self.throw("Ljava/io/IOException;", message))
                    }
                }
            }
            Fs::LastModified => {
                let path = self.file_path(object(1))?;
                let time = self.files().status(&path).map_or(0, |found| found.modified);
                Ok((time * 1000, ObjRef::NULL))
            }
            // shortcut: hanya teksnya yang dirapikan; folder data tidak memuat symlink.
            Fs::Canonicalize => {
                let path = self.text(object(1))?;
                let units: Vec<u16> = canonical(&path).encode_utf16().collect();
                self.string_result(&units)
            }
            Fs::Available => {
                let field = self.boot_field(
                    "Ljava/io/FileInputStream;",
                    "fd",
                    "Ljava/io/FileDescriptor;",
                )?;
                let descriptor = ObjRef(self.vm().read_raw(object(0), field, b'L') as u32);
                let mut file = self.duplicate(descriptor)?;
                // Posisi dipakai bersama descriptor aslinya, dan tidak diubah.
                let left = file
                    .stream_position()
                    .and_then(|at| Ok(file.metadata()?.len().saturating_sub(at)));
                let left = self.errno("available", left.map_err(|error| errno_of(&error)))?;
                Ok((left.min(i32::MAX as u64), ObjRef::NULL))
            }
            Fs::List => {
                let path = self.file_path(object(1))?;
                match self.files().list(&path) {
                    Ok(names) => self.string_array(&names),
                    Err(_) => Ok(nothing),
                }
            }
        }
    }

    /// `File.path` dari sebuah objek `java.io.File`.
    fn file_path(&mut self, file: ObjRef) -> Exec<String> {
        let field = self.boot_field("Ljava/io/File;", "path", "Ljava/lang/String;")?;
        if file.is_null() {
            return Err(self.raise(VmError::NullPointer));
        }
        let path = ObjRef(self.vm().read_raw(file, field, b'L') as u32);
        self.text(path)
    }

    fn files(&mut self) -> &mut Files {
        &mut self.vm().machine.files
    }

    fn text(&mut self, string: ObjRef) -> Exec<String> {
        Ok(String::from_utf16_lossy(&self.units(string)?))
    }

    /// Handle lain ke file sebuah `FileDescriptor`, yang tetap sah sesudah ditutup.
    pub(super) fn duplicate(&mut self, object: ObjRef) -> Exec<File> {
        let (_, fd) = self.descriptor(object)?;
        let found = self
            .files()
            .file(fd)
            .and_then(|file| file.try_clone().map_err(|error| errno_of(&error)));
        self.errno("dup", found)
    }

    /// Offset field `descriptor` dan nilainya.
    fn descriptor(&mut self, object: ObjRef) -> Exec<(u32, i32)> {
        let field = self.boot_field("Ljava/io/FileDescriptor;", "descriptor", "I")?;
        if object.is_null() {
            return Err(self.raise(VmError::NullPointer));
        }
        Ok((field, self.vm().read_raw(object, field, b'I') as i32))
    }

    fn new_descriptor(&mut self, fd: i32) -> Exec<(u64, ObjRef)> {
        let words = [];
        let object = self.construct("Ljava/io/FileDescriptor;", "()V", &words)?;
        let (field, _) = self.descriptor(object)?;
        self.vm()
            .write_raw(object, field, b'I', u64::from(fd as u32));
        Ok((object.0.into(), object))
    }

    fn new_status(&mut self, found: &Status) -> Exec<(u64, ObjRef)> {
        let time = found.modified;
        let longs = |value: u64| {
            [
                (value as u32, ObjRef::NULL),
                ((value >> 32) as u32, ObjRef::NULL),
            ]
        };
        let int = |value: u32| [(value, ObjRef::NULL)];
        let mut words = Vec::new();
        // st_dev, st_ino, st_mode, st_nlink, st_uid, st_gid, st_rdev, st_size, tiga waktu,
        // st_blksize, st_blocks.
        words.extend(longs(1));
        words.extend(longs(0));
        words.extend(int(found.mode));
        words.extend(longs(1));
        words.extend(int(10000));
        words.extend(int(10000));
        for value in [
            0,
            found.size,
            time,
            time,
            time,
            4096,
            found.size.div_ceil(512),
        ] {
            words.extend(longs(value));
        }
        let object = self.construct("Landroid/system/StructStat;", "(JJIJIIJJJJJJJ)V", &words)?;
        Ok((object.0.into(), object))
    }

    /// `new class(arguments)`. Referensi di `arguments` harus sudah menjadi root.
    pub(super) fn construct(
        &mut self,
        class: &str,
        proto: &str,
        arguments: &[(u32, ObjRef)],
    ) -> Exec<ObjRef> {
        let id = self.boot_class(class)?;
        self.construct_class(id, proto, arguments)
    }

    /// Objek baru dari `id`, dengan constructor ber-prototipe `proto`.
    pub(super) fn construct_class(
        &mut self,
        id: ClassId,
        proto: &str,
        arguments: &[(u32, ObjRef)],
    ) -> Exec<ObjRef> {
        self.ensure_initialized(id)?;
        let found = self
            .vm()
            .linker
            .find_method(id, id, "<init>", proto, InvokeKind::Direct);
        let constructor = self.check(found)?;
        let created = self.vm().scope(|vm| {
            let object = vm.new_object(id)?;
            Ok::<_, VmError>(vm.deref(object))
        });
        let object = self.check(created)?;
        let mut words = vec![(object.0, object)];
        words.extend_from_slice(arguments);
        self.stack().held.push(object);
        let called = self.call(constructor, &words);
        self.stack().held.pop();
        called.map(|()| object)
    }

    /// Kegagalan menjadi `android.system.ErrnoException`.
    fn errno<T>(&mut self, function: &str, result: Result<T, Errno>) -> Exec<T> {
        result.map_err(|errno| self.throw_errno(function, errno))
    }

    fn throw_errno(&mut self, function: &str, errno: Errno) -> Unwind {
        let name = match self.string_result(&function.encode_utf16().collect::<Vec<_>>()) {
            Ok((_, name)) => name,
            Err(unwind) => return unwind,
        };
        self.stack().held.push(name);
        let words = [(name.0, name), (errno.0, ObjRef::NULL)];
        let built = self.construct(
            "Landroid/system/ErrnoException;",
            "(Ljava/lang/String;I)V",
            &words,
        );
        self.stack().held.pop();
        match built {
            Ok(exception) => {
                self.stack().exception = exception;
                Unwind::Thrown
            }
            Err(unwind) => unwind,
        }
    }

    pub(super) fn string_array(&mut self, names: &[String]) -> Exec<(u64, ObjRef)> {
        let class = self.boot_class("[Ljava/lang/String;")?;
        let created = self.vm().scope(|vm| {
            let array = vm.new_array(class, names.len() as i32)?;
            for (index, name) in (0..).zip(names) {
                let units: Vec<u16> = name.encode_utf16().collect();
                let string = vm.new_string(&units)?;
                vm.array_set(array, index, crate::vm::Value::Reference(string))?;
            }
            Ok::<_, VmError>(vm.deref(array))
        });
        let array = self.check(created)?;
        Ok((array.0.into(), array))
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn maps_windows_errors() {
        for (code, errno) in [
            (2, ENOENT),
            (5, EACCES),
            (183, EEXIST),
            (145, ENOTEMPTY),
            (999, EIO),
        ] {
            assert_eq!(errno_of(&io::Error::from_raw_os_error(code)), errno);
        }
    }

    #[test]
    fn stays_inside_the_data_folder() {
        let files = Files {
            root: Some(PathBuf::from("data")),
            ..Files::default()
        };
        let inside = Path::new("data").join("a").join("b");
        for path in ["a/b", "./a//b", "/data/data/app/a/b"] {
            assert_eq!(files.resolve(path).unwrap(), inside, "{path}");
        }
        assert_eq!(files.resolve("/data/data/app").unwrap(), Path::new("data"));
        for path in [
            "..",
            "a/../..",
            "/data/data/appx",
            "/data/data/other/a",
            "/",
            r"C:\x",
            r"a\..\..",
            "x:stream",
            "NUL",
            "x.",
        ] {
            assert_eq!(files.resolve(path), Err(EACCES), "{path}");
        }
        assert_eq!(files.resolve(""), Err(ENOENT));
        assert_eq!(Files::default().resolve("a"), Err(EACCES));
    }
}

/// Membuang `.`, `..`, dan `/` ganda. `..` di akar tetap di akar.
fn canonical(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    let joined = parts.join("/");
    match path.starts_with('/') {
        true => format!("/{joined}"),
        false => joined,
    }
}

#[cfg(test)]
mod canonical_tests {
    use super::{EROFS, Files, canonical};

    #[test]
    fn image_is_read_only_and_closed_to_dot_dot() {
        let files = Files {
            image: Some("img".into()),
            ..Files::default()
        };
        assert!(files.readable("/system/etc/fonts.xml").is_ok());
        assert_eq!(files.resolve("/system/etc/fonts.xml"), Err(EROFS));
        assert!(files.readable("/system/../secret").is_err());
        assert!(files.readable("/product/x").is_err());
    }

    #[test]
    fn collapses_dots_and_slashes() {
        assert_eq!(canonical("/a//b/./c/../d/"), "/a/b/d");
        assert_eq!(canonical("/../.."), "/");
    }
}
