use crate::container::to_usize;
use crate::error::{DexError, Result};
use crate::file::{DexFile, TypeIdx};
use crate::reader::Reader;

/// Instruksi sebuah method sebagai deretan code unit 16 bit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Instructions<'a> {
    bytes: &'a [u8],
}

impl<'a> Instructions<'a> {
    /// Jumlah code unit.
    pub fn len(&self) -> usize {
        self.bytes.len() / 2
    }

    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<u16> {
        let start = index.checked_mul(2)?;
        let unit = self.bytes.get(start..)?.first_chunk()?;
        Some(u16::from_le_bytes(*unit))
    }

    pub fn iter(&self) -> impl Iterator<Item = u16> + '_ {
        (0..self.len()).filter_map(|index| self.get(index))
    }

    pub(crate) fn bytes(&self) -> &'a [u8] {
        self.bytes
    }

    /// `count` code unit mulai dari `start`.
    pub(crate) fn slice(&self, start: u32, count: u32) -> Option<Self> {
        let start = to_usize(start).checked_mul(2)?;
        let end = to_usize(count).checked_mul(2)?.checked_add(start)?;
        let bytes = self.bytes.get(start..end)?;
        Some(Self { bytes })
    }
}

/// Rentang instruksi yang dijaga oleh satu handler.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TryItem {
    pub start: u32,
    /// Akhir rentang, eksklusif.
    pub end: u32,
    /// Posisi di [`CodeItem::handlers`].
    pub handler: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatchHandler {
    /// Tipe yang ditangkap dan alamat tujuannya, sesuai urutan pemeriksaan.
    pub typed: Vec<(TypeIdx, u32)>,
    pub catch_all: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeItem<'a> {
    pub registers_size: u16,
    pub ins_size: u16,
    pub outs_size: u16,
    pub(crate) debug_info_off: u32,
    pub instructions: Instructions<'a>,
    /// Terurut dan tidak saling tumpang tindih.
    pub tries: Vec<TryItem>,
    pub handlers: Vec<CatchHandler>,
    /// Posisi byte pertama setelah item ini.
    pub(crate) end: usize,
}

impl<'a> CodeItem<'a> {
    pub(crate) fn read(dex: &DexFile<'a>, offset: u32) -> Result<Self> {
        let malformed = |reason| DexError::Malformed {
            item: "code",
            offset,
            reason,
        };
        let mut reader = dex.item("code", offset, 4)?;
        let registers_size = reader.u16()?;
        let ins_size = reader.u16()?;
        let outs_size = reader.u16()?;
        let tries_size = reader.u16()?;
        let debug_info_off = reader.u32()?;
        let instruction_count = reader.u32()?;

        if ins_size > registers_size {
            return Err(malformed("ins_size melebihi registers_size"));
        }
        // Invoke bentuk pendek boleh mengulang register, jadi outs sampai 5 selalu sah.
        if outs_size > 5 && outs_size > registers_size {
            return Err(malformed("outs_size melebihi registers_size"));
        }
        if instruction_count == 0 {
            return Err(malformed("tidak ada instruksi"));
        }
        let byte_count = to_usize(instruction_count)
            .checked_mul(2)
            .ok_or(malformed("jumlah instruksi terlalu besar"))?;
        let instructions = Instructions {
            bytes: reader.bytes(byte_count)?,
        };

        let mut tries = Vec::new();
        let mut handlers = Vec::new();
        if tries_size != 0 {
            if !instruction_count.is_multiple_of(2) && reader.u16()? != 0 {
                return Err(malformed("padding sebelum try tidak nol"));
            }
            let mut raw_tries = reader.clone();
            reader.bytes(usize::from(tries_size).saturating_mul(8))?;

            let handlers_start = reader.pos();
            let handlers_size = reader.uleb128()?;
            if handlers_size == 0 || handlers_size > u32::from(u16::MAX) {
                return Err(malformed("jumlah handler tidak valid"));
            }
            let mut handler_offsets = Vec::new();
            for _ in 0..handlers_size {
                handler_offsets.push(reader.pos().saturating_sub(handlers_start));
                let size = reader.sleb128()?;
                let address = |reader: &mut Reader<'_>| -> Result<u32> {
                    let address = reader.uleb128()?;
                    if address >= instruction_count {
                        return Err(malformed("alamat handler di luar kode"));
                    }
                    Ok(address)
                };
                let mut typed = Vec::new();
                for _ in 0..size.unsigned_abs() {
                    let ty = dex.type_idx(reader.uleb128()?)?;
                    typed.push((ty, address(&mut reader)?));
                }
                let catch_all = if size <= 0 {
                    Some(address(&mut reader)?)
                } else {
                    None
                };
                handlers.push(CatchHandler { typed, catch_all });
            }

            let mut previous_end = 0;
            for _ in 0..tries_size {
                let start = raw_tries.u32()?;
                let end = start.checked_add(raw_tries.u16()?.into());
                let handler_offset = usize::from(raw_tries.u16()?);
                let end = end
                    .filter(|end| {
                        start >= previous_end && start < *end && *end <= instruction_count
                    })
                    .ok_or(malformed("rentang try tidak valid"))?;
                previous_end = end;
                // Offset dicatat sambil membaca maju, jadi sudah terurut.
                let handler = handler_offsets
                    .binary_search(&handler_offset)
                    .map_err(|_| malformed("try menunjuk handler yang tidak ada"))?;
                tries.push(TryItem {
                    start,
                    end,
                    handler,
                });
            }
        }
        Ok(Self {
            registers_size,
            ins_size,
            outs_size,
            debug_info_off,
            instructions,
            tries,
            handlers,
            end: reader.pos(),
        })
    }

    /// Posisi handler yang menjaga `pc` di [`Self::handlers`].
    pub fn handler_index(&self, pc: u32) -> Option<usize> {
        let after = self.tries.partition_point(|item| item.start <= pc);
        let item = self.tries.get(after.checked_sub(1)?)?;
        (pc < item.end).then_some(item.handler)
    }
}
