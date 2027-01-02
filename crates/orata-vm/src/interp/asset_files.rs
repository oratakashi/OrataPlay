//! Native `AssetManager` untuk file di dalam APK (P2-06): `open`, `openNonAsset`, `list`, dan
//! pembacaannya, mengikuti `AssetManager2.cpp`.

use std::collections::BTreeSet;

use super::Exec;
use super::thread::Cx;
use super::xml_block::insert;
use crate::heap::ObjRef;

const MAX_ASSET: usize = 256 << 20;
const ASSETS: &str = "assets/";

/// Satu file yang sedang dibuka. shortcut: isinya dimuat utuh; buat bertahap kalau aset besar
/// terasa.
pub(super) struct OpenFile {
    data: Vec<u8>,
    position: usize,
}

impl OpenFile {
    /// Isi yang belum dibaca.
    pub(super) fn rest(&self) -> &[u8] {
        self.data.get(self.position..).unwrap_or_default()
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Call {
    Open,
    OpenNonAsset,
    List,
    ReadByte,
    Read,
    Seek,
    Length,
    Remaining,
    Destroy,
}

macro_rules! natives {
    ($(($name:literal, $call:ident)),* $(,)?) => {
        &[$((concat!("Landroid/content/res/AssetManager;.", $name), Call::$call)),*]
    };
}

pub(super) const NATIVES: &[(&str, Call)] = natives![
    ("nativeOpenAsset:(JLjava/lang/String;I)J", Open),
    ("nativeOpenNonAsset:(JILjava/lang/String;I)J", OpenNonAsset),
    ("nativeList:(JLjava/lang/String;)[Ljava/lang/String;", List),
    ("nativeAssetReadChar:(J)I", ReadByte),
    ("nativeAssetRead:(J[BII)I", Read),
    ("nativeAssetSeek:(JJI)J", Seek),
    ("nativeAssetGetLength:(J)J", Length),
    ("nativeAssetGetRemainingLength:(J)J", Remaining),
    ("nativeAssetDestroy:(J)V", Destroy),
];

impl Cx<'_, '_, '_, '_> {
    pub(super) fn asset_file_native(
        &mut self,
        call: Call,
        arguments: &[(u32, ObjRef)],
    ) -> Exec<(u64, ObjRef)> {
        let word = |at: usize| arguments.get(at).map_or(0, |a| a.0);
        let object = |at: usize| arguments.get(at).map_or(ObjRef::NULL, |a| a.1);
        let long = |at: usize| u64::from(word(at)) | u64::from(word(at + 1)) << 32;
        let handle = long(0) as usize;
        let number = |value: u64| Ok((value, ObjRef::NULL));
        let minus_one = || number(u64::from(u32::MAX));
        match call {
            Call::Open => {
                let path = self.text_of(object(2))?;
                let apks = self.manager(handle)?.apks.clone();
                self.open_file(apks, &format!("{ASSETS}{path}"), path)
            }
            Call::OpenNonAsset => {
                let path = self.text_of(object(3))?;
                let mut apks = self.manager(handle)?.apks.clone();
                // Cookie 0 berarti APK mana pun.
                if let Some(at) = (word(2) as usize).checked_sub(1) {
                    apks = apks.get(at).copied().into_iter().collect();
                }
                self.open_file(apks, &path.clone(), path)
            }
            Call::List => {
                let mut folder = format!("{ASSETS}{}", self.text_of(object(2))?);
                if !folder.ends_with('/') {
                    folder.push('/');
                }
                let apks = self.manager(handle)?.apks.clone();
                let assets = &self.vm().machine.assets;
                let names: BTreeSet<&str> = apks
                    .iter()
                    .filter_map(|&apk| assets.apks.get(apk))
                    .flat_map(|apk| apk.archive.names())
                    .filter_map(|name| name.strip_prefix(&folder)?.split('/').next())
                    .filter(|name| !name.is_empty())
                    .collect();
                let names: Vec<String> = names.into_iter().map(str::to_owned).collect();
                self.string_array(&names)
            }
            Call::Destroy => {
                let files = &mut self.vm().machine.assets.files;
                files.get_mut(handle.wrapping_sub(1)).and_then(Option::take);
                number(0)
            }
            Call::ReadByte => {
                let file = self.file(handle)?;
                match file.data.get(file.position).copied() {
                    Some(byte) => {
                        file.position += 1;
                        number(byte.into())
                    }
                    None => minus_one(),
                }
            }
            Call::Read => {
                let (offset, length) = (word(3) as i32, word(4) as i32);
                if length == 0 {
                    return number(0);
                }
                // Memeriksa tipe array dan batasnya sebelum ada yang ditulis.
                self.byte_range(object(2), offset, length)?;
                let file = self.file(handle)?;
                let end = file.data.len().min(file.position + length as usize);
                let read: Vec<u64> = file.data[file.position..end]
                    .iter()
                    .map(|&byte| byte.into())
                    .collect();
                file.position = end;
                if read.is_empty() {
                    return minus_one();
                }
                self.set_array_values(object(2), offset, &read)?;
                number(read.len() as u64)
            }
            Call::Seek => {
                let (offset, whence) = (long(2) as i64, word(4) as i32);
                let file = self.file(handle)?;
                let base = match whence {
                    1.. => file.data.len(),
                    0 => file.position,
                    _ => 0,
                };
                let target = (base as i64).checked_add(offset);
                let target = target.and_then(|at| usize::try_from(at).ok());
                match target.filter(|&at| at <= file.data.len()) {
                    Some(at) => {
                        file.position = at;
                        number(at as u64)
                    }
                    None => number(u64::MAX),
                }
            }
            Call::Length => number(self.file(handle)?.data.len() as u64),
            Call::Remaining => {
                let file = self.file(handle)?;
                number((file.data.len() - file.position) as u64)
            }
        }
    }

    fn text_of(&mut self, string: ObjRef) -> Exec<String> {
        let string = self.present(string)?;
        Ok(String::from_utf16_lossy(&self.units(string)?))
    }

    /// `path` dari APK yang dimuat paling belakang yang punya; `asked` untuk pesan errornya.
    fn open_file(&mut self, apks: Vec<usize>, path: &str, asked: String) -> Exec<(u64, ObjRef)> {
        let assets = &mut self.vm().machine.assets;
        let found = apks.into_iter().rev().find_map(|apk| {
            let archive = &mut assets.apks.get_mut(apk)?.archive;
            archive.read(path, MAX_ASSET).ok()
        });
        let Some(data) = found else {
            return Err(self.throw("Ljava/io/FileNotFoundException;", Some(asked)));
        };
        let file = OpenFile { data, position: 0 };
        let files = &mut self.vm().machine.assets.files;
        Ok((insert(files, file) as u64, ObjRef::NULL))
    }

    fn file(&mut self, handle: usize) -> Exec<&mut OpenFile> {
        let at = handle.wrapping_sub(1);
        let files = &self.vm().machine.assets.files;
        if files.get(at).is_none_or(Option::is_none) {
            return Err(self.raise(crate::vm::VmError::NullPointer));
        }
        let files = &mut self.vm().machine.assets.files;
        Ok(files[at].as_mut().expect("baru diperiksa"))
    }
}
