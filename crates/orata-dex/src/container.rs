use crate::error::{DexError, Result};
use crate::file::DexFile;
use crate::reader::Reader;
use crate::validate::{Budget, validate};

const CHECKSUM_START: usize = 12;
const ENDIAN_CONSTANT: u32 = 0x1234_5678;
const HEADER_SIZE: u32 = 0x70;
const HEADER_SIZE_V41: u32 = 0x78;

/// Letak sebuah tabel. Offset dihitung dari awal container.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Section {
    pub offset: u32,
    pub size: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    /// Nomor versi, misalnya 35 atau 41.
    pub version: u16,
    pub checksum: u32,
    /// SHA-1 yang tertulis di file. Tidak diverifikasi, sama seperti ART.
    pub signature: [u8; 20],
    pub file_size: u32,
    /// Letak header ini di dalam container. Selalu 0 sebelum versi 41.
    pub header_offset: u32,
    pub header_size: u32,
    pub map_offset: u32,
    pub string_ids: Section,
    pub type_ids: Section,
    pub proto_ids: Section,
    pub field_ids: Section,
    pub method_ids: Section,
    pub class_defs: Section,
}

/// Satu file `.dex`. Mulai versi 41 isinya bisa beberapa DEX yang berbagi data.
#[derive(Debug, Clone)]
pub struct DexContainer<'a> {
    dex_files: Vec<DexFile<'a>>,
}

impl<'a> DexContainer<'a> {
    /// Membaca dan memvalidasi seluruh struktur (lapis 1 di ADR 0005).
    ///
    /// Instruksi di dalam method belum diperiksa di sini.
    pub fn parse(data: &'a [u8]) -> Result<Self> {
        let first = Header::read(data, 0)?;
        let container_size = first.container_size(data)?;
        let container = Reader::new(data, 0).bytes(to_usize(container_size))?;

        let mut budget = Budget::for_size(container.len());
        let mut dex_files = Vec::new();
        let mut offset = 0u32;
        // `file_size` selalu lebih besar dari nol, jadi loop ini pasti maju.
        while offset < container_size {
            let header = Header::read(container, offset)?;
            if header.version != first.version {
                return Err(bad_header("version", u32::from(header.version)));
            }
            if header.container_size(container)? != container_size {
                return Err(bad_header("container_size", container_size));
            }
            offset = offset
                .checked_add(header.file_size)
                .ok_or(bad_header("file_size", header.file_size))?;
            let dex = DexFile::new(container, header);
            dex_files.push(validate(dex, &mut budget)?);
        }
        Ok(Self { dex_files })
    }

    /// Tidak pernah kosong.
    pub fn dex_files(&self) -> &[DexFile<'a>] {
        &self.dex_files
    }
}

impl Header {
    fn read(data: &[u8], offset: u32) -> Result<Self> {
        let start = to_usize(offset);
        let mut reader = Reader::new(data, start);
        let version = match reader.bytes(8)? {
            [b'd', b'e', b'x', b'\n', a, b, c, 0] => parse_version([*a, *b, *c])?,
            _ => return Err(DexError::BadMagic { offset: start }),
        };
        let expected_size = if version >= 41 {
            HEADER_SIZE_V41
        } else {
            HEADER_SIZE
        };

        let checksum = reader.u32()?;
        let mut signature = [0; 20];
        for (target, byte) in signature.iter_mut().zip(reader.bytes(20)?) {
            *target = *byte;
        }
        let file_size = reader.u32()?;
        let header_size = reader.u32()?;
        if header_size != expected_size {
            return Err(bad_header("header_size", header_size));
        }
        if file_size < header_size || (version >= 41 && !file_size.is_multiple_of(4)) {
            return Err(bad_header("file_size", file_size));
        }
        let endian = reader.u32()?;
        if endian != ENDIAN_CONSTANT {
            return Err(bad_header("endian_tag", endian));
        }

        let own_bytes = Reader::new(data, start).bytes(to_usize(file_size))?;
        let computed = adler32(own_bytes.get(CHECKSUM_START..).unwrap_or_default());
        if computed != checksum {
            return Err(DexError::BadChecksum {
                stored: checksum,
                computed,
            });
        }

        let mut section = || -> Result<Section> {
            Ok(Section {
                size: reader.u32()?,
                offset: reader.u32()?,
            })
        };
        let _link = section()?;
        let map_offset = reader.u32()?;
        let mut section = || -> Result<Section> {
            Ok(Section {
                size: reader.u32()?,
                offset: reader.u32()?,
            })
        };
        let string_ids = section()?;
        let type_ids = section()?;
        let proto_ids = section()?;
        let field_ids = section()?;
        let method_ids = section()?;
        let class_defs = section()?;
        let _data = section()?;

        let mut header_offset = 0;
        if version >= 41 {
            let _container_size = reader.u32()?;
            header_offset = reader.u32()?;
        }
        if header_offset != offset {
            return Err(bad_header("header_offset", header_offset));
        }
        Ok(Self {
            version,
            checksum,
            signature,
            file_size,
            header_offset,
            header_size,
            map_offset,
            string_ids,
            type_ids,
            proto_ids,
            field_ids,
            method_ids,
            class_defs,
        })
    }

    fn container_size(&self, data: &[u8]) -> Result<u32> {
        if self.version < 41 {
            return Ok(self.file_size);
        }
        let position = to_usize(self.header_offset).saturating_add(to_usize(HEADER_SIZE));
        let size = Reader::new(data, position).u32()?;
        let end = self.header_offset.checked_add(self.file_size);
        if end.is_none_or(|end| end > size) || to_usize(size) > data.len() {
            return Err(bad_header("container_size", size));
        }
        Ok(size)
    }
}

fn parse_version(version: [u8; 3]) -> Result<u16> {
    // 036 dilewati: ART juga menolaknya karena bug di Dalvik lama.
    match &version {
        b"035" => Ok(35),
        b"037" => Ok(37),
        b"038" => Ok(38),
        b"039" => Ok(39),
        b"040" => Ok(40),
        b"041" => Ok(41),
        _ => Err(DexError::UnsupportedVersion { version }),
    }
}

fn bad_header(field: &'static str, value: u32) -> DexError {
    DexError::BadHeader { field, value }
}

/// Host selalu 64 bit (PRD), jadi konversi ini tidak pernah memotong nilai.
pub(crate) fn to_usize(value: u32) -> usize {
    const { assert!(usize::BITS >= u32::BITS) };
    value as usize
}

fn adler32(data: &[u8]) -> u32 {
    const MODULUS: u32 = 65521;
    // Jumlah byte terbanyak sebelum `b` bisa melewati 32 bit.
    const CHUNK: usize = 5552;
    let (mut a, mut b) = (1u32, 0u32);
    for chunk in data.chunks(CHUNK) {
        for byte in chunk {
            a = a.wrapping_add(u32::from(*byte));
            b = b.wrapping_add(a);
        }
        a %= MODULUS;
        b %= MODULUS;
    }
    (b << 16) | a
}

#[cfg(test)]
mod tests {
    use super::adler32;

    #[test]
    fn adler32_known_values() {
        assert_eq!(adler32(b""), 1);
        assert_eq!(adler32(b"Wikipedia"), 0x11e6_0398);
        // Nilai terbesar di setiap byte menguji batas overflow per potongan.
        let naive = |data: &[u8]| {
            let (mut a, mut b) = (1u64, 0u64);
            for byte in data {
                a = (a + u64::from(*byte)) % 65521;
                b = (b + a) % 65521;
            }
            u32::try_from((b << 16) | a).unwrap()
        };
        let data = vec![0xff; 20_000];
        assert_eq!(adler32(&data), naive(&data));
    }
}
