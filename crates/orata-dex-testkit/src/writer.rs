use std::collections::BTreeMap;

use crate::{Annotation, Class, Code, Dex, Ids, Method, Proto, Text, Value};

const DIRECT: u32 = crate::STATIC | crate::PRIVATE | crate::CONSTRUCTOR;

/// Membuat satu DEX dengan checksum yang benar.
pub fn build(dex: &Dex) -> Vec<u8> {
    build_container(std::slice::from_ref(dex))
}

/// Menggabungkan beberapa DEX versi 41 menjadi satu container.
pub fn build_container(dexes: &[Dex]) -> Vec<u8> {
    assert!(dexes.len() == 1 || dexes.iter().all(|dex| dex.version == 41));
    let mut out = Vec::new();
    for dex in dexes {
        write_dex(dex, &mut out);
    }
    let total = len(&out);
    let mut start = 0;
    while start < out.len() {
        if dexes[0].version >= 41 {
            put_u32(&mut out, start + 0x70, total);
        }
        start += read_u32(&out, start + 32) as usize;
    }
    fix_checksum(&mut out);
    out
}

/// Menghitung ulang checksum setiap DEX setelah isinya diubah. Header yang rusak
/// dibiarkan, supaya fungsi ini aman untuk data sembarang.
pub fn fix_checksum(data: &mut [u8]) {
    let mut start = 0;
    while data.len() - start >= 0x70 {
        let size = read_u32(data, start + 32) as usize;
        if size < 0x70 || size > data.len() - start {
            return;
        }
        let (mut a, mut b) = (1u64, 0u64);
        for byte in &data[start + 12..start + size] {
            a = (a + u64::from(*byte)) % 65521;
            b = (b + a) % 65521;
        }
        put_u32(data, start + 8, u32::try_from((b << 16) | a).unwrap());
        start += size;
    }
}

fn read_u32(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(data[at..at + 4].try_into().unwrap())
}

fn put_u32(data: &mut [u8], at: usize, value: u32) {
    data[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

fn len<T>(items: &[T]) -> u32 {
    u32::try_from(items.len()).unwrap()
}

fn uleb(out: &mut Vec<u8>, mut value: u32) {
    while value >= 0x80 {
        out.push((value & 0x7f) as u8 | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

fn sleb(out: &mut Vec<u8>, mut value: i32) {
    while !(-64..64).contains(&value) {
        out.push((value & 0x7f) as u8 | 0x80);
        value >>= 7;
    }
    out.push((value & 0x7f) as u8);
}

fn words(values: &[u32]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

fn halves(values: &[u16]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

/// Bagian data. Item dengan isi yang sama dipakai bersama, seperti yang dilakukan `d8`.
struct Data<'o> {
    out: &'o mut Vec<u8>,
    known: BTreeMap<(u16, Vec<u8>), u32>,
    /// Jenis item map, lalu offset pertama dan jumlahnya.
    sections: Vec<(u16, u32, u32)>,
}

impl Data<'_> {
    /// Semua item berjenis sama harus ditulis berurutan.
    fn add(&mut self, kind: u16, align: usize, bytes: Vec<u8>) -> u32 {
        if let Some(offset) = self.known.get(&(kind, bytes.clone())) {
            return *offset;
        }
        while !self.out.len().is_multiple_of(align) {
            self.out.push(0);
        }
        let offset = len(self.out);
        match self.sections.last_mut() {
            Some((last, _, count)) if *last == kind => *count += 1,
            _ => {
                assert!(self.sections.iter().all(|(seen, ..)| *seen != kind));
                self.sections.push((kind, offset, 1));
            }
        }
        self.out.extend_from_slice(&bytes);
        self.known.insert((kind, bytes), offset);
        offset
    }
}

fn write_dex(dex: &Dex, out: &mut Vec<u8>) {
    let collecting = Ids::collecting();
    visit(dex, &collecting);
    let ids = Ids {
        collecting: false,
        names: collecting.names,
    };
    let names = ids.names.borrow();
    let (strings, types, protos, fields, methods) = (
        names.strings.clone(),
        names.types.clone(),
        names.protos.clone(),
        names.fields.clone(),
        names.methods.clone(),
    );
    drop(names);

    let base = out.len();
    let header_size = if dex.version >= 41 { 0x78 } else { 0x70 };
    let mut tables = Vec::new();
    let mut position = base + header_size;
    for (kind, count, stride) in [
        (1u16, strings.len(), 4),
        (2, types.len(), 4),
        (3, protos.len(), 12),
        (4, fields.len(), 8),
        (5, methods.len(), 8),
        (6, dex.classes.len(), 32),
        (7, dex.call_sites.len(), 4),
        (8, dex.method_handles.len(), 8),
    ] {
        let offset = if count == 0 { 0 } else { position };
        tables.push((kind, offset, count));
        position += count * stride;
    }
    out.resize(position, 0);
    let data_start = position;

    let mut data = Data {
        out,
        known: BTreeMap::new(),
        sections: Vec::new(),
    };
    let text = |text: &Text| String::from_utf16(&text.0).unwrap();
    let names_of = |texts: &[Text]| texts.iter().map(text).collect::<Vec<_>>();

    // Item yang dirujuk ditulis lebih dulu daripada yang merujuk.
    let string_offsets: Vec<u32> = strings
        .iter()
        .map(|string| data.add(0x2002, 1, string_data(string)))
        .collect();
    let type_list = |data: &mut Data<'_>, types: &[String]| {
        if types.is_empty() {
            return 0;
        }
        let mut bytes = words(&[len(types)]);
        for ty in types {
            bytes.extend_from_slice(&half(ids.ty(ty)).to_le_bytes());
        }
        data.add(0x1001, 4, bytes)
    };
    let parameter_lists: Vec<u32> = protos
        .iter()
        .map(|(_, parameters)| type_list(&mut data, &names_of(parameters)))
        .collect();
    let interface_lists: Vec<u32> = dex
        .classes
        .iter()
        .map(|class| type_list(&mut data, &class.interfaces))
        .collect();
    let debug_infos: Vec<Vec<u32>> = per_method(dex, |_, method| match &method.code {
        Some(code) if !code.lines.is_empty() => {
            let parameters = len(&Proto::parse(&method.descriptor).parameters);
            data.add(0x2003, 1, debug_info(&code.lines, parameters))
        }
        _ => 0,
    });
    let codes: Vec<Vec<u32>> = per_method(dex, |(class, position), method| match &method.code {
        Some(code) => {
            let bytes = code_item(code, method, debug_infos[class][position], &ids);
            data.add(0x2001, 4, bytes)
        }
        None => 0,
    });
    let arrays: Vec<u32> = dex
        .classes
        .iter()
        .map(|class| match static_values(class, &ids) {
            values if values.is_empty() => 0,
            values => data.add(0x2005, 1, encoded_array(&values, &ids)),
        })
        .collect();
    let call_sites: Vec<u32> = dex
        .call_sites
        .iter()
        .map(|site| {
            let mut values = vec![
                Value::MethodHandle(site.bootstrap),
                Value::String(site.name.clone()),
                Value::MethodType(site.method_type.clone()),
            ];
            values.extend_from_slice(&site.arguments);
            data.add(0x2005, 1, encoded_array(&values, &ids))
        })
        .collect();
    let directories = write_annotations(dex, &mut data, &ids);
    let class_data: Vec<u32> = dex
        .classes
        .iter()
        .zip(&codes)
        .map(|(class, codes)| {
            if class.fields.is_empty() && class.methods.is_empty() {
                return 0;
            }
            data.add(0x2000, 1, class_data_item(class, codes, &ids))
        })
        .collect();
    let map_offset = write_map(&mut data, base, &tables);
    while !data.out.len().is_multiple_of(4) {
        data.out.push(0);
    }

    let mut fill = |position: usize, bytes: Vec<u8>| {
        out[position..position + bytes.len()].copy_from_slice(&bytes);
    };
    let table = |kind: u16| tables[usize::from(kind) - 1].1;
    fill(table(1), words(&string_offsets));
    for (row, ty) in types.iter().enumerate() {
        fill(table(2) + row * 4, words(&[ids.string(&text(ty))]));
    }
    for (row, (return_type, parameters)) in protos.iter().enumerate() {
        let proto = Proto {
            parameters: names_of(parameters),
            return_type: text(return_type),
        };
        let entry = [
            ids.string(&proto.shorty()),
            ids.ty(&proto.return_type),
            parameter_lists[row],
        ];
        fill(table(3) + row * 12, words(&entry));
    }
    for (row, (class, name, ty)) in fields.iter().enumerate() {
        let mut entry = halves(&[half(ids.ty(&text(class))), half(ids.ty(&text(ty)))]);
        entry.extend(words(&[ids.string(&text(name))]));
        fill(table(4) + row * 8, entry);
    }
    for (row, (class, name, proto)) in methods.iter().enumerate() {
        let proto = protos.range(..proto.clone()).count();
        let proto = u16::try_from(proto).unwrap();
        let mut entry = halves(&[half(ids.ty(&text(class))), proto]);
        entry.extend(words(&[ids.string(&text(name))]));
        fill(table(5) + row * 8, entry);
    }
    for (row, class) in dex.classes.iter().enumerate() {
        let entry = [
            ids.ty(&class.name),
            class.access_flags,
            class.superclass.as_ref().map_or(u32::MAX, |ty| ids.ty(ty)),
            interface_lists[row],
            class
                .source_file
                .as_ref()
                .map_or(u32::MAX, |s| ids.string(s)),
            directories[row],
            class_data[row],
            arrays[row],
        ];
        fill(table(6) + row * 32, words(&entry));
    }
    fill(table(7), words(&call_sites));
    for (row, (kind, member)) in dex.method_handles.iter().enumerate() {
        let index = half(handle_member(*kind, member, &ids));
        fill(table(8) + row * 8, halves(&[*kind, 0, index, 0]));
    }

    let mut header = format!("dex\n{:03}\0", dex.version).into_bytes();
    header.resize(32, 0);
    let as_u32 = |value: usize| u32::try_from(value).unwrap();
    let size = as_u32(out.len() - base);
    header.extend(words(&[
        size,
        as_u32(header_size),
        0x1234_5678,
        0,
        0,
        map_offset,
    ]));
    for (_, offset, count) in &tables[..6] {
        header.extend(words(&[as_u32(*count), as_u32(*offset)]));
    }
    header.extend(words(&[as_u32(out.len() - data_start), as_u32(data_start)]));
    if dex.version >= 41 {
        header.extend(words(&[0, as_u32(base)]));
    }
    assert_eq!(header.len(), header_size);
    out[base..base + header_size].copy_from_slice(&header);
}

fn half(index: u32) -> u16 {
    u16::try_from(index).unwrap()
}

/// Menyentuh semua nama di `dex` supaya masuk ke tabel.
fn visit(dex: &Dex, ids: &Ids) {
    for (kind, member) in &dex.method_handles {
        handle_member(*kind, member, ids);
    }
    for site in &dex.call_sites {
        ids.string(&site.name);
        ids.proto(&site.method_type);
        encoded_array(&site.arguments, ids);
    }
    for class in &dex.classes {
        ids.ty(&class.name);
        for ty in class.superclass.iter().chain(&class.interfaces) {
            ids.ty(ty);
        }
        if let Some(source) = &class.source_file {
            ids.string(source);
        }
        let mut annotations: Vec<&Annotation> = class.annotations.iter().collect();
        for field in &class.fields {
            ids.field(&class.name, &field.name, &field.ty);
            if let Some(value) = &field.value {
                encoded_value(&mut Vec::new(), value, ids);
            }
        }
        for method in &class.methods {
            ids.method(&class.name, &method.name, &method.descriptor);
            annotations.extend(&method.annotations);
            annotations.extend(method.parameter_annotations.iter().flatten());
            if let Some(code) = &method.code {
                (code.emit)(ids);
                for (ty, _) in code.tries.iter().flat_map(|(_, _, typed, _)| typed) {
                    ids.ty(ty);
                }
            }
        }
        for annotation in annotations {
            encoded_annotation(&mut Vec::new(), annotation, ids);
        }
    }
}

fn handle_member(kind: u16, (class, name, ty): &crate::Member, ids: &Ids) -> u32 {
    if kind < 4 {
        ids.field(class, name, ty)
    } else {
        ids.method(class, name, ty)
    }
}

fn per_method(dex: &Dex, mut write: impl FnMut((usize, usize), &Method) -> u32) -> Vec<Vec<u32>> {
    dex.classes
        .iter()
        .enumerate()
        .map(|(class, definition)| {
            let methods = definition.methods.iter().enumerate();
            methods
                .map(|(i, method)| write((class, i), method))
                .collect()
        })
        .collect()
}

fn string_data(Text(units): &Text) -> Vec<u8> {
    let mut bytes = Vec::new();
    uleb(&mut bytes, len(units));
    for unit in units {
        let low = |shift: u32| 0x80 | (unit >> shift & 0x3f) as u8;
        match unit {
            0x01..=0x7f => bytes.push(*unit as u8),
            0 | 0x80..=0x7ff => bytes.extend([0xc0 | (unit >> 6) as u8, low(0)]),
            _ => bytes.extend([0xe0 | (unit >> 12) as u8, low(6), low(0)]),
        }
    }
    bytes.push(0);
    bytes
}

fn debug_info(lines: &[(u32, u32)], parameters: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    uleb(&mut bytes, 1);
    uleb(&mut bytes, parameters);
    bytes.extend((0..parameters).map(|_| 0));
    let (mut address, mut line) = (0, 1);
    for (next_address, next_line) in lines {
        bytes.push(1);
        uleb(&mut bytes, next_address - address);
        bytes.push(2);
        sleb(&mut bytes, next_line.wrapping_sub(line).cast_signed());
        // Opcode khusus yang tidak menggeser alamat maupun baris.
        bytes.push(0x0e);
        (address, line) = (*next_address, *next_line);
    }
    bytes.push(0);
    bytes
}

fn code_item(code: &Code, method: &Method, debug_info: u32, ids: &Ids) -> Vec<u8> {
    let instructions = (code.emit)(ids);
    let this = u16::from(method.access_flags & crate::STATIC == 0);
    let ins = Proto::parse(&method.descriptor).words() + this;
    let tries = half(len(&code.tries));
    let mut bytes = halves(&[code.registers, ins, code.outs, tries]);
    bytes.extend(words(&[debug_info, len(&instructions)]));
    bytes.extend(halves(&instructions));
    if code.tries.is_empty() {
        return bytes;
    }
    if !instructions.len().is_multiple_of(2) {
        bytes.extend([0, 0]);
    }
    let mut handlers = Vec::new();
    uleb(&mut handlers, len(&code.tries));
    for (start, end, typed, catch_all) in &code.tries {
        bytes.extend(words(&[*start]));
        bytes.extend(halves(&[half(end - start), half(len(&handlers))]));
        let count = len(typed).cast_signed();
        sleb(
            &mut handlers,
            if catch_all.is_some() { -count } else { count },
        );
        for (ty, address) in typed {
            uleb(&mut handlers, ids.ty(ty));
            uleb(&mut handlers, *address);
        }
        if let Some(address) = catch_all {
            uleb(&mut handlers, *address);
        }
    }
    bytes.extend(handlers);
    bytes
}

/// Anggota diurutkan menurut index, sesuai syarat `class_data_item`.
fn class_data_item(class: &Class, codes: &[u32], ids: &Ids) -> Vec<u8> {
    let mut fields: [Vec<(u32, u32)>; 2] = Default::default();
    for field in &class.fields {
        let index = ids.field(&class.name, &field.name, &field.ty);
        let group = usize::from(field.access_flags & crate::STATIC == 0);
        fields[group].push((index, field.access_flags));
    }
    let mut methods: [Vec<(u32, u32, u32)>; 2] = Default::default();
    for (method, code) in class.methods.iter().zip(codes) {
        let index = ids.method(&class.name, &method.name, &method.descriptor);
        let group = usize::from(method.access_flags & DIRECT == 0);
        methods[group].push((index, method.access_flags, *code));
    }
    let mut bytes = Vec::new();
    for count in [
        len(&fields[0]),
        len(&fields[1]),
        len(&methods[0]),
        len(&methods[1]),
    ] {
        uleb(&mut bytes, count);
    }
    for group in &mut fields {
        group.sort_unstable();
        let mut previous = 0;
        for (index, flags) in group {
            uleb(&mut bytes, *index - previous);
            uleb(&mut bytes, *flags);
            previous = *index;
        }
    }
    for group in &mut methods {
        group.sort_unstable();
        let mut previous = 0;
        for (index, flags, code) in group {
            uleb(&mut bytes, *index - previous);
            uleb(&mut bytes, *flags);
            uleb(&mut bytes, *code);
            previous = *index;
        }
    }
    bytes
}

/// Nilai awal static field sesuai urutan index, dipotong setelah nilai terakhir.
fn static_values(class: &Class, ids: &Ids) -> Vec<Value> {
    let mut fields: Vec<_> = class
        .fields
        .iter()
        .filter(|field| field.access_flags & crate::STATIC != 0)
        .map(|field| (ids.field(&class.name, &field.name, &field.ty), field))
        .collect();
    fields.sort_by_key(|(index, _)| *index);
    let used = fields.iter().rposition(|(_, field)| field.value.is_some());
    fields.truncate(used.map_or(0, |last| last + 1));
    fields
        .into_iter()
        .map(|(_, field)| {
            field.value.clone().unwrap_or(match field.ty.as_str() {
                "Z" => Value::Boolean(false),
                "B" => Value::Byte(0),
                "S" => Value::Short(0),
                "C" => Value::Char(0),
                "I" => Value::Int(0),
                "J" => Value::Long(0),
                "F" => Value::Float(0.0),
                "D" => Value::Double(0.0),
                _ => Value::Null,
            })
        })
        .collect()
}

fn encoded_array(values: &[Value], ids: &Ids) -> Vec<u8> {
    let mut bytes = Vec::new();
    uleb(&mut bytes, len(values));
    for value in values {
        encoded_value(&mut bytes, value, ids);
    }
    bytes
}

fn encoded_value(out: &mut Vec<u8>, value: &Value, ids: &Ids) {
    /// Membuang byte tinggi yang bisa dipulihkan dari tandanya.
    fn signed(out: &mut Vec<u8>, kind: u8, value: i64) {
        let bytes = value.to_le_bytes();
        let size = (1..8)
            .find(|size| {
                let unused = 64 - size * 8;
                value << unused >> unused == value
            })
            .unwrap_or(8);
        out.push((size as u8 - 1) << 5 | kind);
        out.extend_from_slice(&bytes[..size]);
    }
    fn unsigned(out: &mut Vec<u8>, kind: u8, value: u32) {
        let size = (4 - value.leading_zeros() as usize / 8).max(1);
        out.push((size as u8 - 1) << 5 | kind);
        out.extend_from_slice(&value.to_le_bytes()[..size]);
    }
    /// Membuang byte rendah yang nol.
    fn right(out: &mut Vec<u8>, kind: u8, bytes: &[u8]) {
        let skip = bytes.iter().take_while(|byte| **byte == 0).count();
        let kept = &bytes[skip.min(bytes.len() - 1)..];
        out.push((kept.len() as u8 - 1) << 5 | kind);
        out.extend_from_slice(kept);
    }
    match value {
        Value::Byte(value) => signed(out, 0x00, (*value).into()),
        Value::Short(value) => signed(out, 0x02, (*value).into()),
        Value::Char(value) => unsigned(out, 0x03, (*value).into()),
        Value::Int(value) => signed(out, 0x04, (*value).into()),
        Value::Long(value) => signed(out, 0x06, *value),
        Value::Float(value) => right(out, 0x10, &value.to_le_bytes()),
        Value::Double(value) => right(out, 0x11, &value.to_le_bytes()),
        Value::MethodType(descriptor) => unsigned(out, 0x15, ids.proto(descriptor)),
        Value::MethodHandle(index) => unsigned(out, 0x16, *index),
        Value::String(text) => unsigned(out, 0x17, ids.string(text)),
        Value::Type(descriptor) => unsigned(out, 0x18, ids.ty(descriptor)),
        Value::Array(values) => {
            out.push(0x1c);
            out.extend(encoded_array(values, ids));
        }
        Value::Annotation(annotation) => {
            out.push(0x1d);
            encoded_annotation(out, annotation, ids);
        }
        Value::Null => out.push(0x1e),
        Value::Boolean(value) => out.push(u8::from(*value) << 5 | 0x1f),
    }
}

fn encoded_annotation(out: &mut Vec<u8>, annotation: &Annotation, ids: &Ids) {
    uleb(out, ids.ty(&annotation.ty));
    let mut elements: Vec<_> = annotation
        .elements
        .iter()
        .map(|(name, value)| (ids.string(name), value))
        .collect();
    elements.sort_by_key(|(name, _)| *name);
    uleb(out, len(&elements));
    for (name, value) in elements {
        uleb(out, name);
        encoded_value(out, value, ids);
    }
}

/// Offset direktori annotation per kelas.
fn write_annotations(dex: &Dex, data: &mut Data<'_>, ids: &Ids) -> Vec<u32> {
    let mut items = |annotations: &[Annotation]| {
        let mut sorted: Vec<&Annotation> = annotations.iter().collect();
        sorted.sort_by_key(|annotation| ids.ty(&annotation.ty));
        let offsets = sorted.into_iter().map(|annotation| {
            let mut bytes = vec![annotation.visibility];
            encoded_annotation(&mut bytes, annotation, ids);
            data.add(0x2004, 1, bytes)
        });
        offsets.collect::<Vec<_>>()
    };
    // Tiap jenis item harus berurutan, jadi ditulis bertahap.
    type Annotated = (Vec<u32>, Vec<(u32, Vec<u32>, Vec<Vec<u32>>)>);
    let classes: Vec<Annotated> = dex
        .classes
        .iter()
        .map(|class| {
            let own = items(&class.annotations);
            let mut methods: Vec<_> = class
                .methods
                .iter()
                .map(|method| {
                    let index = ids.method(&class.name, &method.name, &method.descriptor);
                    let parameters = method.parameter_annotations.iter();
                    let parameters = parameters.map(|list| items(list)).collect();
                    (index, items(&method.annotations), parameters)
                })
                .collect();
            methods.sort_by_key(|(index, ..)| *index);
            (own, methods)
        })
        .collect();

    fn list(data: &mut Data<'_>, kind: u16, offsets: &[u32]) -> u32 {
        if offsets.is_empty() {
            return 0;
        }
        let mut bytes = words(&[len(offsets)]);
        bytes.extend(words(offsets));
        data.add(kind, 4, bytes)
    }
    type Sets = (u32, Vec<(u32, u32, Vec<u32>)>);
    let sets: Vec<Sets> = classes
        .iter()
        .map(|(own, methods)| {
            let own = list(data, 0x1003, own);
            let methods = methods
                .iter()
                .map(|(index, own, parameters)| {
                    let own = list(data, 0x1003, own);
                    let parameters = parameters.iter().map(|set| list(data, 0x1003, set));
                    (*index, own, parameters.collect())
                })
                .collect();
            (own, methods)
        })
        .collect();
    let references: Vec<Vec<(u32, u32, u32)>> = sets
        .iter()
        .map(|(_, methods)| {
            let methods = methods
                .iter()
                .map(|(index, own, parameters)| (*index, *own, list(data, 0x1002, parameters)));
            methods.collect()
        })
        .collect();
    sets.iter()
        .zip(references)
        .map(|((own, _), methods)| {
            let annotated: Vec<u32> = methods
                .iter()
                .filter(|(_, own, _)| *own != 0)
                .flat_map(|(index, own, _)| [*index, *own])
                .collect();
            let parameters: Vec<u32> = methods
                .iter()
                .filter(|(.., parameters)| *parameters != 0)
                .flat_map(|(index, _, parameters)| [*index, *parameters])
                .collect();
            if *own == 0 && annotated.is_empty() && parameters.is_empty() {
                return 0;
            }
            let header = [*own, 0, len(&annotated) / 2, len(&parameters) / 2];
            data.add(
                0x2006,
                4,
                words(&[&header, &annotated[..], &parameters[..]].concat()),
            )
        })
        .collect()
}

fn write_map(data: &mut Data<'_>, base: usize, tables: &[(u16, usize, usize)]) -> u32 {
    while !data.out.len().is_multiple_of(4) {
        data.out.push(0);
    }
    let map_offset = len(data.out);
    let mut entries = vec![(0u16, u32::try_from(base).unwrap(), 1)];
    for (kind, offset, count) in tables.iter().filter(|(.., count)| *count != 0) {
        let offset = u32::try_from(*offset).unwrap();
        entries.push((*kind, offset, u32::try_from(*count).unwrap()));
    }
    entries.append(&mut data.sections);
    entries.push((0x1000, map_offset, 1));
    let mut bytes = words(&[len(&entries)]);
    for (kind, offset, count) in entries {
        bytes.extend(halves(&[kind, 0]));
        bytes.extend(words(&[count, offset]));
    }
    data.out.extend(bytes);
    map_offset
}
