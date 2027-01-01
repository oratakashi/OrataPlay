use std::fmt::{self, Write};

use crate::error::Result;
use crate::file::{DexFile, FieldIdx, MethodIdx, ProtoIdx, StringIdx, TypeIdx};
use crate::instruction::{Arguments, Instruction, Item, Operands, Payload};
use crate::opcode::{Format, IndexKind, Opcode};

/// Satu item dalam bentuk teks. Susunannya mengikuti `dexdump`, kecuali konstanta 32
/// dan 64 bit yang selalu ditampilkan sebagai bilangan bulat.
pub struct Disassembly<'c, 'a> {
    pub(crate) dex: &'c DexFile<'a>,
    pub(crate) pc: u32,
    pub(crate) item: Item<'a>,
}

impl fmt::Display for Disassembly<'_, '_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.item {
            Item::Payload(Payload::PackedSwitch { first_key, targets }) => {
                write!(f, "packed-switch-data first={first_key} [")?;
                write_list(f, targets.iter().map(signed_hex))
            }
            Item::Payload(Payload::SparseSwitch { keys, targets }) => {
                f.write_str("sparse-switch-data [")?;
                let pairs = keys.iter().zip(targets.iter());
                write_list(f, pairs.map(|(k, t)| format!("{k}: {}", signed_hex(t))))
            }
            Item::Payload(Payload::ArrayData { width, count, data }) => {
                write!(f, "array-data width={width} count={count} [")?;
                write_list(f, data.iter().map(|byte| format!("{byte:02x}")))
            }
            Item::Instruction(instruction) => self.instruction(f, &instruction),
        }
    }
}

/// Menulis maksimal 16 elemen, lalu kurung tutup.
fn write_list(f: &mut fmt::Formatter<'_>, items: impl Iterator<Item = String>) -> fmt::Result {
    for (position, item) in items.enumerate() {
        if position == 16 {
            f.write_str(", ...")?;
            break;
        }
        if position > 0 {
            f.write_str(", ")?;
        }
        f.write_str(&item)?;
    }
    f.write_char(']')
}

fn signed_hex(offset: i32) -> String {
    let sign = if offset < 0 { '-' } else { '+' };
    format!("{sign}{:04x}", offset.unsigned_abs())
}

fn quoted(text: impl Iterator<Item = char>) -> String {
    let mut quoted = String::from("\"");
    for c in text {
        match c {
            '"' | '\\' => quoted.extend(['\\', c]),
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            '\t' => quoted.push_str("\\t"),
            c if c.is_control() => quoted.extend(c.escape_unicode()),
            c => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}

impl Disassembly<'_, '_> {
    fn instruction(&self, f: &mut fmt::Formatter<'_>, instruction: &Instruction) -> fmt::Result {
        let info = instruction.opcode.info();
        f.write_str(info.mnemonic)?;
        let target = |offset: i32| {
            let target = self.pc.wrapping_add_signed(offset);
            format!("{target:04x} // {}", signed_hex(offset))
        };
        match instruction.operands {
            Operands::None => Ok(()),
            Operands::A { a } => write!(f, " v{a}"),
            Operands::AB { a, b } => write!(f, " v{a}, v{b}"),
            Operands::ABC { a, b, c } => write!(f, " v{a}, v{b}, v{c}"),
            Operands::Literal { a, value } => {
                let ty = match info.format {
                    Format::F51l => "long",
                    Format::F21h if instruction.opcode == Opcode::ConstWideHigh16 => "long",
                    _ => "int",
                };
                write!(f, " v{a}, #{ty} {value} // #")?;
                match info.format {
                    Format::F11n => write!(f, "{:x}", value & 0xff),
                    Format::F21s => write!(f, "{:x}", value & 0xffff),
                    Format::F21h if ty == "long" => write!(f, "{:x}", value >> 48 & 0xffff),
                    Format::F21h => write!(f, "{:x}", value >> 16 & 0xffff),
                    Format::F31i => write!(f, "{:08x}", value & 0xffff_ffff),
                    _ => write!(f, "{value:016x}"),
                }
            }
            Operands::BinaryLiteral { a, b, value } => {
                write!(f, " v{a}, v{b}, #int {value} // #")?;
                if info.format == Format::F22b {
                    write!(f, "{:02x}", value & 0xff)
                } else {
                    write!(f, "{:04x}", value & 0xffff)
                }
            }
            Operands::Branch { offset } => write!(f, " {}", target(offset)),
            Operands::BranchA { a, offset } => write!(f, " v{a}, {}", target(offset)),
            Operands::Payload { a, offset } => {
                let target = self.pc.wrapping_add_signed(offset);
                write!(f, " v{a}, {target:08x} // +{offset:08x}")
            }
            Operands::BranchAB { a, b, offset } => write!(f, " v{a}, v{b}, {}", target(offset)),
            Operands::IndexA { a, index } => {
                write!(f, " v{a}, ")?;
                self.reference(f, info.index, index, info.format)
            }
            Operands::IndexAB { a, b, index } => {
                write!(f, " v{a}, v{b}, ")?;
                self.reference(f, info.index, index, info.format)
            }
            Operands::Arguments { arguments, index } => {
                write_arguments(f, &arguments)?;
                self.reference(f, info.index, index, info.format)
            }
            Operands::Polymorphic {
                arguments,
                index,
                proto,
            } => {
                write_arguments(f, &arguments)?;
                let method = self.dex.method_signature(MethodIdx(index));
                let signature = self.dex.proto_signature(ProtoIdx(proto));
                let method = method.unwrap_or_else(|_| "<method?>".to_owned());
                let signature = signature.unwrap_or_else(|_| "<proto?>".to_owned());
                write!(
                    f,
                    "{method}, {signature} // method@{index:04x}, proto@{proto:04x}"
                )
            }
        }
    }

    /// Index di luar tabel tetap ditampilkan, karena disassembler dipakai untuk
    /// memeriksa kode yang rusak.
    fn reference(
        &self,
        f: &mut fmt::Formatter<'_>,
        kind: IndexKind,
        index: u32,
        format: Format,
    ) -> fmt::Result {
        let (table, text) = match kind {
            IndexKind::String => {
                let text = self.dex.string(StringIdx(index));
                ("string", text.map(|text| quoted(text.to_string().chars())))
            }
            IndexKind::Type => {
                let text = self.dex.type_descriptor(TypeIdx(index));
                ("type", text.map(|text| text.to_string()))
            }
            IndexKind::Field => ("field", self.dex.field_signature(FieldIdx(index))),
            IndexKind::Method | IndexKind::MethodAndProto => {
                ("method", self.dex.method_signature(MethodIdx(index)))
            }
            IndexKind::Proto => ("proto", self.dex.proto_signature(ProtoIdx(index))),
            IndexKind::CallSite => return write!(f, "call_site@{index:04x}"),
            IndexKind::MethodHandle => return write!(f, "method_handle@{index:04x}"),
            IndexKind::None => return Ok(()),
        };
        match text {
            Ok(text) => f.write_str(&text)?,
            Err(_) => write!(f, "<{table}?>")?,
        }
        let width = if format == Format::F31c { 8 } else { 4 };
        write!(f, " // {table}@{index:0width$x}")
    }
}

fn write_arguments(f: &mut fmt::Formatter<'_>, arguments: &Arguments) -> fmt::Result {
    f.write_str(" {")?;
    for (position, register) in arguments.iter().enumerate() {
        let separator = if position == 0 { "" } else { ", " };
        write!(f, "{separator}v{register}")?;
    }
    f.write_str("}, ")
}

impl<'a> DexFile<'a> {
    /// Bentuk teks dari item yang dimulai di `pc`.
    pub fn disassemble<'c>(&'c self, pc: u32, item: Item<'a>) -> Disassembly<'c, 'a> {
        Disassembly {
            dex: self,
            pc,
            item,
        }
    }

    /// Misalnya `(ILjava/lang/String;)V`.
    pub fn proto_signature(&self, index: ProtoIdx) -> Result<String> {
        let proto = self.proto(index)?;
        let mut text = String::from("(");
        for parameter in &proto.parameters {
            text.push_str(&self.type_descriptor(*parameter)?.to_string());
        }
        text.push(')');
        text.push_str(&self.type_descriptor(proto.return_type)?.to_string());
        Ok(text)
    }

    /// Misalnya `Ljava/lang/String;.length:()I`.
    pub fn method_signature(&self, index: MethodIdx) -> Result<String> {
        let method = self.method(index)?;
        Ok(format!(
            "{}.{}:{}",
            self.type_descriptor(method.class)?,
            self.string(method.name)?,
            self.proto_signature(method.proto)?
        ))
    }

    /// Misalnya `Ljava/lang/System;.out:Ljava/io/PrintStream;`.
    pub fn field_signature(&self, index: FieldIdx) -> Result<String> {
        let field = self.field(index)?;
        Ok(format!(
            "{}.{}:{}",
            self.type_descriptor(field.class)?,
            self.string(field.name)?,
            self.type_descriptor(field.ty)?
        ))
    }
}
