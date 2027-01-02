//! Central directory ZIP, entri `stored` dan `deflate`.
//!
//! Arsip dibaca lewat seek, jadi APK besar tidak perlu dimuat utuh.
//!
//! shortcut: ZIP64 ditolak; APK di atas 4 GiB atau 65535 entri belum ada.

use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};

use crate::{Error, Result, slice, u16_at, u32_at};

const END: u32 = 0x0605_4b50;
const CENTRAL: u32 = 0x0201_4b50;
const LOCAL: u32 = 0x0403_4b50;
/// Ukuran catatan akhir tanpa komentar.
const END_SIZE: usize = 22;

#[derive(Debug, Clone, Copy)]
struct Entry {
    method: u16,
    crc: u32,
    compressed: u32,
    size: u32,
    header: u32,
}

#[derive(Debug)]
pub struct Archive<R> {
    source: R,
    length: u64,
    entries: BTreeMap<String, Entry>,
}

const IO: Error = Error("arsip tidak bisa dibaca");

/// `length` byte mulai `offset`; ditolak sebelum dialokasikan kalau melewati akhir.
fn fetch<R: Read + Seek>(source: &mut R, size: u64, offset: u64, length: usize) -> Result<Vec<u8>> {
    let end = offset.checked_add(length as u64);
    if end.is_none_or(|end| end > size) {
        return Err(Error("data terpotong"));
    }
    source.seek(SeekFrom::Start(offset)).map_err(|_| IO)?;
    let mut data = vec![0; length];
    source.read_exact(&mut data).map_err(|_| IO)?;
    Ok(data)
}

impl<R: Read + Seek> Archive<R> {
    pub fn new(mut source: R) -> Result<Self> {
        let length = source.seek(SeekFrom::End(0)).map_err(|_| IO)?;
        // Catatan akhir ada di ekor, di depan komentar sepanjang paling banyak 64 KiB.
        let size = length.min((END_SIZE + usize::from(u16::MAX)) as u64);
        let tail = fetch(&mut source, length, length - size, size as usize)?;
        let end = find_end(&tail)?;
        let count = u16_at(&tail, end + 10)?;
        let directory_size = u32_at(&tail, end + 12)?;
        let directory = u32_at(&tail, end + 16)?;
        if count == u16::MAX || directory == u32::MAX {
            return Err(Error("ZIP64 belum didukung"));
        }
        let data = fetch(
            &mut source,
            length,
            directory.into(),
            directory_size as usize,
        )?;
        let mut at = 0;
        let mut entries = BTreeMap::new();
        for _ in 0..count {
            if u32_at(&data, at)? != CENTRAL {
                return Err(Error("central directory rusak"));
            }
            if u16_at(&data, at + 8)? & 1 != 0 {
                return Err(Error("entri terenkripsi"));
            }
            let entry = Entry {
                method: u16_at(&data, at + 10)?,
                crc: u32_at(&data, at + 16)?,
                compressed: u32_at(&data, at + 20)?,
                size: u32_at(&data, at + 24)?,
                header: u32_at(&data, at + 42)?,
            };
            let name_length = usize::from(u16_at(&data, at + 28)?);
            let skip = usize::from(u16_at(&data, at + 30)?) + usize::from(u16_at(&data, at + 32)?);
            let name = slice(&data, at + 46, name_length)?;
            let name = std::str::from_utf8(name).map_err(|_| Error("nama entri bukan UTF-8"))?;
            // Dua entri bernama sama bisa dibaca berbeda oleh pemeriksa dan pemakai (SEC-08).
            if entries.insert(name.to_owned(), entry).is_some() {
                return Err(Error("nama entri ganda"));
            }
            at += 46 + name_length + skip;
        }
        Ok(Self {
            source,
            length,
            entries,
        })
    }

    /// Nama semua entri, terurut. Belum diperiksa sebagai path.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    /// Isi entri. Yang lebih besar dari `limit` byte ditolak sebelum dibuka.
    pub fn read(&mut self, name: &str, limit: usize) -> Result<Vec<u8>> {
        let entry = *self.entries.get(name).ok_or(Error("entri tidak ada"))?;
        let size = entry.size as usize;
        if size > limit {
            return Err(Error("entri melewati batas ukuran"));
        }
        let header = u64::from(entry.header);
        let local = fetch(&mut self.source, self.length, header, 30)?;
        if u32_at(&local, 0)? != LOCAL {
            return Err(Error("local header rusak"));
        }
        let skip = u64::from(u16_at(&local, 26)?) + u64::from(u16_at(&local, 28)?);
        let stored = fetch(
            &mut self.source,
            self.length,
            header + 30 + skip,
            entry.compressed as usize,
        )?;
        let content = match entry.method {
            0 => stored,
            8 => miniz_oxide::inflate::decompress_to_vec_with_limit(&stored, size)
                .map_err(|_| Error("deflate rusak"))?,
            _ => return Err(Error("metode kompresi tidak dikenal")),
        };
        if content.len() != size || crc32(&content) != entry.crc {
            return Err(Error("isi entri tidak cocok dengan central directory"));
        }
        Ok(content)
    }
}

/// Posisi catatan akhir: yang paling belakang dengan panjang komentar yang pas.
fn find_end(data: &[u8]) -> Result<usize> {
    let last = data.len().checked_sub(END_SIZE);
    let last = last.ok_or(Error("bukan arsip ZIP"))?;
    let first = last.saturating_sub(usize::from(u16::MAX));
    (first..=last)
        .rev()
        .find(|&at| {
            u32_at(data, at) == Ok(END)
                && u16_at(data, at + 20).is_ok_and(|n| at + END_SIZE + usize::from(n) == data.len())
        })
        .ok_or(Error("bukan arsip ZIP"))
}

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (index, slot) in (0..).zip(&mut table) {
        *slot = (0..8).fold(index, |crc, _| {
            (crc >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(crc & 1))
        });
    }
    !data.iter().fold(!0, |crc, &byte| {
        (crc >> 8) ^ table[usize::from(crc as u8 ^ byte)]
    })
}

#[cfg(test)]
mod tests {
    use super::crc32;

    #[test]
    fn crc_matches_the_standard_check_value() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
    }
}
