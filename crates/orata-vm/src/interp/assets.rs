//! Native `android.content.res` (P2-06) di atas `orata-apk`: `ApkAssets`, `StringBlock`,
//! dan `AssetManager`.
//!
//! shortcut: file APK dibuka VM sendiri (lihat `files.rs`), tabel dibaca seluruhnya, dan
//! bag belum digabung dengan parent-nya (irisan style).

use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Component, PathBuf};
use std::sync::Arc;

use orata_apk::config::Config;
use orata_apk::table::{Data, Entry, Raw, Table};
use orata_apk::xml::Block;
use orata_apk::zip::Archive;

use super::Exec;
use super::asset_files::OpenFile;
use super::theme::Theme;
use super::thread::Cx;
use super::xml_block::{self, Parser, XML_POOL};
use crate::InvokeKind;
use crate::heap::ObjRef;
use crate::vm::Value;

const REFERENCE: u8 = 0x01;
const STRING: u8 = 0x03;
const DYNAMIC_REFERENCE: u8 = 0x07;
/// Rantai referensi yang diikuti.
const MAX_CHAIN: usize = 20;
/// Jumlah `int` per elemen di `TypedArray`.
const STYLE_ENTRIES: usize = 7;
const MAX_TABLE: usize = 256 << 20;
const MAX_XML: usize = 16 << 20;
const APP_APK: &str = "/data/app/base.apk";
/// `package<TAB>nama<TAB>teks`: string yang diganti di semua locale, supaya nama LineageOS
/// tidak ikut tampil sebagai nama produk. Teks legal mereka tidak diganti.
const OVERLAY: &str = include_str!("overlay.tsv");

#[derive(Default)]
pub(crate) struct Assets {
    /// Folder image; tanpa ini tidak ada APK sistem.
    pub(crate) system: Option<PathBuf>,
    /// APK aplikasi, terlihat di [`APP_APK`].
    pub(crate) app: Option<PathBuf>,
    pub(super) apks: Vec<Apk>,
    pub(super) files: Vec<Option<OpenFile>>,
    managers: Vec<Manager>,
    pub(super) themes: Vec<Theme>,
    pub(super) blocks: Vec<Option<Block>>,
    pub(super) parsers: Vec<Option<Parser>>,
}

pub(super) struct Apk {
    path: String,
    pub(super) archive: Archive<File>,
    table: Table,
    /// Resource ID ke posisi penggantinya di `texts`.
    renamed: BTreeMap<u32, u32>,
    /// String tambahan, bernomor sesudah pool tabel.
    texts: Vec<Arc<str>>,
}

impl Apk {
    fn new(path: String, archive: Archive<File>, table: Table) -> Self {
        let mut renamed = BTreeMap::new();
        let mut texts = Vec::new();
        for line in OVERLAY.lines() {
            let mut fields = line.split('\t');
            let (Some(package), Some(name), Some(text)) =
                (fields.next(), fields.next(), fields.next())
            else {
                continue;
            };
            if let Some(id) = identifier_in(&table, package, "string", name) {
                renamed.insert(id, texts.len() as u32);
                texts.push(text.into());
            }
        }
        Self {
            path,
            archive,
            table,
            renamed,
            texts,
        }
    }

    fn string_count(&self) -> usize {
        self.table.string_count() + self.texts.len()
    }

    fn string(&self, index: u32) -> Option<Arc<str>> {
        match (index as usize).checked_sub(self.table.string_count()) {
            Some(extra) => self.texts.get(extra).cloned(),
            None => self.table.string(index),
        }
    }

    /// Entri terbaik di APK ini, sesudah penggantian nama.
    fn get(&self, id: u32, config: &Config) -> Option<(Config, Entry)> {
        let (found, mut entry) = self.table.get(id, config)?;
        if let Some(&at) = self.renamed.get(&id) {
            entry.data = Data::Value(Raw {
                kind: STRING,
                data: self.table.string_count() as u32 + at,
            });
        }
        Some((*found, entry))
    }
}

/// ID resource dari nama di satu tabel. shortcut: pencarian linear; buat indeks kalau terasa.
fn identifier_in(table: &Table, package: &str, kind: &str, name: &str) -> Option<u32> {
    let found = table.packages.iter().find(|p| p.name == package)?;
    let (&type_id, kind) = found.types.iter().find(|(_, t)| &*t.name == kind)?;
    kind.variants.iter().find_map(|variant| {
        let mut all = table.indices(variant);
        let index = all.find(|&index| {
            let entry = table.entry(variant, index);
            entry.is_some_and(|entry| &*entry.name == name)
        })?;
        Some(u32::from(found.id) << 24 | u32::from(type_id) << 16 | u32::from(index))
    })
}

#[derive(Default, Clone)]
pub(super) struct Manager {
    /// Indeks ke `Assets::apks`; cookie Java adalah posisinya ditambah satu.
    pub(super) apks: Vec<usize>,
    pub(super) config: Config,
}

/// Sebuah nilai beserta asalnya.
#[derive(Clone, Copy)]
pub(super) struct Found {
    pub(super) cookie: i32,
    pub(super) raw: Raw,
    pub(super) id: u32,
    pub(super) density: u16,
}

impl Assets {
    /// Entri terbaik di semua APK; kalau sama baik, yang dimuat belakangan menang.
    pub(super) fn entry(
        &self,
        manager: &Manager,
        id: u32,
        config: &Config,
    ) -> Option<(i32, Config, Entry)> {
        let mut best: Option<(i32, Config, Entry)> = None;
        for (cookie, &apk) in (1..).zip(&manager.apks) {
            let Some((found, entry)) = self.apks.get(apk).and_then(|a| a.get(id, config)) else {
                continue;
            };
            if !best
                .as_ref()
                .is_some_and(|(_, previous, _)| previous.is_better_than(&found, config))
            {
                best = Some((cookie, found, entry));
            }
        }
        best
    }

    /// Mengikuti referensi dari `found`. Referensi ke bag atau ke yang tidak ada dibiarkan.
    pub(super) fn follow(&self, manager: &Manager, mut found: Found, config: &Config) -> Found {
        for _ in 0..MAX_CHAIN {
            let raw = found.raw;
            if !matches!(raw.kind, REFERENCE | DYNAMIC_REFERENCE) || raw.data == 0 {
                break;
            }
            let Some((cookie, best, entry)) = self.entry(manager, raw.data, config) else {
                break;
            };
            found.id = raw.data;
            found.cookie = cookie;
            match entry.data {
                Data::Value(next) => {
                    found.raw = next;
                    found.density = best.density;
                }
                Data::Bag { .. } => break,
            }
        }
        found
    }

    fn value(&self, manager: &Manager, id: u32, config: &Config, resolve: bool) -> Option<Found> {
        let (cookie, best, entry) = self.entry(manager, id, config)?;
        let Data::Value(raw) = entry.data else {
            return None;
        };
        let found = Found {
            cookie,
            raw,
            id,
            density: best.density,
        };
        Some(if resolve {
            self.follow(manager, found, config)
        } else {
            found
        })
    }

    /// Isi bag beserta parent-nya, setiap nilai sudah mengikuti referensinya.
    fn bag(&self, manager: &Manager, id: u32) -> Option<Vec<(u32, Found)>> {
        let items = self
            .style(manager, id)?
            .into_iter()
            .map(|(key, (found, _))| (key, self.follow(manager, found, &manager.config)));
        Some(items.collect())
    }

    fn string(&self, manager: &Manager, cookie: i32, index: u32) -> Option<Arc<str>> {
        let apk = manager.apks.get(usize::try_from(cookie - 1).ok()?)?;
        self.apks.get(*apk)?.string(index)
    }

    /// Package, tipe, dan nama entri sebuah resource.
    fn name(&self, manager: &Manager, id: u32) -> Option<(String, Arc<str>, Arc<str>)> {
        manager.apks.iter().find_map(|&apk| {
            let table = &self.apks[apk].table;
            // Nama tetap ada walaupun tidak ada nilai untuk konfigurasi ini.
            let kind = table.type_of(id)?;
            let mut all = kind.variants.iter();
            let entry = all.find_map(|variant| table.entry(variant, id as u16))?;
            let package = table
                .packages
                .iter()
                .find(|p| u32::from(p.id) == id >> 24)?;
            Some((package.name.clone(), kind.name.clone(), entry.name))
        })
    }

    fn identifier(&self, manager: &Manager, package: &str, kind: &str, name: &str) -> Option<u32> {
        let mut apks = manager.apks.iter();
        apks.find_map(|&apk| identifier_in(&self.apks[apk].table, package, kind, name))
    }

    /// `path` milik Android menjadi file di folder image, atau APK aplikasi.
    fn host_path(&self, path: &str) -> Option<PathBuf> {
        if path == APP_APK {
            return self.app.clone();
        }
        let relative = std::path::Path::new(path.strip_prefix('/')?);
        let safe = relative
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
        safe.then_some(self.system.as_ref()?.join(relative))
    }
}

fn load(file: &std::path::Path) -> Result<(Archive<File>, Table), String> {
    let source = File::open(file).map_err(|error| error.to_string())?;
    let mut archive = Archive::new(source).map_err(|error| error.to_string())?;
    // APK tanpa resource tetap boleh berisi aset.
    if !archive.names().any(|name| name == "resources.arsc") {
        return Ok((archive, Table::default()));
    }
    let table = archive
        .read("resources.arsc", MAX_TABLE)
        .map_err(|error| error.to_string())?;
    let table = Table::parse(table).map_err(|error| error.to_string())?;
    Ok((archive, table))
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Call {
    Load,
    Path,
    StringBlock,
    PackageIdentifiers,
    UpToDate,
    Nothing,
    StringCount,
    StringAt,
    StringStyle,
    Create,
    SetApkAssets,
    SetConfiguration,
    Value,
    BagValue,
    StringArray,
    StringArrayInfo,
    IntArray,
    ArraySize,
    Array,
    Name,
    PackageName,
    TypeName,
    EntryName,
    Identifier,
    OpenXml,
    OpenXmlAsset,
}

macro_rules! natives {
    ($class:literal, $(($name:literal, $call:ident)),* $(,)?) => {
        [$((concat!("Landroid/content/res/", $class, ";.", $name), Call::$call)),*]
    };
}

const APK_NATIVES: [(&str, Call); 7] = natives![
    "ApkAssets",
    (
        "nativeLoad:(ILjava/lang/String;ILandroid/content/res/loader/AssetsProvider;)J",
        Load
    ),
    ("nativeGetAssetPath:(J)Ljava/lang/String;", Path),
    ("nativeGetDebugName:(J)Ljava/lang/String;", Path),
    ("nativeGetStringBlock:(J)J", StringBlock),
    ("nativeIsUpToDate:(J)I", UpToDate),
    ("nativeDestroy:(J)V", Nothing),
    ("nativeOpenXml:(JLjava/lang/String;)J", OpenXml),
];

const STRING_NATIVES: [(&str, Call); 4] = natives![
    "StringBlock",
    ("nativeGetSize:(J)I", StringCount),
    ("nativeGetString:(JI)Ljava/lang/String;", StringAt),
    // shortcut: span (tebal, miring) diabaikan.
    ("nativeGetStyle:(JI)[I", StringStyle),
    ("nativeDestroy:(J)V", Nothing),
];

const MANAGER_NATIVES: [(&str, Call); 16] = natives![
    "AssetManager",
    (
        "nativeGetAssignedPackageIdentifiers:(JZZ)Landroid/util/SparseArray;",
        PackageIdentifiers
    ),
    ("nativeCreate:()J", Create),
    ("nativeDestroy:(J)V", Nothing),
    (
        "nativeSetApkAssets:(J[Landroid/content/res/ApkAssets;ZZ)V",
        SetApkAssets
    ),
    (
        "nativeSetConfiguration:(JIILjava/lang/String;[Ljava/lang/String;IIIIIIIIIIIIIIIIIZ)V",
        SetConfiguration
    ),
    (
        "nativeGetResourceValue:(JISLandroid/util/TypedValue;Z)I",
        Value
    ),
    (
        "nativeGetResourceBagValue:(JIILandroid/util/TypedValue;)I",
        BagValue
    ),
    (
        "nativeGetResourceStringArray:(JI)[Ljava/lang/String;",
        StringArray
    ),
    ("nativeGetResourceStringArrayInfo:(JI)[I", StringArrayInfo),
    ("nativeGetResourceIntArray:(JI)[I", IntArray),
    ("nativeGetResourceArraySize:(JI)I", ArraySize),
    ("nativeGetResourceArray:(JI[I)I", Array),
    ("nativeGetResourceName:(JI)Ljava/lang/String;", Name),
    (
        "nativeGetResourcePackageName:(JI)Ljava/lang/String;",
        PackageName
    ),
    ("nativeGetResourceTypeName:(JI)Ljava/lang/String;", TypeName),
    (
        "nativeGetResourceEntryName:(JI)Ljava/lang/String;",
        EntryName
    ),
];

const IDENTIFIER_NATIVES: [(&str, Call); 2] = natives![
    "AssetManager",
    ("nativeOpenXmlAsset:(JILjava/lang/String;)J", OpenXmlAsset),
    (
        "nativeGetResourceIdentifier:(JLjava/lang/String;Ljava/lang/String;Ljava/lang/String;)I",
        Identifier
    ),
];

pub(super) const NATIVES: &[(&str, Call)] = &{
    let mut all = [("", Call::Nothing); 29];
    let groups: [&[(&str, Call)]; 4] = [
        &APK_NATIVES,
        &STRING_NATIVES,
        &MANAGER_NATIVES,
        &IDENTIFIER_NATIVES,
    ];
    let (mut group, mut at) = (0, 0);
    while group < groups.len() {
        let mut index = 0;
        while index < groups[group].len() {
            all[at] = groups[group][index];
            (at, index) = (at + 1, index + 1);
        }
        group += 1;
    }
    all
};

impl Cx<'_, '_, '_, '_> {
    pub(super) fn assets_native(
        &mut self,
        call: Call,
        arguments: &[(u32, ObjRef)],
    ) -> Exec<(u64, ObjRef)> {
        let word = |at: usize| arguments.get(at).map_or(0, |a| a.0);
        let object = |at: usize| arguments.get(at).map_or(ObjRef::NULL, |a| a.1);
        // Argumen pertama hampir selalu handle `long`.
        let handle = (u64::from(word(0)) | u64::from(word(1)) << 32) as usize;
        let id = word(2);
        let number = |value: u64| Ok((value, ObjRef::NULL));
        let int = |value: i32| number(u64::from(value as u32));
        match call {
            Call::Nothing | Call::StringStyle => number(0),
            Call::UpToDate => number(1),
            Call::Load => self.load_apk(object(1)),
            Call::Path => {
                let path = self.apk(handle)?.path.clone();
                self.optional_string(Some(&path))
            }
            // Pool string sebuah APK memakai handle APK-nya.
            Call::StringBlock => number(handle as u64),
            // shortcut: hanya paket sistem dan aplikasi, yang tidak perlu ditulis ulang, jadi
            // `SparseArray` kosong. Object baru tanpa konstruktor sudah berukuran 0.
            Call::PackageIdentifiers => {
                let class = self.boot_class("Landroid/util/SparseArray;")?;
                self.ensure_initialized(class)?;
                let created = self.vm().scope(|vm| {
                    let object = vm.new_object(class)?;
                    Ok::<_, crate::VmError>(vm.deref(object))
                });
                let object = self.check(created)?;
                Ok((u64::from(object.0), object))
            }
            Call::StringCount => {
                let count = match self.xml_pool(handle) {
                    Some(block) => block.strings.len(),
                    None => self.apk(handle)?.string_count(),
                };
                number(count as u64)
            }
            Call::StringAt => {
                let found = match self.xml_pool(handle) {
                    Some(block) => block.string(id).cloned(),
                    None => self.apk(handle)?.string(id),
                };
                self.optional_string(found.as_deref())
            }
            Call::OpenXml => {
                self.apk(handle)?;
                self.open_xml(&[handle - 1], object(2))
            }
            Call::OpenXmlAsset => {
                let apks = self.manager(handle)?.apks.clone();
                // Cookie 0 berarti APK mana pun, dari yang dimuat belakangan.
                let apks: Vec<usize> = match word(2) as usize {
                    0 => apks.into_iter().rev().collect(),
                    cookie => apks.get(cookie - 1).copied().into_iter().collect(),
                };
                self.open_xml(&apks, object(3))
            }
            Call::Create => {
                let managers = &mut self.vm().machine.assets.managers;
                managers.push(Manager::default());
                number(managers.len() as u64)
            }
            Call::SetApkAssets => {
                let array = self.present(object(2))?;
                let mut apks = Vec::new();
                for index in 0..self.vm().array_length_of(array) {
                    let element = self.object_at(array, index as i32)?;
                    let element = self.present(element)?;
                    let apk = self.long_field(element, "mNativePtr")?;
                    self.apk(apk as usize)?;
                    apks.push(apk as usize - 1);
                }
                self.manager(handle)?.apks = apks;
                number(0)
            }
            Call::SetConfiguration => {
                let array = object(5);
                let locale = if !array.is_null() && self.vm().array_length_of(array) > 0 {
                    self.object_at(array, 0)?
                } else {
                    object(4)
                };
                let tag = match locale.is_null() {
                    true => String::new(),
                    false => String::from_utf16_lossy(&self.units(locale)?),
                };
                // Urutan `int` sesudah dua argumen string, mulai `orientation`.
                let int = |index: usize| word(6 + index);
                let mut config = Config {
                    mcc: word(2) as u16,
                    mnc: word(3) as u16,
                    orientation: int(0) as u8,
                    touchscreen: int(1) as u8,
                    density: int(2) as u16,
                    keyboard: int(3) as u8,
                    input_flags: int(4) as u8,
                    navigation: int(5) as u8,
                    screen_width: int(6) as u16,
                    screen_height: int(7) as u16,
                    smallest_width_dp: int(8) as u16,
                    width_dp: int(9) as u16,
                    height_dp: int(10) as u16,
                    screen_layout: int(11) as u8,
                    screen_layout2: (int(11) >> 8) as u8,
                    ui_mode: int(12) as u8,
                    color_mode: int(13) as u8,
                    grammatical_gender: int(14) as u8,
                    sdk: int(15) as u16,
                    minor: int(16) as u16,
                    ..Config::default()
                };
                set_locale(&mut config, &tag);
                self.manager(handle)?.config = config;
                number(0)
            }
            Call::Value => {
                let manager = self.manager(handle)?.clone();
                let mut config = manager.config;
                let density = word(3) as u16;
                if density != 0 {
                    config.density = density;
                }
                let resolve = word(5) != 0;
                let assets = &self.vm().machine.assets;
                let found = assets.value(&manager, id, &config, resolve);
                self.typed_value(object(4), found)
            }
            Call::BagValue => {
                let manager = self.manager(handle)?.clone();
                let bag = self.vm().machine.assets.bag(&manager, id);
                let key = word(3);
                let found = bag.and_then(|bag| {
                    let item = bag.into_iter().rev().find(|(k, _)| *k == key)?;
                    Some(item.1)
                });
                self.typed_value(object(4), found)
            }
            Call::ArraySize | Call::StringArray | Call::StringArrayInfo | Call::IntArray => {
                let manager = self.manager(handle)?.clone();
                let Some(bag) = self.vm().machine.assets.bag(&manager, id) else {
                    return int(if matches!(call, Call::ArraySize) {
                        -1
                    } else {
                        0
                    });
                };
                match call {
                    Call::ArraySize => number(bag.len() as u64),
                    Call::StringArray => {
                        let assets = &self.vm().machine.assets;
                        let texts: Vec<Option<Arc<str>>> = bag
                            .iter()
                            .map(|(_, f)| {
                                let text = (f.raw.kind == STRING)
                                    .then(|| assets.string(&manager, f.cookie, f.raw.data));
                                text.flatten()
                            })
                            .collect();
                        self.texts(&texts)
                    }
                    Call::StringArrayInfo => {
                        let values: Vec<i32> = bag
                            .iter()
                            .flat_map(|(_, f)| {
                                let index = match f.raw.kind {
                                    STRING => f.raw.data as i32,
                                    _ => -1,
                                };
                                [f.cookie, index]
                            })
                            .collect();
                        self.ints(&values)
                    }
                    _ => {
                        let values: Vec<i32> = bag
                            .iter()
                            // Hanya nilai bertipe angka; yang lain nol.
                            .map(|(_, f)| match f.raw.kind {
                                0x10..=0x1f => f.raw.data as i32,
                                _ => 0,
                            })
                            .collect();
                        self.ints(&values)
                    }
                }
            }
            Call::Array => {
                let manager = self.manager(handle)?.clone();
                let Some(bag) = self.vm().machine.assets.bag(&manager, id) else {
                    return int(-1);
                };
                let out = self.present(object(3))?;
                if bag.len() * STYLE_ENTRIES > self.vm().array_length_of(out) as usize {
                    return Err(self.throw("Ljava/lang/IllegalArgumentException;", None));
                }
                for (index, (_, found)) in bag.iter().enumerate() {
                    // Urutan `TypedArray.STYLE_*`.
                    let fields = [
                        u32::from(found.raw.kind),
                        found.raw.data,
                        found.cookie as u32,
                        found.id,
                        0,
                        u32::from(found.density),
                        0,
                    ];
                    for (field, value) in fields.into_iter().enumerate() {
                        self.set_int(out, index * STYLE_ENTRIES + field, value)?;
                    }
                }
                number(bag.len() as u64)
            }
            Call::Name | Call::PackageName | Call::TypeName | Call::EntryName => {
                let manager = self.manager(handle)?.clone();
                let Some((package, kind, entry)) = self.vm().machine.assets.name(&manager, id)
                else {
                    return number(0);
                };
                let text = match call {
                    Call::Name => format!("{package}:{kind}/{entry}"),
                    Call::PackageName => package,
                    Call::TypeName => kind.to_string(),
                    _ => entry.to_string(),
                };
                self.optional_string(Some(&text))
            }
            Call::Identifier => {
                let mut texts = [const { String::new() }; 3];
                for (at, text) in (2..).zip(&mut texts) {
                    if !object(at).is_null() {
                        *text = String::from_utf16_lossy(&self.units(object(at))?);
                    }
                }
                let [name, fallback_kind, fallback_package] = texts;
                // `paket:tipe/nama`, dua bagian pertama boleh kosong.
                let (package, rest) = name.split_once(':').unwrap_or((&fallback_package, &name));
                let (kind, entry) = rest.split_once('/').unwrap_or((&fallback_kind, rest));
                let manager = self.manager(handle)?.clone();
                let assets = &self.vm().machine.assets;
                let found = assets.identifier(&manager, package, kind, entry);
                number(found.unwrap_or(0).into())
            }
        }
    }

    fn load_apk(&mut self, path: ObjRef) -> Exec<(u64, ObjRef)> {
        let path = self.present(path)?;
        let path = String::from_utf16_lossy(&self.units(path)?);
        let assets = &mut self.vm().machine.assets;
        let loaded = assets.apks.iter().position(|apk| apk.path == path);
        if let Some(at) = loaded {
            return Ok((at as u64 + 1, ObjRef::NULL));
        }
        let loaded = match assets.host_path(&path) {
            Some(file) => load(&file),
            None => Err("di luar image (--system) dan bukan APK aplikasi (--apk)".to_owned()),
        };
        match loaded {
            Ok((archive, table)) => {
                assets.apks.push(Apk::new(path, archive, table));
                Ok((assets.apks.len() as u64, ObjRef::NULL))
            }
            Err(error) => {
                let message = format!("{path}: {error}");
                Err(self.throw("Ljava/io/IOException;", Some(message)))
            }
        }
    }

    fn xml_pool(&mut self, handle: usize) -> Option<&Block> {
        let handle = (handle as u64).checked_sub(XML_POOL)? as usize;
        let blocks = &self.vm().machine.assets.blocks;
        blocks.get(handle.checked_sub(1)?)?.as_ref()
    }

    /// XML `path` dari APK pertama di `apks` yang punya.
    fn open_xml(&mut self, apks: &[usize], path: ObjRef) -> Exec<(u64, ObjRef)> {
        let path = self.present(path)?;
        let path = String::from_utf16_lossy(&self.units(path)?);
        let assets = &mut self.vm().machine.assets;
        let found = apks.iter().find_map(|&apk| {
            let archive = &mut assets.apks.get_mut(apk)?.archive;
            archive.read(&path, MAX_XML).ok()
        });
        let block = found.and_then(|data| Block::parse(&data).ok());
        match block {
            Some(block) => {
                let handle = xml_block::insert(&mut assets.blocks, block);
                Ok((handle as u64, ObjRef::NULL))
            }
            None => Err(self.throw("Ljava/io/FileNotFoundException;", Some(path))),
        }
    }

    fn apk(&mut self, handle: usize) -> Exec<&Apk> {
        if handle == 0 || handle > self.vm().machine.assets.apks.len() {
            return Err(self.raise(crate::vm::VmError::NullPointer));
        }
        Ok(&self.vm().machine.assets.apks[handle - 1])
    }

    pub(super) fn manager(&mut self, handle: usize) -> Exec<&mut Manager> {
        if handle == 0 || handle > self.vm().machine.assets.managers.len() {
            return Err(self.raise(crate::vm::VmError::NullPointer));
        }
        Ok(&mut self.vm().machine.assets.managers[handle - 1])
    }

    pub(super) fn present(&mut self, object: ObjRef) -> Exec<ObjRef> {
        match object.is_null() {
            true => Err(self.raise(crate::vm::VmError::NullPointer)),
            false => Ok(object),
        }
    }

    fn object_at(&mut self, array: ObjRef, index: i32) -> Exec<ObjRef> {
        let slot = self.vm().element(array, index);
        let (at, ty) = self.check(slot)?;
        Ok(ObjRef(self.vm().read_raw(array, at, ty) as u32))
    }

    /// `null` kalau tidak ada.
    fn optional_string(&mut self, text: Option<&str>) -> Exec<(u64, ObjRef)> {
        match text {
            Some(text) => self.string_result(&text.encode_utf16().collect::<Vec<_>>()),
            None => Ok((0, ObjRef::NULL)),
        }
    }

    fn texts(&mut self, texts: &[Option<Arc<str>>]) -> Exec<(u64, ObjRef)> {
        let names: Vec<String> = texts
            .iter()
            .map(|t| t.as_deref().unwrap_or_default().to_owned())
            .collect();
        let (bits, array) = self.string_array(&names)?;
        for (index, _) in texts.iter().enumerate().filter(|(_, t)| t.is_none()) {
            let slot = self.vm().element(array, index as i32);
            let (at, ty) = self.check(slot)?;
            self.vm().write_raw(array, at, ty, 0);
        }
        Ok((bits, array))
    }

    fn ints(&mut self, values: &[i32]) -> Exec<(u64, ObjRef)> {
        let class = self.boot_class("[I")?;
        let created = self.vm().scope(|vm| {
            let array = vm.new_array(class, values.len() as i32)?;
            for (index, &value) in (0..).zip(values) {
                vm.array_set(array, index, Value::Int(value))?;
            }
            Ok::<_, crate::vm::VmError>(vm.deref(array))
        });
        let array = self.check(created)?;
        Ok((array.0.into(), array))
    }

    pub(super) fn set_int(&mut self, array: ObjRef, index: usize, value: u32) -> Exec<()> {
        let slot = self.vm().element(array, index as i32);
        let (at, ty) = self.check(slot)?;
        self.vm().write_raw(array, at, ty, value.into());
        Ok(())
    }

    fn long_field(&mut self, object: ObjRef, name: &str) -> Exec<u64> {
        let class = self.class_of(object);
        let field = self.vm().linker.find_field(class, class, name, "J", false);
        let field = self.check(field)?;
        let address = self.vm().field_address(object, field);
        let (at, ty) = self.check(address)?;
        Ok(self.vm().read_raw(object, at, ty))
    }

    /// Mengisi `TypedValue` lewat `setFields`-nya, dan mengembalikan cookie (-1 kalau tidak ada).
    pub(super) fn typed_value(
        &mut self,
        target: ObjRef,
        found: Option<Found>,
    ) -> Exec<(u64, ObjRef)> {
        let Some(found) = found else {
            return Ok((u64::from(u32::MAX), ObjRef::NULL));
        };
        let target = self.present(target)?;
        let class = self.class_of(target);
        let method = self.vm().linker.find_method(
            class,
            class,
            "setFields",
            "(IIIIIIZ)V",
            InvokeKind::Virtual,
        );
        let method = self.check(method)?;
        let words = [
            u32::from(found.raw.kind),
            found.cookie as u32,
            found.raw.data,
            found.id,
            0,
            u32::from(found.density),
            0,
        ];
        let mut arguments = vec![(target.0, target)];
        arguments.extend(words.map(|word| (word, ObjRef::NULL)));
        self.call(method, &arguments)?;
        Ok((u64::from(found.cookie as u32), ObjRef::NULL))
    }
}

/// `bahasa[-Script][-REGION]` menjadi field locale.
fn set_locale(config: &mut Config, tag: &str) {
    let mut parts = tag.split(['-', '_']);
    if let Some(&[a, b]) = parts.next().map(str::as_bytes) {
        config.language = [a, b];
    }
    for part in parts {
        match *part.as_bytes() {
            [a, b, c, d] => config.script = [a, b, c, d],
            [a, b] => config.country = [a, b],
            // Selebihnya ekstensi.
            [_] => break,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_the_locale_tag() {
        let mut config = Config::default();
        set_locale(&mut config, "zh-Hant-TW");
        assert_eq!(
            (config.language, config.script, config.country),
            (*b"zh", *b"Hant", *b"TW")
        );
    }

    #[test]
    fn apk_paths_stay_inside_the_image() {
        let assets = Assets {
            system: Some("image".into()),
            ..Assets::default()
        };
        assert!(
            assets
                .host_path("/system/framework/framework-res.apk")
                .is_some()
        );
        assert!(assets.host_path("/system/../rahasia").is_none());
        assert!(assets.host_path("relatif").is_none());
        // Tanpa `--apk` tidak ada APK aplikasi, dan path-nya tidak jatuh ke folder image.
        assert!(assets.host_path(APP_APK).is_none());
        let assets = Assets {
            app: Some("app.apk".into()),
            ..assets
        };
        assert_eq!(assets.host_path(APP_APK), Some("app.apk".into()));
    }

    /// Tiap string bernama LineageOS di image punya pengganti. Butuh `ORATA_SYSTEM`.
    #[test]
    fn lineage_names_are_all_replaced() {
        let Some(system) = std::env::var_os("ORATA_SYSTEM").map(PathBuf::from) else {
            eprintln!("dilewati: ORATA_SYSTEM tidak diisi");
            return;
        };
        for path in [
            "system/framework/org.lineageos.platform-res.apk",
            "system_ext/priv-app/Settings/Settings.apk",
        ] {
            let Ok((archive, table)) = load(&system.join(path)) else {
                eprintln!("dilewati: {path} tidak ada");
                continue;
            };
            let apk = Apk::new(path.to_owned(), archive, table);
            for package in &apk.table.packages {
                for (&type_id, kind) in &package.types {
                    for variant in kind.variants.iter().filter(|_| &*kind.name == "string") {
                        for index in apk.table.indices(variant) {
                            let Some(entry) = apk.table.entry(variant, index) else {
                                continue;
                            };
                            let Data::Value(raw) = entry.data else {
                                continue;
                            };
                            let text = apk.table.string(raw.data).unwrap_or_default();
                            // `config_*` berisi nama kelas, bukan teks yang tampil.
                            if raw.kind != STRING
                                || entry.name.starts_with("config_")
                                // Judul teks legal milik LineageOS sengaja dibiarkan.
                                || &*entry.name == "lineagelicense_title"
                                || !text.to_lowercase().contains("lineage")
                            {
                                continue;
                            }
                            let id = u32::from(package.id) << 24
                                | u32::from(type_id) << 16
                                | u32::from(index);
                            assert!(apk.renamed.contains_key(&id), "{path}: {}", entry.name);
                        }
                    }
                }
            }
        }
    }
}
