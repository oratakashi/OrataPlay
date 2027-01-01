use crate::error::{DexError, Result};
use crate::file::{DexFile, FieldIdx, MethodIdx};

/// Access flag yang dipakai saat validasi.
pub mod access {
    pub const PRIVATE: u32 = 0x2;
    pub const STATIC: u32 = 0x8;
    pub const NATIVE: u32 = 0x100;
    pub const ABSTRACT: u32 = 0x400;
    pub const CONSTRUCTOR: u32 = 0x1_0000;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncodedField {
    pub field: FieldIdx,
    pub access_flags: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncodedMethod {
    pub method: MethodIdx,
    pub access_flags: u32,
    /// Offset untuk `DexFile::code`. `None` untuk method abstract dan native.
    pub code_off: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ClassData {
    pub static_fields: Vec<EncodedField>,
    pub instance_fields: Vec<EncodedField>,
    /// Method static, private, dan konstruktor.
    pub direct_methods: Vec<EncodedMethod>,
    pub virtual_methods: Vec<EncodedMethod>,
}

impl ClassData {
    pub(crate) fn read(dex: &DexFile<'_>, offset: u32) -> Result<Self> {
        let mut reader = dex.item("class_data", offset, 1)?;
        let sizes = [
            reader.uleb128()?,
            reader.uleb128()?,
            reader.uleb128()?,
            reader.uleb128()?,
        ];
        let [
            static_fields,
            instance_fields,
            direct_methods,
            virtual_methods,
        ] = sizes;

        let mut fields = |count| -> Result<Vec<EncodedField>> {
            let mut previous = None;
            (0..count)
                .map(|_| {
                    let index = next_index(&mut previous, reader.uleb128()?, offset)?;
                    Ok(EncodedField {
                        field: dex.field_idx(index)?,
                        access_flags: reader.uleb128()?,
                    })
                })
                .collect()
        };
        let static_fields = fields(static_fields)?;
        let instance_fields = fields(instance_fields)?;

        let mut methods = |count| -> Result<Vec<EncodedMethod>> {
            let mut previous = None;
            (0..count)
                .map(|_| {
                    let index = next_index(&mut previous, reader.uleb128()?, offset)?;
                    Ok(EncodedMethod {
                        method: dex.method_idx(index)?,
                        access_flags: reader.uleb128()?,
                        code_off: Some(reader.uleb128()?).filter(|offset| *offset != 0),
                    })
                })
                .collect()
        };
        Ok(Self {
            static_fields,
            instance_fields,
            direct_methods: methods(direct_methods)?,
            virtual_methods: methods(virtual_methods)?,
        })
    }
}

/// Index disimpan sebagai selisih dari index sebelumnya dan harus selalu naik.
fn next_index(previous: &mut Option<u32>, difference: u32, offset: u32) -> Result<u32> {
    let index = match *previous {
        None => Some(difference),
        Some(_) if difference == 0 => None,
        Some(previous) => previous.checked_add(difference),
    }
    .ok_or(DexError::Malformed {
        item: "class_data",
        offset,
        reason: "index anggota tidak naik",
    })?;
    *previous = Some(index);
    Ok(index)
}
