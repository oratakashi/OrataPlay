use crate::error::{DexError, Result};
use crate::file::{DexFile, StringIdx};

/// Instruksi mulai dari `address` berasal dari baris `line`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineEntry {
    pub address: u32,
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DebugInfo {
    pub parameter_names: Vec<Option<StringIdx>>,
    /// Terurut menurut alamat.
    pub lines: Vec<LineEntry>,
    pub(crate) end: usize,
}

impl DebugInfo {
    pub(crate) fn read(dex: &DexFile<'_>, offset: u32) -> Result<Self> {
        const FIRST_SPECIAL: u8 = 0x0a;
        const LINE_BASE: i32 = -4;
        const LINE_RANGE: u8 = 15;

        let malformed = |reason| DexError::Malformed {
            item: "debug_info",
            offset,
            reason,
        };
        let mut reader = dex.item("debug_info", offset, 1)?;
        let mut line = reader.uleb128()?;
        let parameter_count = reader.uleb128()?;
        if parameter_count > u32::from(u16::MAX) {
            return Err(malformed("terlalu banyak parameter"));
        }
        let check_string = |index: Option<u32>| index.map(|i| dex.string_idx(i)).transpose();
        let parameter_names = (0..parameter_count)
            .map(|_| check_string(reader.uleb128p1()?))
            .collect::<Result<_>>()?;

        let mut address = 0u32;
        let mut lines = Vec::new();
        loop {
            let opcode = reader.u8()?;
            match opcode {
                // Akhir urutan.
                0x00 => break,
                // Maju alamat.
                0x01 => {
                    address = address
                        .checked_add(reader.uleb128()?)
                        .ok_or(malformed("alamat terlalu besar"))?;
                }
                // Maju baris. Baris boleh berputar, sama seperti ART.
                0x02 => line = line.wrapping_add_signed(reader.sleb128()?),
                // Variabel lokal mulai (0x04 dengan signature), selesai, atau mulai lagi.
                0x03..=0x06 => {
                    if reader.uleb128()? > u32::from(u16::MAX) {
                        return Err(malformed("register tidak valid"));
                    }
                    if opcode <= 0x04 {
                        check_string(reader.uleb128p1()?)?;
                        reader.uleb128p1()?.map(|i| dex.type_idx(i)).transpose()?;
                    }
                    if opcode == 0x04 {
                        check_string(reader.uleb128p1()?)?;
                    }
                }
                // Akhir prolog dan awal epilog.
                0x07 | 0x08 => {}
                // Ganti nama file.
                0x09 => {
                    check_string(reader.uleb128p1()?)?;
                }
                FIRST_SPECIAL.. => {
                    let adjusted = opcode.saturating_sub(FIRST_SPECIAL);
                    address = address
                        .checked_add(u32::from(adjusted / LINE_RANGE))
                        .ok_or(malformed("alamat terlalu besar"))?;
                    let step = i32::from(adjusted % LINE_RANGE).saturating_add(LINE_BASE);
                    line = line.wrapping_add_signed(step);
                    lines.push(LineEntry { address, line });
                }
            }
        }
        Ok(Self {
            parameter_names,
            lines,
            end: reader.pos(),
        })
    }

    /// Nomor baris untuk instruksi di `address`.
    pub fn line_at(&self, address: u32) -> Option<u32> {
        let after = self.lines.partition_point(|entry| entry.address <= address);
        self.lines
            .get(after.checked_sub(1)?)
            .map(|entry| entry.line)
    }
}
