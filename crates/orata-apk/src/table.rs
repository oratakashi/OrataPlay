//! `resources.arsc`: tabel resource dan pencarian menurut konfigurasi.
//!
//! Byte tabel disimpan apa adanya; string dan entri baru dibaca saat diminta, karena
//! `framework-res` punya ratusan ribu entri (PERF-02).
//!
//! shortcut: chunk di balik feature flag dilewati. Tema, overlay, dan package dinamis belum
//! ada.

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

use crate::config::Config;
use crate::xml::{self, Pool, Value};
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
const STRING_VALUE: u8 = 0x03;

/// Rantai referensi dan parent style yang diikuti.
const MAX_CHAIN: usize = 20;

/// `Res_value` apa adanya. String ditunjuk lewat indeks ke [`Table::strings`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Raw {
    pub kind: u8,
    pub data: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Data {
    Value(Raw),
    /// Style, array, plurals, atau definisi atribut.
    Bag {
        parent: u32,
        items: Vec<(u32, Raw)>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub name: Arc<str>,
    pub data: Data,
}

/// Nilai satu tipe untuk satu konfigurasi.
#[derive(Debug)]
pub struct Variant {
    pub config: Config,
    /// Letak chunk-nya di tabel.
    chunk: Range<usize>,
    keys: Keys,
}

/// Pool beserta letaknya di tabel.
#[derive(Debug, Clone, Default)]
struct Keys {
    chunk: Range<usize>,
    pool: Pool,
}

impl Keys {
    fn get(&self, data: &[u8], index: usize) -> Option<Arc<str>> {
        self.pool.get(data.get(self.chunk.clone())?, index).ok()
    }
}

#[derive(Debug, Default)]
pub struct Type {
    pub name: Arc<str>,
    pub entry_count: u32,
    pub variants: Vec<Variant>,
}

#[derive(Debug)]
pub struct Package {
    pub id: u8,
    pub name: String,
    pub types: BTreeMap<u8, Type>,
}

#[derive(Debug, Default)]
pub struct Table {
    pub packages: Vec<Package>,
    data: Vec<u8>,
    strings: Keys,
}

/// Anak-anak sebuah chunk mulai `at`: jenis, letak, dan isinya.
fn chunks(data: &[u8], mut at: usize) -> impl Iterator<Item = Result<(u16, usize, &[u8])>> {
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
            Ok((u16_at(data, at)?, at, slice(data, at, size)?))
        };
        let result = next();
        at = match &result {
            Ok((_, _, chunk)) => at + chunk.len(),
            Err(_) => data.len(),
        };
        Some(result)
    })
}

impl Table {
    /// Memeriksa susunan chunk. Entri yang rusak baru ketahuan saat dibaca, dan dianggap
    /// tidak ada.
    pub fn parse(mut data: Vec<u8>) -> Result<Self> {
        if u16_at(&data, 0)? != TABLE {
            return Err(Error("bukan resources.arsc"));
        }
        let size = u32_at(&data, 4)? as usize;
        if size > data.len() {
            return Err(Error("tabel terpotong"));
        }
        data.truncate(size);
        let mut strings = Keys::default();
        let mut packages = Vec::new();
        for child in chunks(&data, usize::from(u16_at(&data, 2)?)) {
            let (kind, at, chunk) = child?;
            match kind {
                STRING_POOL => {
                    strings = Keys {
                        chunk: at..at + chunk.len(),
                        pool: Pool::parse(chunk)?,
                    };
                }
                PACKAGE => merge(&mut packages, package(chunk, at)?),
                _ => {}
            }
        }
        Ok(Self {
            packages,
            data,
            strings,
        })
    }

    pub fn string_count(&self) -> usize {
        self.strings.pool.count
    }

    /// String ke-`index` milik pool tabel.
    pub fn string(&self, index: u32) -> Option<Arc<str>> {
        self.strings.get(&self.data, index as usize)
    }

    /// Entri ke-`index` dari `variant`, kalau ada.
    pub fn entry(&self, variant: &Variant, index: u16) -> Option<Entry> {
        let chunk = self.data.get(variant.chunk.clone())?;
        let at = entry_offset(chunk, index).ok()??;
        entry(chunk, at, &self.data, &variant.keys, &self.strings).ok()
    }

    /// Indeks entri yang mungkin ada di `variant`.
    pub fn indices(&self, variant: &Variant) -> impl Iterator<Item = u16> + '_ {
        let chunk = self.data.get(variant.chunk.clone()).unwrap_or_default();
        let sparse = slice(chunk, 9, 1).is_ok_and(|flags| flags[0] & SPARSE != 0);
        let header = usize::from(u16_at(chunk, 2).unwrap_or_default());
        let count = u32_at(chunk, 12).unwrap_or_default() as usize;
        (0..count.min(chunk.len() / 2)).filter_map(move |slot| match sparse {
            true => u16_at(chunk, header + slot * 4).ok(),
            false => u16::try_from(slot).ok(),
        })
    }

    /// Nilai bertipe dari sebuah `Res_value`.
    pub fn value(&self, raw: Raw) -> Value {
        let string = |index: u32| {
            self.string(index)
                .ok_or(Error("indeks string di luar pool"))
        };
        xml::typed(raw.kind, raw.data, string).unwrap_or(Value::Null)
    }

    pub fn type_of(&self, id: u32) -> Option<&Type> {
        let package = self.packages.iter().find(|p| u32::from(p.id) == id >> 24)?;
        package.types.get(&((id >> 16) as u8))
    }

    /// `tipe/nama` sebuah resource.
    pub fn name(&self, id: u32) -> Option<String> {
        let kind = self.type_of(id)?;
        let mut all = kind.variants.iter();
        let entry = all.find_map(|variant| self.entry(variant, id as u16))?;
        Some(format!("{}/{}", kind.name, entry.name))
    }

    /// Nilai yang paling cocok dengan `device`, beserta konfigurasinya.
    pub fn get(&self, id: u32, device: &Config) -> Option<(&Config, Entry)> {
        let candidates = self.type_of(id)?.variants.iter().filter_map(|variant| {
            if !variant.config.matches(device) {
                return None;
            }
            let entry = self.entry(variant, id as u16)?;
            Some((&variant.config, entry))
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
            match entry.data {
                Data::Value(raw) => match self.value(raw) {
                    // Referensi ke luar tabel ini, misalnya ke framework, dibiarkan.
                    Value::Reference(next) if next != 0 && self.type_of(next).is_some() => {
                        id = next;
                    }
                    value => return Some(value),
                },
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

fn package(chunk: &[u8], base: usize) -> Result<Package> {
    let header = usize::from(u16_at(chunk, 2)?);
    let id = u8::try_from(u32_at(chunk, 8)?).map_err(|_| Error("ID package rusak"))?;
    let name = slice(chunk, 12, 256)?.as_chunks::<2>().0.iter();
    let name = name
        .map(|&pair| u16::from_le_bytes(pair))
        .take_while(|&unit| unit != 0);
    let name = String::from_utf16_lossy(&name.collect::<Vec<_>>());
    let pool = |field: usize| -> Result<Keys> {
        let at = u32_at(chunk, field)? as usize;
        let size = u32_at(chunk, at + 4)? as usize;
        let found = slice(chunk, at, size)?;
        Ok(Keys {
            chunk: base + at..base + at + size,
            pool: Pool::parse(found)?,
        })
    };
    let (type_names, keys) = (pool(268)?, pool(276)?);
    // Ditambahkan belakangan; header lama tidak punya.
    let type_offset = if header >= 288 {
        u32_at(chunk, 284)?
    } else {
        0
    };
    let mut types = BTreeMap::<u8, Type>::new();
    for child in chunks(chunk, header) {
        let (kind, at, child) = child?;
        if kind != TYPE && kind != TYPE_SPEC {
            continue;
        }
        let id = slice(child, 8, 1)?[0];
        let found = types.entry(id).or_default();
        if found.name.is_empty() {
            let index = u32::from(id).checked_sub(type_offset.saturating_add(1));
            let names = slice(chunk, type_names.chunk.start - base, type_names.chunk.len())?;
            let index = index.ok_or(Error("tipe tanpa nama"))?;
            found.name = type_names.pool.get(names, index as usize)?;
        }
        if kind == TYPE_SPEC {
            found.entry_count = u32_at(child, 12)?;
        } else {
            let config_size = u32_at(child, 20)? as usize;
            found.variants.push(Variant {
                config: Config::parse(slice(child, 20, config_size)?),
                chunk: base + at..base + at + child.len(),
                keys: keys.clone(),
            });
        }
    }
    Ok(Package { id, name, types })
}

/// Letak entri ke-`index` di chunk tipe; `None` kalau tidak ada di konfigurasi ini.
fn entry_offset(chunk: &[u8], index: u16) -> Result<Option<usize>> {
    let header = usize::from(u16_at(chunk, 2)?);
    let flags = slice(chunk, 9, 1)?[0];
    let count = u32_at(chunk, 12)? as usize;
    let start = u32_at(chunk, 16)? as usize;
    if count > chunk.len() / 2 {
        return Err(Error("jumlah entri melebihi chunk"));
    }
    let offset = if flags & SPARSE != 0 {
        // Terurut menurut indeks.
        let (mut low, mut high) = (0, count);
        while low < high {
            let middle = (low + high) / 2;
            if u16_at(chunk, header + middle * 4)? < index {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        if low < count && u16_at(chunk, header + low * 4)? == index {
            Some(usize::from(u16_at(chunk, header + low * 4 + 2)?) * 4)
        } else {
            None
        }
    } else if usize::from(index) >= count {
        None
    } else if flags & OFFSET16 != 0 {
        let offset = u16_at(chunk, header + usize::from(index) * 2)?;
        (offset != u16::MAX).then(|| usize::from(offset) * 4)
    } else {
        let offset = u32_at(chunk, header + usize::from(index) * 4)?;
        (offset != u32::MAX).then_some(offset as usize)
    };
    match offset {
        Some(offset) => start
            .checked_add(offset)
            .map(Some)
            .ok_or(Error("offset entri rusak")),
        None => Ok(None),
    }
}

fn entry(chunk: &[u8], at: usize, data: &[u8], keys: &Keys, strings: &Keys) -> Result<Entry> {
    let flags = u16_at(chunk, at + 2)?;
    let checked = |kind: u8, value: u32| {
        if kind == STRING_VALUE && value as usize >= strings.pool.count {
            return Err(Error("indeks string di luar pool"));
        }
        Ok(Raw { kind, data: value })
    };
    // `Res_value`: ukuran u16, satu byte nol, tipe, lalu isinya.
    let value = |at: usize| checked(slice(chunk, at + 3, 1)?[0], u32_at(chunk, at + 4)?);
    let (key, found) = if flags & COMPACT != 0 {
        // Nama di tempat ukuran, tipe di byte atas flags, lalu isinya.
        let value = checked((flags >> 8) as u8, u32_at(chunk, at + 4)?)?;
        (u32::from(u16_at(chunk, at)?), Data::Value(value))
    } else {
        let size = usize::from(u16_at(chunk, at)?);
        let key = u32_at(chunk, at + 4)?;
        if flags & COMPLEX == 0 {
            (key, Data::Value(value(at + size)?))
        } else {
            let parent = u32_at(chunk, at + 8)?;
            let count = u32_at(chunk, at + 12)? as usize;
            // Seluruh item harus muat sebelum apa pun dialokasikan.
            slice(chunk, at + size, count.saturating_mul(12))?;
            let items = (0..count)
                .map(|item| {
                    let at = at + size + item * 12;
                    Ok((u32_at(chunk, at)?, value(at + 4)?))
                })
                .collect::<Result<_>>()?;
            (key, Data::Bag { parent, items })
        }
    };
    let name = keys.get(data, key as usize);
    let name = name.ok_or(Error("nama entri di luar pool"))?;
    Ok(Entry { name, data: found })
}
