use std::cmp::Ordering;
use std::fmt;

use crate::error::{DexError, Result};
use crate::reader::Reader;

/// String DEX dalam Modified UTF-8 yang sudah divalidasi, tanpa NUL penutup.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct DexString<'a> {
    bytes: &'a [u8],
    utf16_len: u32,
}

impl<'a> DexString<'a> {
    /// Membaca `string_data_item`: panjang UTF-16, isi, lalu NUL.
    pub(crate) fn read(reader: &mut Reader<'a>) -> Result<Self> {
        let utf16_len = reader.uleb128()?;
        let start = reader.clone();
        for _ in 0..utf16_len {
            let offset = reader.pos();
            read_unit(reader)?.ok_or(malformed(offset, "lebih pendek dari panjang UTF-16"))?;
        }
        let len = reader.pos().saturating_sub(start.pos());
        let end = reader.pos();
        if reader.u8()? != 0 {
            return Err(malformed(end, "lebih panjang dari panjang UTF-16"));
        }
        let bytes = start.clone().bytes(len)?;
        Ok(Self { bytes, utf16_len })
    }

    /// Byte Modified UTF-8. Untuk teks ASCII tanpa NUL, sama dengan teksnya.
    pub fn as_bytes(&self) -> &'a [u8] {
        self.bytes
    }

    pub fn utf16_len(&self) -> u32 {
        self.utf16_len
    }

    /// Code unit UTF-16, termasuk surrogate yang tidak berpasangan.
    pub fn code_units(&self) -> impl Iterator<Item = u16> + use<'a> {
        let mut reader = Reader::new(self.bytes, 0);
        // Isi sudah divalidasi di `read`, jadi error hanya berarti akhir data.
        std::iter::from_fn(move || read_unit(&mut reader).ok().flatten())
    }

    pub(crate) fn chars(&self) -> impl Iterator<Item = Option<char>> + use<'a> {
        char::decode_utf16(self.code_units()).map(std::result::Result::ok)
    }

    /// Urutan yang dipakai tabel string DEX: per code unit UTF-16.
    pub(crate) fn compare(&self, other: &Self) -> Ordering {
        self.code_units().cmp(other.code_units())
    }
}

/// Surrogate yang tidak berpasangan ditampilkan sebagai U+FFFD.
impl fmt::Display for DexString<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.chars()
            .try_for_each(|c| fmt::Write::write_char(f, c.unwrap_or(char::REPLACEMENT_CHARACTER)))
    }
}

impl fmt::Debug for DexString<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.to_string())
    }
}

fn malformed(offset: usize, reason: &'static str) -> DexError {
    DexError::Malformed {
        item: "string",
        offset: u32::try_from(offset).unwrap_or(u32::MAX),
        reason,
    }
}

/// Membaca satu code unit. `None` berarti byte NUL.
fn read_unit(reader: &mut Reader<'_>) -> Result<Option<u16>> {
    let offset = reader.pos();
    let first = reader.u8()?;
    let mut continuation = || -> Result<u16> {
        let byte = reader.u8()?;
        if byte & 0xc0 == 0x80 {
            Ok(u16::from(byte & 0x3f))
        } else {
            Err(malformed(offset, "byte lanjutan tidak valid"))
        }
    };
    let unit = match first {
        0 => return Ok(None),
        0x01..=0x7f => u16::from(first),
        0xc0..=0xdf => {
            let unit = (u16::from(first & 0x1f) << 6) | continuation()?;
            // Dua byte untuk nilai kecil hanya sah untuk U+0000.
            if unit != 0 && unit < 0x80 {
                return Err(malformed(offset, "pengodean terlalu panjang"));
            }
            unit
        }
        0xe0..=0xef => {
            let high = continuation()?;
            let unit = (u16::from(first & 0x0f) << 12) | (high << 6) | continuation()?;
            if unit < 0x800 {
                return Err(malformed(offset, "pengodean terlalu panjang"));
            }
            unit
        }
        _ => return Err(malformed(offset, "byte awal tidak valid")),
    };
    Ok(Some(unit))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(bytes: &[u8]) -> Result<DexString<'_>> {
        DexString::read(&mut Reader::new(bytes, 0))
    }

    #[test]
    fn decodes_every_encoding_length() {
        let text = read(b"\x04A\xc3\xa9\xe2\x82\xac\xc0\x80\0").unwrap();
        assert_eq!(
            text.code_units().collect::<Vec<_>>(),
            [0x41, 0xe9, 0x20ac, 0]
        );
        assert_eq!(text.to_string(), "Aé€\0");
    }

    #[test]
    fn surrogates_are_three_bytes_each() {
        let pair = read(b"\x02\xed\xa0\xbd\xed\xb8\x80\0").unwrap();
        assert_eq!(pair.to_string(), "😀");
        let lone = read(b"\x01\xed\xa0\xbd\0").unwrap();
        assert_eq!(lone.code_units().collect::<Vec<_>>(), [0xd83d]);
        assert_eq!(lone.to_string(), "\u{fffd}");
    }

    #[test]
    fn rejects_invalid_data() {
        for bytes in [
            b"\x02A\0".as_slice(),
            b"\x01AB\0",
            b"\x01\x80\0",
            b"\x01\xf0\x9f\x98\x80\0",
            b"\x01\xc1\x81\0",
            b"\x01\xe0\x80\x80\0",
            b"\x01\xc3A\0",
            b"\x01A",
            b"\xff\xff\xff\xff\x0fA",
        ] {
            assert!(read(bytes).is_err(), "{}", bytes.escape_ascii());
        }
    }
}
