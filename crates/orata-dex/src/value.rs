use crate::error::{DexError, Result};
use crate::file::{
    ClassDef, DexFile, FieldIdx, MethodIdx, ProtoIdx, StringIdx, TypeIdx, check_index,
};
use crate::reader::Reader;

/// Batas array dan annotation bersarang, supaya input jahat tidak menghabiskan stack.
const MAX_DEPTH: u32 = 64;

#[derive(Debug, Clone, PartialEq)]
pub enum EncodedValue {
    Byte(i8),
    Short(i16),
    Char(u16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    MethodType(ProtoIdx),
    /// Index ke tabel method handle.
    MethodHandle(u32),
    String(StringIdx),
    Type(TypeIdx),
    Field(FieldIdx),
    Method(MethodIdx),
    Enum(FieldIdx),
    Array(Vec<EncodedValue>),
    Annotation(EncodedAnnotation),
    Null,
    Boolean(bool),
}

#[derive(Debug, Clone, PartialEq)]
pub struct EncodedAnnotation {
    pub ty: TypeIdx,
    /// Terurut menurut index nama.
    pub elements: Vec<(StringIdx, EncodedValue)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    Build,
    Runtime,
    System,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Annotation {
    pub visibility: Visibility,
    pub value: EncodedAnnotation,
}

/// Annotation milik satu field atau method.
#[derive(Debug, Clone, PartialEq)]
pub struct MemberAnnotations<I, A> {
    pub member: I,
    pub annotations: A,
}

/// Semua annotation sebuah kelas.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AnnotationsDirectory {
    pub class: Vec<Annotation>,
    pub fields: Vec<MemberAnnotations<FieldIdx, Vec<Annotation>>>,
    pub methods: Vec<MemberAnnotations<MethodIdx, Vec<Annotation>>>,
    /// Satu daftar per parameter.
    pub parameters: Vec<MemberAnnotations<MethodIdx, Vec<Vec<Annotation>>>>,
}

/// Direktori annotation sebelum set-nya dibaca. Nilainya offset.
#[derive(Debug, Default)]
pub(crate) struct RawDirectory {
    pub(crate) class_set: u32,
    pub(crate) fields: Vec<(FieldIdx, u32)>,
    pub(crate) methods: Vec<(MethodIdx, u32)>,
    pub(crate) parameters: Vec<(MethodIdx, u32)>,
}

impl EncodedValue {
    pub(crate) fn read_array(
        dex: &DexFile<'_>,
        reader: &mut Reader<'_>,
        depth: u32,
    ) -> Result<Vec<Self>> {
        let count = reader.uleb128()?;
        (0..count).map(|_| Self::read(dex, reader, depth)).collect()
    }

    fn read(dex: &DexFile<'_>, reader: &mut Reader<'_>, depth: u32) -> Result<Self> {
        let offset = u32::try_from(reader.pos()).unwrap_or(u32::MAX);
        let malformed = |reason| DexError::Malformed {
            item: "encoded_value",
            offset,
            reason,
        };
        let header = reader.u8()?;
        let (argument, kind) = (header >> 5, header & 0x1f);
        let largest_argument = match kind {
            0x00 | 0x1c | 0x1d | 0x1e => 0,
            0x02 | 0x03 | 0x1f => 1,
            0x06 | 0x11 => 7,
            0x04 | 0x10 | 0x15..=0x1b => 3,
            _ => return Err(malformed("jenis nilai tidak dikenal")),
        };
        if argument > largest_argument {
            return Err(malformed("ukuran nilai tidak cocok dengan jenisnya"));
        }
        let nested = || {
            depth
                .checked_add(1)
                .filter(|depth| *depth <= MAX_DEPTH)
                .ok_or(malformed("bersarang terlalu dalam"))
        };
        match kind {
            0x1c => return Ok(Self::Array(Self::read_array(dex, reader, nested()?)?)),
            0x1d => {
                let annotation = EncodedAnnotation::read(dex, reader, nested()?)?;
                return Ok(Self::Annotation(annotation));
            }
            0x1e => return Ok(Self::Null),
            0x1f => return Ok(Self::Boolean(argument == 1)),
            _ => {}
        }

        let bytes = reader.bytes(usize::from(argument).saturating_add(1))?;
        let signed = || i64::from_le_bytes(widen(bytes, sign_fill(bytes)));
        let index = || u32::from_le_bytes(widen(bytes, 0));
        // `largest_argument` menjamin setiap konversi menyempit di bawah selalu muat.
        let too_wide = |_| malformed("nilai terlalu besar");
        Ok(match kind {
            0x00 => Self::Byte(i8::try_from(signed()).map_err(too_wide)?),
            0x02 => Self::Short(i16::try_from(signed()).map_err(too_wide)?),
            0x03 => Self::Char(u16::from_le_bytes(widen(bytes, 0))),
            0x04 => Self::Int(i32::try_from(signed()).map_err(too_wide)?),
            0x06 => Self::Long(signed()),
            0x10 => Self::Float(f32::from_le_bytes(widen_right(bytes))),
            0x11 => Self::Double(f64::from_le_bytes(widen_right(bytes))),
            0x15 => Self::MethodType(dex.proto_idx(index())?),
            0x16 => Self::MethodHandle(check_index(
                "method_handle",
                index(),
                dex.method_handles.size,
            )?),
            0x17 => Self::String(dex.string_idx(index())?),
            0x18 => Self::Type(dex.type_idx(index())?),
            0x19 => Self::Field(dex.field_idx(index())?),
            0x1a => Self::Method(dex.method_idx(index())?),
            _ => Self::Enum(dex.field_idx(index())?),
        })
    }
}

/// Mengisi byte tinggi yang tidak ditulis dengan `fill`.
fn widen<const N: usize>(bytes: &[u8], fill: u8) -> [u8; N] {
    let mut wide = [fill; N];
    for (target, byte) in wide.iter_mut().zip(bytes) {
        *target = *byte;
    }
    wide
}

/// Untuk float: byte yang tidak ditulis adalah byte rendah, bernilai nol.
fn widen_right<const N: usize>(bytes: &[u8]) -> [u8; N] {
    let mut wide = [0; N];
    for (target, byte) in wide.iter_mut().rev().zip(bytes.iter().rev()) {
        *target = *byte;
    }
    wide
}

fn sign_fill(bytes: &[u8]) -> u8 {
    match bytes.last() {
        Some(last) if last & 0x80 != 0 => 0xff,
        _ => 0,
    }
}

impl EncodedAnnotation {
    fn read(dex: &DexFile<'_>, reader: &mut Reader<'_>, depth: u32) -> Result<Self> {
        let ty = dex.type_idx(reader.uleb128()?)?;
        let count = reader.uleb128()?;
        let mut elements: Vec<(StringIdx, EncodedValue)> = Vec::new();
        for position in 0..count {
            let name = dex.string_idx(reader.uleb128()?)?;
            if elements
                .last()
                .is_some_and(|(previous, _)| *previous >= name)
            {
                return Err(DexError::NotSorted {
                    kind: "annotation_element",
                    index: position,
                });
            }
            elements.push((name, EncodedValue::read(dex, reader, depth)?));
        }
        Ok(Self { ty, elements })
    }
}

impl DexFile<'_> {
    pub fn annotations(&self, class: &ClassDef) -> Result<AnnotationsDirectory> {
        let raw = self.raw_annotations(class.annotations_off)?;
        fn members<I, A>(
            raw: Vec<(I, u32)>,
            read: impl Fn(u32) -> Result<A>,
        ) -> Result<Vec<MemberAnnotations<I, A>>> {
            raw.into_iter()
                .map(|(member, offset)| {
                    Ok(MemberAnnotations {
                        member,
                        annotations: read(offset)?,
                    })
                })
                .collect()
        }
        let set = |offset| -> Result<Vec<Annotation>> {
            self.annotation_set(offset)?
                .into_iter()
                .map(|offset| self.annotation(offset).map(|(annotation, _)| annotation))
                .collect()
        };
        let set_list = |offset| {
            self.offset_list("annotation_set_ref_list", offset)?
                .into_iter()
                .map(set)
                .collect()
        };
        Ok(AnnotationsDirectory {
            class: set(raw.class_set)?,
            fields: members(raw.fields, set)?,
            methods: members(raw.methods, set)?,
            parameters: members(raw.parameters, set_list)?,
        })
    }

    pub(crate) fn raw_annotations(&self, offset: u32) -> Result<RawDirectory> {
        if offset == 0 {
            return Ok(RawDirectory::default());
        }
        let mut reader = self.item("annotations_directory", offset, 4)?;
        let class_set = reader.u32()?;
        let fields = reader.u32()?;
        let methods = reader.u32()?;
        let parameters = reader.u32()?;

        fn members<I: Copy + Ord>(
            reader: &mut Reader<'_>,
            count: u32,
            check: impl Fn(u32) -> Result<I>,
        ) -> Result<Vec<(I, u32)>> {
            let mut members: Vec<(I, u32)> = Vec::new();
            for position in 0..count {
                let member = check(reader.u32()?)?;
                if members.last().is_some_and(|(last, _)| *last >= member) {
                    return Err(DexError::NotSorted {
                        kind: "annotated_member",
                        index: position,
                    });
                }
                members.push((member, reader.u32()?));
            }
            Ok(members)
        }
        Ok(RawDirectory {
            class_set,
            fields: members(&mut reader, fields, |index| self.field_idx(index))?,
            methods: members(&mut reader, methods, |index| self.method_idx(index))?,
            parameters: members(&mut reader, parameters, |index| self.method_idx(index))?,
        })
    }

    pub(crate) fn annotation_set(&self, offset: u32) -> Result<Vec<u32>> {
        self.offset_list("annotation_set", offset)
    }

    /// Daftar offset berawalan jumlah. Offset 0 berarti daftar kosong.
    pub(crate) fn offset_list(&self, kind: &'static str, offset: u32) -> Result<Vec<u32>> {
        if offset == 0 {
            return Ok(Vec::new());
        }
        let mut reader = self.item(kind, offset, 4)?;
        let count = reader.u32()?;
        (0..count).map(|_| reader.u32()).collect()
    }

    /// Annotation beserta posisi byte sesudahnya.
    pub(crate) fn annotation(&self, offset: u32) -> Result<(Annotation, usize)> {
        let mut reader = self.item("annotation", offset, 1)?;
        let visibility = match reader.u8()? {
            0 => Visibility::Build,
            1 => Visibility::Runtime,
            2 => Visibility::System,
            _ => {
                return Err(DexError::Malformed {
                    item: "annotation",
                    offset,
                    reason: "visibility tidak dikenal",
                });
            }
        };
        let value = EncodedAnnotation::read(self, &mut reader, 0)?;
        Ok((Annotation { visibility, value }, reader.pos()))
    }
}
