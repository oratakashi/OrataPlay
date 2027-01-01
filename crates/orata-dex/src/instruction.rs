use crate::code::Instructions;
use crate::error::{DexError, Result};
use crate::opcode::{Format, Opcode};

/// Operand sebuah instruksi. Semua offset dihitung dari awal instruksi itu sendiri.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operands {
    None,
    A {
        a: u16,
    },
    AB {
        a: u16,
        b: u16,
    },
    ABC {
        a: u16,
        b: u16,
        c: u16,
    },
    /// Konstanta yang sudah diperluas tandanya, dan digeser untuk `const/high16`.
    Literal {
        a: u16,
        value: i64,
    },
    BinaryLiteral {
        a: u16,
        b: u16,
        value: i32,
    },
    Branch {
        offset: i32,
    },
    BranchA {
        a: u16,
        offset: i32,
    },
    BranchAB {
        a: u16,
        b: u16,
        offset: i32,
    },
    /// Instruksi `switch` atau `fill-array-data`.
    Payload {
        a: u16,
        offset: i32,
    },
    IndexA {
        a: u16,
        index: u32,
    },
    IndexAB {
        a: u16,
        b: u16,
        index: u32,
    },
    Arguments {
        arguments: Arguments,
        index: u32,
    },
    /// `invoke-polymorphic`.
    Polymorphic {
        arguments: Arguments,
        index: u32,
        proto: u32,
    },
}

/// Register argumen untuk `invoke` dan `filled-new-array`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arguments {
    List { count: u8, registers: [u8; 5] },
    Range { first: u16, count: u8 },
}

impl Arguments {
    /// Jumlah register, dengan `long` dan `double` dihitung dua.
    pub fn len(&self) -> usize {
        match *self {
            Self::List { count, .. } | Self::Range { count, .. } => count.into(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Nomor register bisa melewati 65535 kalau kodenya tidak valid.
    pub fn iter(&self) -> impl Iterator<Item = u32> + use<> {
        let arguments = *self;
        (0..self.len()).filter_map(move |position| match arguments {
            Self::List { registers, .. } => registers.get(position).copied().map(u32::from),
            Self::Range { first, .. } => {
                u32::from(first).checked_add(u32::try_from(position).ok()?)
            }
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Instruction {
    pub opcode: Opcode,
    pub operands: Operands,
}

/// Data yang disimpan di antara instruksi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Payload<'a> {
    PackedSwitch {
        first_key: i32,
        targets: Ints<'a>,
    },
    /// Kunci dan target di posisi yang sama saling berpasangan.
    SparseSwitch {
        keys: Ints<'a>,
        targets: Ints<'a>,
    },
    /// `data` berisi tepat `count` elemen selebar `width` byte, little-endian.
    ArrayData {
        width: u16,
        count: u32,
        data: &'a [u8],
    },
}

/// Deretan `i32` di dalam payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ints<'a> {
    units: Instructions<'a>,
}

impl<'a> Ints<'a> {
    pub fn len(&self) -> usize {
        self.units.len() / 2
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn get(&self, index: usize) -> Option<i32> {
        let low = index.checked_mul(2)?;
        let high = low.checked_add(1)?;
        Some(join(self.units.get(low)?, self.units.get(high)?))
    }

    pub fn iter(&self) -> impl Iterator<Item = i32> + use<'a> {
        let ints = *self;
        (0..ints.len()).filter_map(move |index| ints.get(index))
    }
}

/// Satu langkah di aliran kode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item<'a> {
    Instruction(Instruction),
    Payload(Payload<'a>),
}

fn join(low: u16, high: u16) -> i32 {
    let [a, b] = low.to_le_bytes();
    let [c, d] = high.to_le_bytes();
    i32::from_le_bytes([a, b, c, d])
}

fn low_nibble(byte: u8) -> u8 {
    byte & 0xf
}

fn high_nibble(byte: u8) -> u8 {
    byte >> 4
}

impl<'a> Instructions<'a> {
    /// Membaca item yang dimulai di `pc`, beserta panjangnya dalam code unit.
    pub fn decode(&self, pc: u32) -> Result<(Item<'a>, u32)> {
        let at = |position: u32| -> Result<u16> {
            pc.checked_add(position)
                .and_then(|index| self.get(usize::try_from(index).ok()?))
                .ok_or(DexError::BadInstruction {
                    pc,
                    reason: "terpotong oleh akhir kode",
                })
        };
        let first = at(0)?;
        if let 0x0100 | 0x0200 | 0x0300 = first {
            let (payload, units) = self.payload(pc, first, at)?;
            return Ok((Item::Payload(payload), units));
        }

        let [byte, high] = first.to_le_bytes();
        let opcode = Opcode::from_byte(byte).ok_or(DexError::BadInstruction {
            pc,
            reason: "opcode tidak dikenal",
        })?;
        let wide_a = u16::from(high);
        let (a, b) = (low_nibble(high).into(), high_nibble(high).into());
        let signed = |position| -> Result<i32> { Ok(at(position)?.cast_signed().into()) };
        let int = |position: u32| -> Result<i32> {
            Ok(join(at(position)?, at(position.saturating_add(1))?))
        };
        let list = || -> Result<Arguments> {
            let [cd, ef] = at(2)?.to_le_bytes();
            let count = high_nibble(high);
            if count > 5 {
                return Err(DexError::BadInstruction {
                    pc,
                    reason: "jumlah argumen lebih dari 5",
                });
            }
            Ok(Arguments::List {
                count,
                registers: [
                    low_nibble(cd),
                    high_nibble(cd),
                    low_nibble(ef),
                    high_nibble(ef),
                    low_nibble(high),
                ],
            })
        };
        let range = || -> Result<Arguments> {
            Ok(Arguments::Range {
                first: at(2)?,
                count: high,
            })
        };

        let format = opcode.info().format;
        let operands = match format {
            Format::F10x => Operands::None,
            Format::F12x => Operands::AB { a, b },
            Format::F11n => Operands::Literal {
                a,
                value: i64::from(high.cast_signed() >> 4),
            },
            Format::F11x => Operands::A { a: wide_a },
            Format::F10t => Operands::Branch {
                offset: high.cast_signed().into(),
            },
            Format::F20t => Operands::Branch { offset: signed(1)? },
            Format::F30t => Operands::Branch { offset: int(1)? },
            Format::F22x => Operands::AB {
                a: wide_a,
                b: at(1)?,
            },
            Format::F32x => Operands::AB {
                a: at(1)?,
                b: at(2)?,
            },
            Format::F21t => Operands::BranchA {
                a: wide_a,
                offset: signed(1)?,
            },
            Format::F21s => Operands::Literal {
                a: wide_a,
                value: signed(1)?.into(),
            },
            Format::F21h => {
                let shift = if opcode == Opcode::ConstHigh16 {
                    16
                } else {
                    48
                };
                Operands::Literal {
                    a: wide_a,
                    value: i64::from(signed(1)?) << shift,
                }
            }
            Format::F21c => Operands::IndexA {
                a: wide_a,
                index: at(1)?.into(),
            },
            Format::F31c => Operands::IndexA {
                a: wide_a,
                index: int(1)?.cast_unsigned(),
            },
            Format::F23x => {
                let [b, c] = at(1)?.to_le_bytes();
                Operands::ABC {
                    a: wide_a,
                    b: b.into(),
                    c: c.into(),
                }
            }
            Format::F22b => {
                let [b, value] = at(1)?.to_le_bytes();
                Operands::BinaryLiteral {
                    a: wide_a,
                    b: b.into(),
                    value: value.cast_signed().into(),
                }
            }
            Format::F22t => Operands::BranchAB {
                a,
                b,
                offset: signed(1)?,
            },
            Format::F22s => Operands::BinaryLiteral {
                a,
                b,
                value: signed(1)?,
            },
            Format::F22c => Operands::IndexAB {
                a,
                b,
                index: at(1)?.into(),
            },
            Format::F31t => Operands::Payload {
                a: wide_a,
                offset: int(1)?,
            },
            Format::F31i => Operands::Literal {
                a: wide_a,
                value: int(1)?.into(),
            },
            Format::F35c | Format::F3rc => Operands::Arguments {
                arguments: if format == Format::F35c {
                    list()?
                } else {
                    range()?
                },
                index: at(1)?.into(),
            },
            Format::F45cc | Format::F4rcc => Operands::Polymorphic {
                arguments: if format == Format::F45cc {
                    list()?
                } else {
                    range()?
                },
                index: at(1)?.into(),
                proto: at(3)?.into(),
            },
            Format::F51l => {
                let low = u64::from(int(1)?.cast_unsigned());
                let high = u64::from(int(3)?.cast_unsigned());
                Operands::Literal {
                    a: wide_a,
                    value: (high << 32 | low).cast_signed(),
                }
            }
        };
        let instruction = Instruction { opcode, operands };
        Ok((Item::Instruction(instruction), format.units()))
    }

    fn payload(
        &self,
        pc: u32,
        signature: u16,
        at: impl Fn(u32) -> Result<u16>,
    ) -> Result<(Payload<'a>, u32)> {
        let truncated = DexError::BadInstruction {
            pc,
            reason: "payload terpotong oleh akhir kode",
        };
        // Potongan `count` code unit, `skip` unit setelah awal payload.
        let units = |skip: u32, count: u32| -> Result<Instructions<'a>> {
            pc.checked_add(skip)
                .and_then(|start| self.slice(start, count))
                .ok_or(truncated.clone())
        };
        let count = u32::from(at(1)?);
        // Semua hitungan di bawah paling besar sekitar 4 kali u16, jadi tidak jenuh.
        let pairs = count.saturating_mul(2);
        Ok(match signature {
            0x0100 => {
                let payload = Payload::PackedSwitch {
                    first_key: join(at(2)?, at(3)?),
                    targets: Ints {
                        units: units(4, pairs)?,
                    },
                };
                (payload, pairs.saturating_add(4))
            }
            0x0200 => {
                let payload = Payload::SparseSwitch {
                    keys: Ints {
                        units: units(2, pairs)?,
                    },
                    targets: Ints {
                        units: units(pairs.saturating_add(2), pairs)?,
                    },
                };
                (payload, pairs.saturating_mul(2).saturating_add(2))
            }
            _ => {
                let width = at(1)?;
                let count = join(at(2)?, at(3)?).cast_unsigned();
                let bytes = u32::from(width)
                    .checked_mul(count)
                    .ok_or(truncated.clone())?;
                let length = bytes.div_ceil(2);
                let data = units(4, length)?
                    .bytes()
                    .get(..usize::try_from(bytes).unwrap_or(usize::MAX))
                    .ok_or(truncated.clone())?;
                let total = length.checked_add(4).ok_or(truncated.clone())?;
                (Payload::ArrayData { width, count, data }, total)
            }
        })
    }

    /// Semua item dari awal sampai akhir kode, dengan alamatnya. Berhenti setelah
    /// error pertama, karena sesudah itu batas instruksi tidak diketahui.
    pub fn items(&self) -> impl Iterator<Item = (u32, Result<Item<'a>>)> + use<'a> {
        let code = *self;
        let mut next = Some(0);
        std::iter::from_fn(move || {
            let pc = next?;
            if usize::try_from(pc).ok()? >= code.len() {
                return None;
            }
            let decoded = code.decode(pc);
            next = decoded
                .as_ref()
                .ok()
                .and_then(|(_, units)| pc.checked_add(*units));
            Some((pc, decoded.map(|(item, _)| item)))
        })
    }
}
