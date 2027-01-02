//! `resources.arsc`: tabel resource dan pencarian menurut konfigurasi.
//!
//! shortcut: seluruh tabel dibaca di depan, dan chunk di balik feature flag dilewati. Tema,
//! overlay, dan package dinamis belum ada.

use std::collections::BTreeMap;
use std::rc::Rc;

use crate::config::Config;
use crate::xml::{self, Value, string_pool};
use crate::{Error, Result, slice, u16_at, u32_at};

const TABLE: u16 = 0x0002;
const STRING_POOL: u16 = 0x0001;
const PACKAGE: u16 = 0x0200;
const TYPE: u16 = 0x0201;
const TYPE_SPEC: u16 = 0x0202;

const SPARSE: u8 = 0x01;
const OFFSET16: u8 = 0x02;
const COMPLEX: u16 = 0x0001;
const COMPACT: u16 = 0x0008;

/// Rantai referensi dan parent style yang diikuti.
const MAX_CHAIN: usize = 20;

#[derive(Debug, Clone, PartialEq)]
pub enum Data {
    Value(Value),
    /// Style, array, plurals, atau definisi atribut.
    Bag {
        parent: u32,
        items: Vec<(u32, Value)>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub name: Rc<str>,
    pub data: Data,
}

/// Nilai satu tipe untuk satu konfigurasi, menurut indeks entri.
#[derive(Debug)]
pub struct Variant {
    pub config: Config,
    pub entries: BTreeMap<u16, Entry>,
}

#[derive(Debug, Default)]
pub struct Type {
    pub name: Rc<str>,
    pub entry_count: u32,
    pub variants: Vec<Variant>,
}

#[derive(Debug)]
pub struct Package {
    pub id: u8,
    pub name: String,
    pub types: BTreeMap<u8, Type>,
}

#[derive(Debug)]
pub struct Table {
    pub packages: Vec<Package>,
}

/// Anak-anak sebuah chunk, mulai `at`.
fn chunks(data: &[u8], mut at: usize) -> impl Iterator<Item = Result<(u16, &[u8])>> {
    std::iter::from_fn(move || {
        if at >= data.len() {
            return None;
        }
        let next = || {
            let header = usize::from(u16_at(data, at + 2)?);
            let size = u32_at(data, at + 4)? as usize;
            if size < header.max(8) {
                return Err(Error("ukuran chunk rusak"));
            }
            Ok((u16_at(data, at)?, slice(data, at, size)?))
        };
        let result = next();
        at = match &result {
            Ok((_, chunk)) => at + chunk.len(),
            Err(_) => data.len(),
        };
        Some(result)
    })
}

impl Table {
    pub fn parse(data: &[u8]) -> Result<Self> {
        if u16_at(data, 0)? != TABLE {
            return Err(Error("bukan resources.arsc"));
        }
        let data = slice(data, 0, u32_at(data, 4)? as usize)?;
        let mut values = Vec::new();
        let mut packages = Vec::new();
        for chunk in chunks(data, usize::from(u16_at(data, 2)?)) {
            let (kind, chunk) = chunk?;
            match kind {
                STRING_POOL => values = string_pool(chunk)?,
                PACKAGE => merge(&mut packages, package(chunk, &values)?),
                _ => {}
            }
        }
        Ok(Self { packages })
    }

    fn type_of(&self, id: u32) -> Option<&Type> {
        let package = self.packages.iter().find(|p| u32::from(p.id) == id >> 24)?;
        package.types.get(&((id >> 16) as u8))
    }

    /// `tipe/nama` sebuah resource.
    pub fn name(&self, id: u32) -> Option<String> {
        let kind = self.type_of(id)?;
        let mut entries = kind.variants.iter().map(|v| v.entries.get(&(id as u16)));
        let entry = entries.find_map(|e| e)?;
        Some(format!("{}/{}", kind.name, entry.name))
    }

    /// Nilai yang paling cocok dengan `device`, beserta konfigurasinya.
    pub fn get(&self, id: u32, device: &Config) -> Option<(&Config, &Entry)> {
        let candidates = self.type_of(id)?.variants.iter().filter_map(|variant| {
            let entry = variant.entries.get(&(id as u16))?;
            variant
                .config
                .matches(device)
                .then_some((&variant.config, entry))
        });
        candidates.reduce(|best, next| {
            if next.0.is_better_than(best.0, device) {
                next
            } else {
                best
            }
        })
    }

    /// Nilai akhir sebuah resource, mengikuti referensi. Bag dikembalikan sebagai referensinya.
    pub fn resolve(&self, mut id: u32, device: &Config) -> Option<Value> {
        for _ in 0..MAX_CHAIN {
            let (_, entry) = self.get(id, device)?;
            match &entry.data {
                Data::Value(Value::Reference(next)) if *next != 0 => {
                    // Referensi ke luar tabel ini, misalnya ke framework, dibiarkan.
                    if self.type_of(*next).is_none() {
                        return Some(Value::Reference(*next));
                    }
                    id = *next;
                }
                Data::Value(value) => return Some(value.clone()),
                Data::Bag { .. } => return Some(Value::Reference(id)),
            }
        }
        None
    }
}

/// Satu tabel boleh punya beberapa chunk untuk package yang sama (`framework-res` punya
/// delapan); isinya digabung.
fn merge(packages: &mut Vec<Package>, new: Package) {
    let Some(found) = packages.iter_mut().find(|p| p.id == new.id) else {
        return packages.push(new);
    };
    for (id, kind) in new.types {
        let into = found.types.entry(id).or_default();
        into.name = kind.name;
        into.entry_count = into.entry_count.max(kind.entry_count);
        into.variants.extend(kind.variants);
    }
}

fn package(chunk: &[u8], values: &[Rc<str>]) -> Result<Package> {
    let header = usize::from(u16_at(chunk, 2)?);
    let id = u8::try_from(u32_at(chunk, 8)?).map_err(|_| Error("ID package rusak"))?;
    let name = slice(chunk, 12, 256)?.as_chunks::<2>().0.iter();
    let name = name
        .map(|&pair| u16::from_le_bytes(pair))
        .take_while(|&unit| unit != 0);
    let name = String::from_utf16_lossy(&name.collect::<Vec<_>>());
    let pool = |field: usize| -> Result<Vec<Rc<str>>> {
        let at = u32_at(chunk, field)? as usize;
        let size = u32_at(chunk, at + 4)? as usize;
        string_pool(slice(chunk, at, size)?)
    };
    let (type_names, keys) = (pool(268)?, pool(276)?);
    // Ditambahkan belakangan; header lama tidak punya.
    let type_offset = if header >= 288 {
        u32_at(chunk, 284)?
    } else {
        0
    };
    let mut types = BTreeMap::<u8, Type>::new();
    // Banyak entri boleh menunjuk byte yang sama; totalnya dibatasi supaya tidak meledak.
    let mut budget = chunk.len() * 2;
    for child in chunks(chunk, header) {
        let (kind, child) = child?;
        if kind != TYPE && kind != TYPE_SPEC {
            continue;
        }
        let id = slice(child, 8, 1)?[0];
        let index = u32::from(id).checked_sub(1 + type_offset);
        let type_name = index.and_then(|index| type_names.get(index as usize));
        let type_name = type_name.ok_or(Error("tipe tanpa nama"))?;
        let found = types.entry(id).or_default();
        found.name = type_name.clone();
        if kind == TYPE_SPEC {
            found.entry_count = u32_at(child, 12)?;
        } else {
            found
                .variants
                .push(variant(child, &keys, values, &mut budget)?);
        }
    }
    Ok(Package { id, name, types })
}

fn variant(
    chunk: &[u8],
    keys: &[Rc<str>],
    values: &[Rc<str>],
    budget: &mut usize,
) -> Result<Variant> {
    let header = usize::from(u16_at(chunk, 2)?);
    let flags = slice(chunk, 9, 1)?[0];
    let count = u32_at(chunk, 12)? as usize;
    let start = u32_at(chunk, 16)? as usize;
    let config_size = u32_at(chunk, 20)? as usize;
    let config = Config::parse(slice(chunk, 20, config_size)?);
    if count > chunk.len() / 2 {
        return Err(Error("jumlah entri melebihi chunk"));
    }
    let mut entries = BTreeMap::new();
    for slot in 0..count {
        let (index, offset) = if flags & SPARSE != 0 {
            let at = header + slot * 4;
            let offset = usize::from(u16_at(chunk, at + 2)?) * 4;
            (u16_at(chunk, at)?, Some(offset))
        } else {
            let offset = if flags & OFFSET16 != 0 {
                let offset = u16_at(chunk, header + slot * 2)?;
                (offset != u16::MAX).then(|| usize::from(offset) * 4)
            } else {
                let offset = u32_at(chunk, header + slot * 4)?;
                (offset != u32::MAX).then_some(offset as usize)
            };
            let index = u16::try_from(slot).map_err(|_| Error("terlalu banyak entri"))?;
            (index, offset)
        };
        let Some(offset) = offset else {
            continue;
        };
        let at = start
            .checked_add(offset)
            .ok_or(Error("offset entri rusak"))?;
        entries.insert(index, entry(chunk, at, keys, values, budget)?);
    }
    Ok(Variant { config, entries })
}

fn entry(
    chunk: &[u8],
    at: usize,
    keys: &[Rc<str>],
    values: &[Rc<str>],
    budget: &mut usize,
) -> Result<Entry> {
    let flags = u16_at(chunk, at + 2)?;
    let string = |index: u32| {
        let found = values.get(index as usize);
        found.cloned().ok_or(Error("indeks string di luar pool"))
    };
    // `Res_value`: ukuran u16, satu byte nol, tipe, lalu isinya.
    let value = |at: usize| -> Result<Value> {
        xml::typed(slice(chunk, at + 3, 1)?[0], u32_at(chunk, at + 4)?, string)
    };
    let mut spend = |bytes: usize| {
        *budget = budget
            .checked_sub(bytes)
            .ok_or(Error("isi tabel melebihi batas"))?;
        Ok::<_, Error>(())
    };
    spend(8)?;
    let (key, data) = if flags & COMPACT != 0 {
        // Nama di tempat ukuran, tipe di byte atas flags, lalu isinya.
        let value = xml::typed((flags >> 8) as u8, u32_at(chunk, at + 4)?, string)?;
        (u32::from(u16_at(chunk, at)?), Data::Value(value))
    } else {
        let size = usize::from(u16_at(chunk, at)?);
        let key = u32_at(chunk, at + 4)?;
        if flags & COMPLEX == 0 {
            (key, Data::Value(value(at + size)?))
        } else {
            let parent = u32_at(chunk, at + 8)?;
            let count = u32_at(chunk, at + 12)? as usize;
            spend(count.saturating_mul(12))?;
            let items = (0..count)
                .map(|item| {
                    let at = at + size + item * 12;
                    Ok((u32_at(chunk, at)?, value(at + 4)?))
                })
                .collect::<Result<_>>()?;
            (key, Data::Bag { parent, items })
        }
    };
    let name = keys.get(key as usize).cloned();
    let name = name.ok_or(Error("nama entri di luar pool"))?;
    Ok(Entry { name, data })
}
