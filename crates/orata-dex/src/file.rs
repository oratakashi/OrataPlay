use crate::class::ClassData;
use crate::code::CodeItem;
use crate::container::{Header, Section, to_usize};
use crate::debug::DebugInfo;
use crate::error::{DexError, Result};
use crate::mutf8::DexString;
use crate::reader::Reader;
use crate::value::EncodedValue;

macro_rules! index {
    ($($(#[$doc:meta])* $name:ident),+ $(,)?) => {$(
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(pub u32);
    )+};
}

index! {
    /// Index ke tabel string.
    StringIdx,
    /// Index ke tabel tipe.
    TypeIdx,
    /// Index ke tabel prototipe method.
    ProtoIdx,
    /// Index ke tabel field.
    FieldIdx,
    /// Index ke tabel method.
    MethodIdx,
}

const NO_INDEX: u32 = u32::MAX;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtoId {
    pub shorty: StringIdx,
    pub return_type: TypeIdx,
    pub parameters: Vec<TypeIdx>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldId {
    pub class: TypeIdx,
    pub ty: TypeIdx,
    pub name: StringIdx,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MethodId {
    pub class: TypeIdx,
    pub proto: ProtoIdx,
    pub name: StringIdx,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassDef {
    pub class: TypeIdx,
    pub access_flags: u32,
    /// `None` hanya untuk `java.lang.Object`.
    pub superclass: Option<TypeIdx>,
    pub interfaces: Vec<TypeIdx>,
    pub source_file: Option<StringIdx>,
    pub(crate) annotations_off: u32,
    pub(crate) class_data_off: u32,
    pub(crate) static_values_off: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MethodHandleKind {
    StaticPut,
    StaticGet,
    InstancePut,
    InstanceGet,
    InvokeStatic,
    InvokeInstance,
    InvokeConstructor,
    InvokeDirect,
    InvokeInterface,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MethodHandle {
    Field(MethodHandleKind, FieldIdx),
    Method(MethodHandleKind, MethodIdx),
}

#[derive(Debug, Clone, PartialEq)]
pub struct CallSite {
    /// Index ke tabel method handle.
    pub bootstrap: u32,
    pub name: StringIdx,
    pub method_type: ProtoIdx,
    pub arguments: Vec<EncodedValue>,
}

/// Satu DEX yang strukturnya sudah divalidasi.
///
/// Semua accessor membaca langsung dari data asal. Untuk index yang berasal dari DEX
/// ini sendiri, accessor tidak pernah gagal setelah `DexContainer::parse` berhasil.
#[derive(Debug, Clone)]
pub struct DexFile<'a> {
    pub(crate) data: &'a [u8],
    header: Header,
    pub(crate) call_sites: Section,
    pub(crate) method_handles: Section,
}

impl<'a> DexFile<'a> {
    /// Section dari map (call site dan method handle) diisi saat validasi.
    pub(crate) fn new(data: &'a [u8], header: Header) -> Self {
        Self {
            data,
            header,
            call_sites: Section::default(),
            method_handles: Section::default(),
        }
    }

    pub fn header(&self) -> &Header {
        &self.header
    }

    pub fn string(&self, index: StringIdx) -> Result<DexString<'a>> {
        let offset = self
            .entry("string", self.header.string_ids, 4, index.0)?
            .u32()?;
        DexString::read(&mut self.item("string", offset, 1)?)
    }

    pub fn type_descriptor_idx(&self, index: TypeIdx) -> Result<StringIdx> {
        let string = self
            .entry("type", self.header.type_ids, 4, index.0)?
            .u32()?;
        self.string_idx(string)
    }

    pub fn type_descriptor(&self, index: TypeIdx) -> Result<DexString<'a>> {
        self.string(self.type_descriptor_idx(index)?)
    }

    pub fn proto(&self, index: ProtoIdx) -> Result<ProtoId> {
        let mut entry = self.entry("proto", self.header.proto_ids, 12, index.0)?;
        Ok(ProtoId {
            shorty: self.string_idx(entry.u32()?)?,
            return_type: self.type_idx(entry.u32()?)?,
            parameters: self.type_list(entry.u32()?)?,
        })
    }

    pub fn field(&self, index: FieldIdx) -> Result<FieldId> {
        let mut entry = self.entry("field", self.header.field_ids, 8, index.0)?;
        Ok(FieldId {
            class: self.type_idx(entry.u16()?.into())?,
            ty: self.type_idx(entry.u16()?.into())?,
            name: self.string_idx(entry.u32()?)?,
        })
    }

    pub fn method(&self, index: MethodIdx) -> Result<MethodId> {
        let mut entry = self.entry("method", self.header.method_ids, 8, index.0)?;
        Ok(MethodId {
            class: self.type_idx(entry.u16()?.into())?,
            proto: self.proto_idx(entry.u16()?.into())?,
            name: self.string_idx(entry.u32()?)?,
        })
    }

    pub fn class_def_count(&self) -> u32 {
        self.header.class_defs.size
    }

    pub fn class_def(&self, index: u32) -> Result<ClassDef> {
        let mut entry = self.entry("class_def", self.header.class_defs, 32, index)?;
        Ok(ClassDef {
            class: self.type_idx(entry.u32()?)?,
            access_flags: entry.u32()?,
            superclass: optional(entry.u32()?)
                .map(|index| self.type_idx(index))
                .transpose()?,
            interfaces: self.type_list(entry.u32()?)?,
            source_file: optional(entry.u32()?)
                .map(|index| self.string_idx(index))
                .transpose()?,
            annotations_off: entry.u32()?,
            class_data_off: entry.u32()?,
            static_values_off: entry.u32()?,
        })
    }

    pub fn class_defs(&self) -> impl Iterator<Item = Result<ClassDef>> + '_ {
        (0..self.class_def_count()).map(|index| self.class_def(index))
    }

    /// Field dan method milik kelas. Kosong untuk kelas tanpa anggota.
    pub fn class_data(&self, class: &ClassDef) -> Result<ClassData> {
        if class.class_data_off == 0 {
            return Ok(ClassData::default());
        }
        ClassData::read(self, class.class_data_off)
    }

    /// Nilai awal static field, sesuai urutan `ClassData::static_fields`.
    /// Field di luar panjang daftar ini bernilai nol atau `null`.
    pub fn static_values(&self, class: &ClassDef) -> Result<Vec<EncodedValue>> {
        if class.static_values_off == 0 {
            return Ok(Vec::new());
        }
        self.encoded_array(class.static_values_off)
    }

    pub(crate) fn encoded_array(&self, offset: u32) -> Result<Vec<EncodedValue>> {
        EncodedValue::read_array(self, &mut self.item("encoded_array", offset, 1)?, 0)
    }

    /// Kode pada offset dari [`crate::EncodedMethod::code_off`].
    pub fn code(&self, offset: u32) -> Result<CodeItem<'a>> {
        CodeItem::read(self, offset)
    }

    /// Memeriksa bahwa sebuah method aman dijalankan. Cukup sekali per method, sebelum
    /// eksekusi pertama. Rincian jaminannya ada di ADR 0005, lapis 2.
    pub fn verify_code(&self, code: &CodeItem<'a>) -> Result<()> {
        crate::verify::verify(self, code)
    }

    pub fn debug_info(&self, code: &CodeItem<'a>) -> Result<Option<DebugInfo>> {
        if code.debug_info_off == 0 {
            return Ok(None);
        }
        DebugInfo::read(self, code.debug_info_off).map(Some)
    }

    pub fn method_handle_count(&self) -> u32 {
        self.method_handles.size
    }

    pub fn method_handle(&self, index: u32) -> Result<MethodHandle> {
        use MethodHandleKind::*;
        let mut entry = self.entry("method_handle", self.method_handles, 8, index)?;
        let kind = entry.u16()?;
        let _reserved = entry.u16()?;
        let member = u32::from(entry.u16()?);
        let kind = match kind {
            0 => StaticPut,
            1 => StaticGet,
            2 => InstancePut,
            3 => InstanceGet,
            4 => InvokeStatic,
            5 => InvokeInstance,
            6 => InvokeConstructor,
            7 => InvokeDirect,
            8 => InvokeInterface,
            _ => {
                return Err(DexError::IndexOutOfRange {
                    kind: "method_handle_type",
                    index: kind.into(),
                    limit: 9,
                });
            }
        };
        Ok(match kind {
            StaticPut | StaticGet | InstancePut | InstanceGet => {
                MethodHandle::Field(kind, self.field_idx(member)?)
            }
            _ => MethodHandle::Method(kind, self.method_idx(member)?),
        })
    }

    pub fn call_site_count(&self) -> u32 {
        self.call_sites.size
    }

    pub fn call_site(&self, index: u32) -> Result<CallSite> {
        let offset = self.entry("call_site", self.call_sites, 4, index)?.u32()?;
        let mut values = self.encoded_array(offset)?.into_iter();
        match (values.next(), values.next(), values.next()) {
            (
                Some(EncodedValue::MethodHandle(bootstrap)),
                Some(EncodedValue::String(name)),
                Some(EncodedValue::MethodType(method_type)),
            ) => Ok(CallSite {
                bootstrap,
                name,
                method_type,
                arguments: values.collect(),
            }),
            _ => Err(DexError::Malformed {
                item: "call_site",
                offset,
                reason: "tiga nilai pertama harus method handle, nama, dan tipe method",
            }),
        }
    }

    /// Daftar tipe. Offset 0 berarti kosong.
    pub(crate) fn type_list(&self, offset: u32) -> Result<Vec<TypeIdx>> {
        if offset == 0 {
            return Ok(Vec::new());
        }
        let mut reader = self.item("type_list", offset, 4)?;
        let count = reader.u32()?;
        (0..count)
            .map(|_| self.type_idx(reader.u16()?.into()))
            .collect()
    }

    pub(crate) fn string_idx(&self, index: u32) -> Result<StringIdx> {
        check_index("string", index, self.header.string_ids.size).map(StringIdx)
    }

    pub(crate) fn type_idx(&self, index: u32) -> Result<TypeIdx> {
        check_index("type", index, self.header.type_ids.size).map(TypeIdx)
    }

    pub(crate) fn proto_idx(&self, index: u32) -> Result<ProtoIdx> {
        check_index("proto", index, self.header.proto_ids.size).map(ProtoIdx)
    }

    pub(crate) fn field_idx(&self, index: u32) -> Result<FieldIdx> {
        check_index("field", index, self.header.field_ids.size).map(FieldIdx)
    }

    pub(crate) fn method_idx(&self, index: u32) -> Result<MethodIdx> {
        check_index("method", index, self.header.method_ids.size).map(MethodIdx)
    }

    /// Pembaca di awal item pada bagian data.
    pub(crate) fn item(
        &self,
        kind: &'static str,
        offset: u32,
        alignment: u32,
    ) -> Result<Reader<'a>> {
        let position = to_usize(offset);
        let after_header = self
            .header
            .header_offset
            .saturating_add(self.header.header_size);
        // DEX kedua di container boleh menunjuk data milik DEX sebelumnya.
        let minimum = if self.header.version >= 41 {
            self.header.header_size
        } else {
            after_header
        };
        if offset < minimum || position >= self.data.len() || !offset.is_multiple_of(alignment) {
            return Err(DexError::BadOffset { kind, offset });
        }
        Ok(Reader::new(self.data, position))
    }

    fn entry(
        &self,
        kind: &'static str,
        section: Section,
        stride: u32,
        index: u32,
    ) -> Result<Reader<'a>> {
        check_index(kind, index, section.size)?;
        let position = index
            .checked_mul(stride)
            .and_then(|relative| relative.checked_add(section.offset))
            .ok_or(DexError::BadOffset {
                kind,
                offset: section.offset,
            })?;
        Ok(Reader::new(self.data, to_usize(position)))
    }
}

fn optional(index: u32) -> Option<u32> {
    (index != NO_INDEX).then_some(index)
}

pub(crate) fn check_index(kind: &'static str, index: u32, limit: u32) -> Result<u32> {
    if index < limit {
        Ok(index)
    } else {
        Err(DexError::IndexOutOfRange { kind, index, limit })
    }
}
