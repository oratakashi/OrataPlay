//! Validasi struktur DEX, lapis 1 di ADR 0005.

use std::cmp::Ordering;

use crate::class::{ClassData, EncodedMethod, access};
use crate::container::{Header, Section, to_usize};
use crate::error::{DexError, Result};
use crate::file::{ClassDef, DexFile, FieldIdx, MethodIdx, ProtoIdx, StringIdx, TypeIdx};
use crate::mutf8::DexString;
use crate::names::{TypeKind, is_member_name};
use crate::value::EncodedValue;

/// Jumlah byte yang boleh diperiksa untuk satu file.
///
/// File wajar memeriksa setiap byte sekitar satu kali. File jahat bisa menunjuk item
/// besar yang sama dari ribuan tempat, sehingga waktunya kuadratik. Batas ini membuat
/// waktu validasi, dan biaya accessor sesudahnya, selalu sebanding dengan ukuran file.
pub(crate) struct Budget {
    left: usize,
}

impl Budget {
    pub(crate) fn for_size(size: usize) -> Self {
        const FACTOR: usize = 64;
        // Kelonggaran untuk file kecil yang berbagi beberapa item.
        const BASE: usize = 1 << 20;
        Self {
            left: size.saturating_mul(FACTOR).saturating_add(BASE),
        }
    }

    fn charge(&mut self, bytes: usize) -> Result<()> {
        self.left = self.left.checked_sub(bytes).ok_or(DexError::TooComplex)?;
        Ok(())
    }

    fn charge_list(&mut self, count: usize, stride: usize) -> Result<()> {
        self.charge(count.saturating_mul(stride).saturating_add(4))
    }

    fn charge_range(&mut self, start: u32, end: usize) -> Result<()> {
        self.charge(end.saturating_sub(to_usize(start)))
    }
}

pub(crate) fn validate<'a>(mut dex: DexFile<'a>, budget: &mut Budget) -> Result<DexFile<'a>> {
    check_id_sections(&dex)?;
    read_map(&mut dex, budget)?;

    let strings = check_strings(&dex, budget)?;
    let types = check_types(&dex, &strings)?;
    let mut validator = Validator {
        member_names: vec![None; strings.len()],
        proto_words: Vec::new(),
        dex: &dex,
        strings,
        types,
        budget,
    };
    validator.check_protos()?;
    validator.check_fields()?;
    validator.check_methods()?;
    validator.check_method_handles_and_call_sites()?;
    validator.check_classes()?;
    Ok(dex)
}

fn not_sorted(kind: &'static str, index: u32) -> DexError {
    DexError::NotSorted { kind, index }
}

fn malformed(item: &'static str, offset: u32, reason: &'static str) -> DexError {
    DexError::Malformed {
        item,
        offset,
        reason,
    }
}

fn check_section(
    dex: &DexFile<'_>,
    kind: &'static str,
    section: Section,
    stride: u32,
) -> Result<()> {
    let Section { offset, size } = section;
    let bad = DexError::BadOffset { kind, offset };
    if size == 0 {
        return if offset == 0 { Ok(()) } else { Err(bad) };
    }
    let header = dex.header();
    let first = header.header_offset.saturating_add(header.header_size);
    let end = size
        .checked_mul(stride)
        .and_then(|bytes| bytes.checked_add(offset));
    match end {
        Some(end)
            if offset >= first && offset.is_multiple_of(4) && to_usize(end) <= dex.data.len() =>
        {
            Ok(())
        }
        _ => Err(bad),
    }
}

fn check_id_sections(dex: &DexFile<'_>) -> Result<()> {
    let header = dex.header();
    for (field, section) in [
        ("type_ids_size", header.type_ids),
        ("proto_ids_size", header.proto_ids),
    ] {
        // Index tipe dan proto hanya 16 bit, dan 0xffff berarti tidak ada.
        if section.size > 0xffff {
            return Err(DexError::BadHeader {
                field,
                value: section.size,
            });
        }
    }
    check_section(dex, "string_ids", header.string_ids, 4)?;
    check_section(dex, "type_ids", header.type_ids, 4)?;
    check_section(dex, "proto_ids", header.proto_ids, 12)?;
    check_section(dex, "field_ids", header.field_ids, 8)?;
    check_section(dex, "method_ids", header.method_ids, 8)?;
    check_section(dex, "class_defs", header.class_defs, 32)
}

/// Tabel yang letaknya sudah ditentukan header, menurut jenis item di map.
fn header_section(header: &Header, kind: u16) -> Option<Section> {
    Some(match kind {
        0x0000 => Section {
            offset: header.header_offset,
            size: 1,
        },
        0x0001 => header.string_ids,
        0x0002 => header.type_ids,
        0x0003 => header.proto_ids,
        0x0004 => header.field_ids,
        0x0005 => header.method_ids,
        0x0006 => header.class_defs,
        0x1000 => Section {
            offset: header.map_offset,
            size: 1,
        },
        _ => return None,
    })
}

/// Memeriksa map, dan mengambil letak tabel yang tidak tercantum di header.
///
/// Item di bagian data divalidasi lewat referensinya, bukan lewat map. Data
/// `hiddenapi` tidak dibaca.
fn read_map(dex: &mut DexFile<'_>, budget: &mut Budget) -> Result<()> {
    let header = dex.header().clone();
    let map_offset = header.map_offset;
    let bad = |reason| malformed("map", map_offset, reason);
    let mut reader = dex.item("map", map_offset, 4)?;
    let count = reader.u32()?;
    let mut seen = Vec::new();
    let mut previous = None;
    for _ in 0..count {
        let kind = reader.u16()?;
        let _unused = reader.u16()?;
        let section = Section {
            size: reader.u32()?,
            offset: reader.u32()?,
        };
        if previous.is_some_and(|previous| previous >= section.offset) {
            return Err(bad("item tidak terurut menurut offset"));
        }
        previous = Some(section.offset);
        if to_usize(section.offset) >= dex.data.len() {
            return Err(bad("item di luar data"));
        }
        // Paling banyak 21 jenis dikenal, jadi pencarian linear ini tetap murah.
        if seen.contains(&kind) {
            return Err(bad("jenis item muncul dua kali"));
        }
        seen.push(kind);

        if let Some(expected) = header_section(&header, kind) {
            if section != expected {
                return Err(bad("tidak cocok dengan header"));
            }
            continue;
        }
        let aligned = section.offset.is_multiple_of(4);
        match kind {
            0x0007 => {
                check_section(dex, "call_site_ids", section, 4)?;
                dex.call_sites = section;
            }
            0x0008 => {
                check_section(dex, "method_handles", section, 8)?;
                dex.method_handles = section;
            }
            0x1001..=0x1003 | 0x2001 | 0x2006 | 0xf000 if !aligned => {
                return Err(bad("item tidak selaras"));
            }
            0x1001..=0x1003 | 0x2000..=0x2006 | 0xf000 => {}
            _ => return Err(bad("jenis item tidak dikenal")),
        }
    }
    for kind in [0, 1, 2, 3, 4, 5, 6, 0x1000] {
        let present = header_section(&header, kind).is_some_and(|section| section.size != 0);
        if present && !seen.contains(&kind) {
            return Err(bad("ada tabel yang tidak tercantum"));
        }
    }
    budget.charge_range(map_offset, reader.pos())
}

fn check_strings<'a>(dex: &DexFile<'a>, budget: &mut Budget) -> Result<Vec<DexString<'a>>> {
    let mut strings: Vec<DexString<'a>> = Vec::new();
    for index in 0..dex.header().string_ids.size {
        let string = dex.string(StringIdx(index))?;
        budget.charge_list(string.as_bytes().len(), 1)?;
        if strings
            .last()
            .is_some_and(|previous| previous.compare(&string) != Ordering::Less)
        {
            return Err(not_sorted("string", index));
        }
        strings.push(string);
    }
    Ok(strings)
}

fn check_types(dex: &DexFile<'_>, strings: &[DexString<'_>]) -> Result<Vec<TypeKind>> {
    let mut types = Vec::new();
    let mut previous = None;
    for index in 0..dex.header().type_ids.size {
        let descriptor = dex.type_descriptor_idx(TypeIdx(index))?;
        // Terurut naik berarti setiap string diperiksa paling banyak sekali.
        if previous.is_some_and(|previous| previous >= descriptor) {
            return Err(not_sorted("type", index));
        }
        previous = Some(descriptor);
        let kind = strings
            .get(to_usize(descriptor.0))
            .and_then(TypeKind::of)
            .ok_or(malformed("type", index, "descriptor tidak valid"))?;
        types.push(kind);
    }
    Ok(types)
}

struct Validator<'v, 'a> {
    dex: &'v DexFile<'a>,
    budget: &'v mut Budget,
    strings: Vec<DexString<'a>>,
    types: Vec<TypeKind>,
    /// Hasil pemeriksaan nama per string, karena satu nama dipakai banyak anggota.
    member_names: Vec<Option<bool>>,
    /// Jumlah register argumen per proto, tanpa `this`.
    proto_words: Vec<u32>,
}

impl<'a> Validator<'_, 'a> {
    fn string(&self, index: StringIdx) -> Result<DexString<'a>> {
        self.strings
            .get(to_usize(index.0))
            .copied()
            .ok_or(DexError::IndexOutOfRange {
                kind: "string",
                index: index.0,
                limit: self.dex.header().string_ids.size,
            })
    }

    fn kind(&self, index: TypeIdx) -> Result<TypeKind> {
        self.types
            .get(to_usize(index.0))
            .copied()
            .ok_or(DexError::IndexOutOfRange {
                kind: "type",
                index: index.0,
                limit: self.dex.header().type_ids.size,
            })
    }

    fn descriptor(&self, index: TypeIdx) -> Result<DexString<'a>> {
        self.string(self.dex.type_descriptor_idx(index)?)
    }

    fn is_member_name(&mut self, index: StringIdx) -> Result<bool> {
        let name = self.string(index)?;
        let cached = self.member_names.get_mut(to_usize(index.0));
        Ok(match cached {
            Some(slot) => *slot.get_or_insert_with(|| is_member_name(&name)),
            None => false,
        })
    }

    fn check_protos(&mut self) -> Result<()> {
        let mut previous: Option<(TypeIdx, Vec<TypeIdx>)> = None;
        for index in 0..self.dex.header().proto_ids.size {
            let proto = self.dex.proto(ProtoIdx(index))?;
            self.budget.charge_list(proto.parameters.len(), 2)?;

            let mut expected = vec![self.kind(proto.return_type)?.shorty()];
            let mut words = 0u32;
            for parameter in &proto.parameters {
                let kind = self.kind(*parameter)?;
                if kind == TypeKind::Void {
                    return Err(malformed("proto", index, "parameter bertipe void"));
                }
                expected.push(kind.shorty());
                words = words.saturating_add(kind.words());
            }
            if self.string(proto.shorty)?.as_bytes() != expected {
                return Err(malformed(
                    "proto",
                    index,
                    "shorty tidak cocok dengan tipenya",
                ));
            }
            self.proto_words.push(words);

            let key = (proto.return_type, proto.parameters);
            if previous.is_some_and(|previous| previous >= key) {
                return Err(not_sorted("proto", index));
            }
            previous = Some(key);
        }
        Ok(())
    }

    fn check_fields(&mut self) -> Result<()> {
        let mut previous = None;
        for index in 0..self.dex.header().field_ids.size {
            let field = self.dex.field(FieldIdx(index))?;
            if self.kind(field.class)? != TypeKind::Class {
                return Err(malformed("field", index, "pemiliknya bukan kelas"));
            }
            if self.kind(field.ty)? == TypeKind::Void {
                return Err(malformed("field", index, "bertipe void"));
            }
            if !self.is_member_name(field.name)? {
                return Err(malformed("field", index, "nama tidak valid"));
            }
            let key = (field.class, field.name, field.ty);
            if previous.is_some_and(|previous| previous >= key) {
                return Err(not_sorted("field", index));
            }
            previous = Some(key);
        }
        Ok(())
    }

    fn check_methods(&mut self) -> Result<()> {
        let mut previous = None;
        for index in 0..self.dex.header().method_ids.size {
            let method = self.dex.method(MethodIdx(index))?;
            // Array diizinkan karena `clone()` dipanggil lewat tipe array.
            if !matches!(self.kind(method.class)?, TypeKind::Class | TypeKind::Array) {
                return Err(malformed(
                    "method",
                    index,
                    "pemiliknya bukan tipe referensi",
                ));
            }
            let special = matches!(
                self.string(method.name)?.as_bytes(),
                b"<init>" | b"<clinit>"
            );
            if !special && !self.is_member_name(method.name)? {
                return Err(malformed("method", index, "nama tidak valid"));
            }
            let key = (method.class, method.name, method.proto);
            if previous.is_some_and(|previous| previous >= key) {
                return Err(not_sorted("method", index));
            }
            previous = Some(key);
        }
        Ok(())
    }

    fn check_method_handles_and_call_sites(&mut self) -> Result<()> {
        for index in 0..self.dex.method_handle_count() {
            self.dex.method_handle(index)?;
        }
        for index in 0..self.dex.call_site_count() {
            let call_site = self.dex.call_site(index)?;
            let cost = call_site.arguments.iter().fold(8, value_cost);
            self.budget.charge(cost)?;
        }
        Ok(())
    }

    fn check_classes(&mut self) -> Result<()> {
        // Posisi definisi per tipe, untuk duplikat dan urutan superclass.
        let mut defined = vec![None; self.types.len()];
        for index in 0..self.dex.class_def_count() {
            let class = self.dex.class_def(index)?;
            if self.kind(class.class)? != TypeKind::Class {
                return Err(malformed("class_def", index, "bukan tipe kelas"));
            }
            if let Some(slot) = defined.get_mut(to_usize(class.class.0))
                && slot.replace(index).is_some()
            {
                return Err(malformed(
                    "class_def",
                    index,
                    "kelas didefinisikan dua kali",
                ));
            }
        }
        for index in 0..self.dex.class_def_count() {
            let class = self.dex.class_def(index)?;
            self.check_supertypes(index, &class, &defined)?;
            let data = self.check_class_data(&class)?;
            self.check_static_values(&class, &data)?;
            self.check_annotations(&class)?;
        }
        Ok(())
    }

    fn check_supertypes(
        &mut self,
        index: u32,
        class: &ClassDef,
        defined: &[Option<u32>],
    ) -> Result<()> {
        self.budget.charge_list(class.interfaces.len(), 2)?;
        let mut interfaces = class.interfaces.clone();
        interfaces.sort_unstable();
        interfaces.dedup();
        if interfaces.len() != class.interfaces.len() {
            return Err(malformed("class_def", index, "interface disebut dua kali"));
        }
        // Sejak versi 037 supertype di file yang sama harus didefinisikan lebih dulu.
        // Ini sekaligus menolak hierarki yang melingkar. Versi lama hanya dicek
        // terhadap dirinya sendiri, sisanya ditangani class linker.
        let ordered = self.dex.header().version >= 37;
        for supertype in class.superclass.iter().chain(&class.interfaces) {
            if self.kind(*supertype)? != TypeKind::Class {
                return Err(malformed("class_def", index, "supertype bukan kelas"));
            }
            let definition = defined.get(to_usize(supertype.0)).copied().flatten();
            let too_late = definition.is_some_and(|position| ordered && position >= index);
            if too_late || *supertype == class.class {
                return Err(malformed(
                    "class_def",
                    index,
                    "supertype didefinisikan belakangan",
                ));
            }
        }
        Ok(())
    }

    fn check_class_data(&mut self, class: &ClassDef) -> Result<ClassData> {
        let data = self.dex.class_data(class)?;
        let bad = |reason| malformed("class_data", class.class_data_off, reason);
        let fields = data
            .static_fields
            .len()
            .saturating_add(data.instance_fields.len());
        let methods = data
            .direct_methods
            .len()
            .saturating_add(data.virtual_methods.len());
        self.budget.charge_list(fields, 2)?;
        self.budget.charge_list(methods, 3)?;

        for (fields, is_static) in [(&data.static_fields, true), (&data.instance_fields, false)] {
            for field in fields {
                if self.dex.field(field.field)?.class != class.class {
                    return Err(bad("field milik kelas lain"));
                }
                if (field.access_flags & access::STATIC != 0) != is_static {
                    return Err(bad("field static dan instance tertukar"));
                }
            }
        }

        const DIRECT: u32 = access::STATIC | access::PRIVATE | access::CONSTRUCTOR;
        for (methods, is_direct) in [(&data.direct_methods, true), (&data.virtual_methods, false)] {
            for method in methods {
                if (method.access_flags & DIRECT != 0) != is_direct {
                    return Err(bad("method direct dan virtual tertukar"));
                }
                self.check_method_definition(class, method)?;
            }
        }
        Ok(data)
    }

    fn check_method_definition(&mut self, class: &ClassDef, method: &EncodedMethod) -> Result<()> {
        let bad = |reason| malformed("encoded_method", method.method.0, reason);
        let id = self.dex.method(method.method)?;
        if id.class != class.class {
            return Err(bad("method milik kelas lain"));
        }
        let flag = |flag| method.access_flags & flag != 0;
        let is_static = flag(access::STATIC);
        let valid = match self.string(id.name)?.as_bytes() {
            b"<init>" => flag(access::CONSTRUCTOR) && !is_static,
            b"<clinit>" => is_static,
            _ => !flag(access::CONSTRUCTOR),
        };
        if !valid {
            return Err(bad("flag tidak cocok dengan nama konstruktor"));
        }

        let Some(offset) = method.code_off else {
            return if flag(access::ABSTRACT | access::NATIVE) {
                Ok(())
            } else {
                Err(bad("tidak punya kode"))
            };
        };
        if flag(access::ABSTRACT | access::NATIVE) {
            return Err(bad("abstract atau native, tetapi punya kode"));
        }
        let code = self.dex.code(offset)?;
        self.budget.charge_range(offset, code.end)?;
        let words = self
            .proto_words
            .get(to_usize(id.proto.0))
            .copied()
            .unwrap_or_default()
            .saturating_add(u32::from(!is_static));
        if u32::from(code.ins_size) != words {
            return Err(bad("ins_size tidak cocok dengan prototipe"));
        }
        if let Some(debug) = self.dex.debug_info(&code)? {
            self.budget.charge_range(code.debug_info_off, debug.end)?;
        }
        Ok(())
    }

    fn check_static_values(&mut self, class: &ClassDef, data: &ClassData) -> Result<()> {
        let values = self.dex.static_values(class)?;
        self.budget.charge(values.iter().fold(4, value_cost))?;
        let bad = |reason| malformed("static_values", class.static_values_off, reason);
        if values.len() > data.static_fields.len() {
            return Err(bad("lebih banyak dari jumlah static field"));
        }
        for (value, field) in values.iter().zip(&data.static_fields) {
            let descriptor = self.descriptor(self.dex.field(field.field)?.ty)?;
            let matches = matches!(
                (value, descriptor.as_bytes()),
                (EncodedValue::Boolean(_), b"Z")
                    | (EncodedValue::Byte(_), b"B")
                    | (EncodedValue::Short(_), b"S")
                    | (EncodedValue::Char(_), b"C")
                    | (EncodedValue::Int(_), b"I")
                    | (EncodedValue::Long(_), b"J")
                    | (EncodedValue::Float(_), b"F")
                    | (EncodedValue::Double(_), b"D")
                    | (EncodedValue::Null, [b'L' | b'[', ..])
                    | (EncodedValue::String(_), b"Ljava/lang/String;")
                    | (EncodedValue::Type(_), b"Ljava/lang/Class;")
                    | (
                        EncodedValue::MethodType(_),
                        b"Ljava/lang/invoke/MethodType;"
                    )
                    | (
                        EncodedValue::MethodHandle(_),
                        b"Ljava/lang/invoke/MethodHandle;"
                    )
            );
            if !matches {
                return Err(bad("nilai tidak cocok dengan tipe field"));
            }
        }
        Ok(())
    }

    fn check_annotations(&mut self, class: &ClassDef) -> Result<()> {
        let directory = self.dex.raw_annotations(class.annotations_off)?;
        for count in [
            directory.fields.len(),
            directory.methods.len(),
            directory.parameters.len(),
        ] {
            self.budget.charge_list(count, 8)?;
        }
        let bad = || {
            malformed(
                "annotations_directory",
                class.annotations_off,
                "anggota milik kelas lain",
            )
        };
        self.check_annotation_set(directory.class_set)?;
        for (field, set) in directory.fields {
            if self.dex.field(field)?.class != class.class {
                return Err(bad());
            }
            self.check_annotation_set(set)?;
        }
        for (method, set) in directory.methods {
            if self.dex.method(method)?.class != class.class {
                return Err(bad());
            }
            self.check_annotation_set(set)?;
        }
        for (method, list) in directory.parameters {
            if self.dex.method(method)?.class != class.class {
                return Err(bad());
            }
            let sets = self.dex.offset_list("annotation_set_ref_list", list)?;
            self.budget.charge_list(sets.len(), 4)?;
            for set in sets {
                self.check_annotation_set(set)?;
            }
        }
        Ok(())
    }

    fn check_annotation_set(&mut self, offset: u32) -> Result<()> {
        let annotations = self.dex.annotation_set(offset)?;
        self.budget.charge_list(annotations.len(), 4)?;
        let mut previous = None;
        for annotation_offset in annotations {
            let (annotation, end) = self.dex.annotation(annotation_offset)?;
            self.budget.charge_range(annotation_offset, end)?;
            let ty = annotation.value.ty;
            if self.kind(ty)? != TypeKind::Class {
                return Err(malformed(
                    "annotation",
                    annotation_offset,
                    "tipenya bukan kelas",
                ));
            }
            if previous.is_some_and(|previous| previous >= ty) {
                return Err(malformed(
                    "annotation_set",
                    offset,
                    "tidak terurut menurut tipe",
                ));
            }
            previous = Some(ty);
        }
        Ok(())
    }
}

/// Perkiraan jumlah byte sebuah nilai. Kedalamannya sudah dibatasi saat dibaca.
fn value_cost(total: usize, value: &EncodedValue) -> usize {
    let total = total.saturating_add(1);
    match value {
        EncodedValue::Array(values) => values.iter().fold(total, value_cost),
        EncodedValue::Annotation(annotation) => annotation
            .elements
            .iter()
            .fold(total, |total, (_, value)| value_cost(total, value)),
        EncodedValue::Long(_) | EncodedValue::Double(_) => total.saturating_add(8),
        _ => total.saturating_add(4),
    }
}
