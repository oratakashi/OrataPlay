//! Binary XML hasil `aapt2` (`AndroidManifest.xml`, layout, dan sebagainya).
//!
//! `Display` mengikuti keluaran `aapt2 dump xmltree`, kecuali dimensi dan pecahan negatif:
//! `aapt2` mencetaknya tak bertanda, sedangkan Android membacanya bertanda.

use std::fmt;
use std::sync::Arc;

use crate::{Error, Result, SHORT, slice, u16_at, u32_at};

/// Kedalaman elemen dan namespace, supaya pohonnya aman dijelajahi dengan rekursi.
const MAX_DEPTH: usize = 128;
/// Indeks string "tidak ada".
pub const NO_STRING: u32 = u32::MAX;
const STRING_VALUE: u8 = 0x03;

const STRING_POOL: u16 = 0x0001;
const DOCUMENT: u16 = 0x0003;
const START_NAMESPACE: u16 = 0x0100;
const END_NAMESPACE: u16 = 0x0101;
const START_ELEMENT: u16 = 0x0102;
const END_ELEMENT: u16 = 0x0103;
const TEXT: u16 = 0x0104;
const RESOURCE_MAP: u16 = 0x0180;

/// Nilai bertipe, sama dengan `Res_value`.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Reference(u32),
    Attribute(u32),
    String(Arc<str>),
    Float(f32),
    /// Nilai dan satuannya.
    Dimension(f32, u8),
    /// 0.5 berarti 50%; satuan 1 berarti terhadap induk (`%p`).
    Fraction(f32, u8),
    Int(i32),
    Hex(u32),
    Bool(bool),
    Color(u32),
    /// Tipe yang tidak dikenal.
    Other(u8, u32),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Attribute {
    pub namespace: Option<Arc<str>>,
    pub name: Arc<str>,
    /// ID resource atribut, kalau ada.
    pub resource_id: Option<u32>,
    /// Teks aslinya, kalau disimpan.
    pub raw: Option<Arc<str>>,
    pub value: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Element {
    pub name: Arc<str>,
    pub line: u32,
    pub attributes: Vec<Attribute>,
    pub children: Vec<Node>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    Namespace {
        prefix: Arc<str>,
        uri: Arc<str>,
        line: u32,
        children: Vec<Node>,
    },
    Element(Element),
    Text(Arc<str>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    pub nodes: Vec<Node>,
}

/// Atribut apa adanya; semua `u32` selain `data` adalah indeks string.
#[derive(Debug, Clone, Copy)]
pub struct RawAttribute {
    pub namespace: u32,
    pub name: u32,
    pub raw: u32,
    pub kind: u8,
    pub data: u32,
}

#[derive(Debug, Clone)]
pub struct Tag {
    pub namespace: u32,
    pub name: u32,
    pub attributes: Vec<RawAttribute>,
    /// Posisi atribut `id`, `class`, dan `style` ditambah satu; 0 kalau tidak ada.
    pub id: u16,
    pub class: u16,
    pub style: u16,
}

#[derive(Debug, Clone)]
pub enum Kind {
    StartNamespace { prefix: u32, uri: u32 },
    EndNamespace,
    Start(Tag),
    End { namespace: u32, name: u32 },
    Text(u32),
}

#[derive(Debug, Clone)]
pub struct Event {
    pub line: u32,
    pub kind: Kind,
}

/// Binary XML sebagai deret event. Indeks string yang bukan [`NO_STRING`] sudah diperiksa,
/// dan pembuka selalu berpasangan dengan penutup.
#[derive(Debug, Clone, Default)]
pub struct Block {
    pub strings: Vec<Arc<str>>,
    /// ID resource untuk nama atribut, menurut indeks string.
    ids: Vec<u32>,
    pub events: Vec<Event>,
}

impl Block {
    pub fn parse(data: &[u8]) -> Result<Self> {
        if u16_at(data, 0)? != DOCUMENT {
            return Err(Error("bukan binary XML"));
        }
        let end = (u32_at(data, 4)? as usize).min(data.len());
        let mut at = usize::from(u16_at(data, 2)?);
        let mut block = Self::default();
        // Jenis yang belum ditutup.
        let mut open = Vec::new();
        while at < end {
            let kind = u16_at(data, at)?;
            let header = usize::from(u16_at(data, at + 2)?);
            let size = u32_at(data, at + 4)? as usize;
            if size < header.max(8) {
                return Err(Error("ukuran chunk rusak"));
            }
            let chunk = slice(data, at, size)?;
            at += size;
            let count = block.strings.len();
            let required = |at: usize| -> Result<u32> {
                let index = u32_at(chunk, at)?;
                match (index as usize) < count {
                    true => Ok(index),
                    false => Err(Error("indeks string di luar pool")),
                }
            };
            let optional = |at: usize| match u32_at(chunk, at)? {
                NO_STRING => Ok(NO_STRING),
                _ => required(at),
            };
            let event = match kind {
                STRING_POOL => {
                    // Indeks yang sudah diperiksa menunjuk pool ini.
                    if !block.events.is_empty() {
                        return Err(Error("pool string terlambat"));
                    }
                    block.strings = string_pool(chunk)?;
                    continue;
                }
                RESOURCE_MAP => {
                    block.ids = (header..size - 3)
                        .step_by(4)
                        .map(|at| u32_at(chunk, at))
                        .collect::<Result<_>>()?;
                    continue;
                }
                START_NAMESPACE | START_ELEMENT if open.len() >= MAX_DEPTH => {
                    return Err(Error("XML terlalu dalam"));
                }
                START_NAMESPACE => {
                    open.push(END_NAMESPACE);
                    Kind::StartNamespace {
                        prefix: required(header)?,
                        uri: required(header + 4)?,
                    }
                }
                START_ELEMENT => {
                    open.push(END_ELEMENT);
                    let start = header + usize::from(u16_at(chunk, header + 8)?);
                    let stride = usize::from(u16_at(chunk, header + 10)?);
                    let attributes = usize::from(u16_at(chunk, header + 12)?);
                    if stride < 20 && attributes > 0 {
                        return Err(Error("ukuran atribut rusak"));
                    }
                    let attributes = (0..attributes)
                        .map(|index| {
                            let at = start + index * stride;
                            let attribute = RawAttribute {
                                namespace: optional(at)?,
                                name: required(at + 4)?,
                                raw: optional(at + 8)?,
                                kind: slice(chunk, at + 15, 1)?[0],
                                data: u32_at(chunk, at + 16)?,
                            };
                            if attribute.kind == STRING_VALUE && attribute.data as usize >= count {
                                return Err(Error("indeks string di luar pool"));
                            }
                            Ok(attribute)
                        })
                        .collect::<Result<_>>()?;
                    Kind::Start(Tag {
                        namespace: optional(header)?,
                        name: required(header + 4)?,
                        attributes,
                        id: u16_at(chunk, header + 14)?,
                        class: u16_at(chunk, header + 16)?,
                        style: u16_at(chunk, header + 18)?,
                    })
                }
                END_NAMESPACE | END_ELEMENT => {
                    if open.pop() != Some(kind) {
                        return Err(Error("penutup tidak cocok"));
                    }
                    match kind {
                        END_NAMESPACE => Kind::EndNamespace,
                        _ => Kind::End {
                            namespace: optional(header)?,
                            name: required(header + 4)?,
                        },
                    }
                }
                TEXT => Kind::Text(required(header)?),
                _ => continue,
            };
            block.events.push(Event {
                line: u32_at(chunk, 8)?,
                kind: event,
            });
        }
        if !open.is_empty() {
            return Err(Error("XML terpotong"));
        }
        Ok(block)
    }

    /// `None` untuk [`NO_STRING`].
    pub fn string(&self, index: u32) -> Option<&Arc<str>> {
        self.strings.get(index as usize)
    }

    /// ID resource atribut bernama `name`.
    pub fn resource_id(&self, name: u32) -> Option<u32> {
        self.ids.get(name as usize).copied().filter(|&id| id != 0)
    }
}

impl Document {
    pub fn parse(data: &[u8]) -> Result<Self> {
        let block = Block::parse(data)?;
        // Indeks sudah diperiksa `Block::parse`.
        let text = |index: u32| block.string(index).cloned().unwrap_or_default();
        let optional = |index: u32| block.string(index).cloned();
        let mut open: Vec<Node> = Vec::new();
        let mut nodes = Vec::new();
        for event in &block.events {
            let line = event.line;
            match &event.kind {
                Kind::StartNamespace { prefix, uri } => open.push(Node::Namespace {
                    prefix: text(*prefix),
                    uri: text(*uri),
                    line,
                    children: Vec::new(),
                }),
                Kind::Start(tag) => {
                    let attributes = tag.attributes.iter().map(|attribute| {
                        let string =
                            |index| optional(index).ok_or(Error("indeks string di luar pool"));
                        Ok(Attribute {
                            namespace: optional(attribute.namespace),
                            name: text(attribute.name),
                            resource_id: block.resource_id(attribute.name),
                            raw: optional(attribute.raw),
                            value: typed(attribute.kind, attribute.data, string)?,
                        })
                    });
                    open.push(Node::Element(Element {
                        name: text(tag.name),
                        line,
                        attributes: attributes.collect::<Result<_>>()?,
                        children: Vec::new(),
                    }));
                }
                Kind::EndNamespace | Kind::End { .. } => {
                    if let Some(node) = open.pop() {
                        children(&mut open, &mut nodes).push(node);
                    }
                }
                Kind::Text(index) => {
                    let node = Node::Text(text(*index));
                    children(&mut open, &mut nodes).push(node);
                }
            }
        }
        Ok(Self { nodes })
    }

    /// Elemen akar.
    pub fn root(&self) -> Option<&Element> {
        let mut nodes = &self.nodes;
        loop {
            match nodes.first()? {
                Node::Element(element) => return Some(element),
                Node::Namespace { children, .. } => nodes = children,
                Node::Text(_) => return None,
            }
        }
    }
}

fn children<'a>(open: &'a mut [Node], top: &'a mut Vec<Node>) -> &'a mut Vec<Node> {
    match open.last_mut() {
        Some(Node::Namespace { children, .. }) => children,
        Some(Node::Element(element)) => &mut element.children,
        Some(Node::Text(_)) | None => top,
    }
}

pub(crate) fn typed(
    data_type: u8,
    data: u32,
    string: impl Fn(u32) -> Result<Arc<str>>,
) -> Result<Value> {
    Ok(match data_type {
        0x00 => Value::Null,
        // 0x07 dan 0x08: referensi yang package ID-nya diisi saat dimuat.
        0x01 | 0x07 => Value::Reference(data),
        0x02 | 0x08 => Value::Attribute(data),
        0x03 => Value::String(string(data)?),
        0x04 => Value::Float(f32::from_bits(data)),
        0x05 => Value::Dimension(complex(data), (data & 0xf) as u8),
        0x06 => Value::Fraction(complex(data), (data & 0xf) as u8),
        0x10 => Value::Int(data as i32),
        0x11 => Value::Hex(data),
        0x12 => Value::Bool(data != 0),
        0x1c..=0x1f => Value::Color(data),
        _ => Value::Other(data_type, data),
    })
}

/// `TypedValue.complexToFloat`: mantissa 24 bit bertanda dengan empat letak koma.
fn complex(data: u32) -> f32 {
    let mantissa = (data & 0xffff_ff00) as i32 as f32;
    let shift = [8, 15, 23, 31][(data >> 4 & 3) as usize];
    mantissa / (1u64 << shift) as f32
}

/// Pool string. Isinya baru dibaca saat diminta, dan byte-nya dipinjam dari pemanggil.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Pool {
    pub(crate) count: usize,
    utf8: bool,
    start: usize,
    header: usize,
}

impl Pool {
    pub(crate) fn parse(chunk: &[u8]) -> Result<Self> {
        let pool = Self {
            count: u32_at(chunk, 8)? as usize,
            utf8: u32_at(chunk, 16)? & 0x100 != 0,
            start: u32_at(chunk, 20)? as usize,
            header: usize::from(u16_at(chunk, 2)?),
        };
        // Tiap string butuh offset empat byte, jadi `count` dibatasi ukuran chunk.
        if pool.count > chunk.len() / 4 {
            return Err(Error("jumlah string melebihi pool"));
        }
        Ok(pool)
    }

    /// `chunk` harus yang dipakai [`Pool::parse`].
    pub(crate) fn get(&self, chunk: &[u8], index: usize) -> Result<Arc<str>> {
        if index >= self.count {
            return Err(Error("indeks string di luar pool"));
        }
        let offset = u32_at(chunk, self.header + index * 4)? as usize;
        let at = self.start.checked_add(offset).ok_or(SHORT)?;
        let text = if self.utf8 {
            utf8_string(chunk, at)?
        } else {
            utf16_string(chunk, at)?
        };
        Ok(text.into())
    }
}

/// Seluruh isi pool, untuk XML yang memang dibaca semua.
fn string_pool(chunk: &[u8]) -> Result<Vec<Arc<str>>> {
    let pool = Pool::parse(chunk)?;
    // Banyak offset boleh menunjuk isi yang sama; totalnya dibatasi supaya tidak meledak.
    let mut budget = chunk.len() * 2;
    (0..pool.count)
        .map(|index| {
            let text = pool.get(chunk, index)?;
            budget = budget
                .checked_sub(text.len())
                .ok_or(Error("isi pool string melebihi batas"))?;
            Ok(text)
        })
        .collect()
}

/// Panjang satu atau dua byte, dan banyaknya byte yang dipakai.
fn short_length(data: &[u8], at: usize) -> Result<(usize, usize)> {
    let first = slice(data, at, 1)?[0];
    if first & 0x80 == 0 {
        return Ok((usize::from(first), 1));
    }
    let second = slice(data, at + 1, 1)?[0];
    Ok((usize::from(first & 0x7f) << 8 | usize::from(second), 2))
}

fn utf8_string(data: &[u8], at: usize) -> Result<String> {
    // Panjang UTF-16 lebih dulu, lalu panjang byte.
    let (_, skip) = short_length(data, at)?;
    let (length, more) = short_length(data, at + skip)?;
    let bytes = slice(data, at + skip + more, length)?;
    // `aapt2` menulis karakter di luar BMP sebagai dua surrogate tiga byte (CESU-8).
    let mut units = Vec::with_capacity(bytes.len());
    let mut rest = bytes;
    while let Some(&first) = rest.first() {
        let (width, mask) = match first {
            0..=0x7f => (1, 0x7f),
            0xc0..=0xdf => (2, 0x1f),
            0xe0..=0xef => (3, 0x0f),
            0xf0..=0xf7 => (4, 0x07),
            _ => return Err(Error("UTF-8 rusak")),
        };
        let (one, tail) = rest.split_at_checked(width).ok_or(Error("UTF-8 rusak"))?;
        let mut point = u32::from(first & mask);
        for &byte in &one[1..] {
            if byte & 0xc0 != 0x80 {
                return Err(Error("UTF-8 rusak"));
            }
            point = point << 6 | u32::from(byte & 0x3f);
        }
        match char::from_u32(point) {
            Some(character) => units.extend_from_slice(character.encode_utf16(&mut [0; 2])),
            None => units.push(point as u16),
        }
        rest = tail;
    }
    Ok(String::from_utf16_lossy(&units))
}

fn utf16_string(data: &[u8], at: usize) -> Result<String> {
    let mut length = usize::from(u16_at(data, at)?);
    let mut start = at + 2;
    if length & 0x8000 != 0 {
        length = (length & 0x7fff) << 16 | usize::from(u16_at(data, start)?);
        start += 2;
    }
    let bytes = slice(data, start, length.checked_mul(2).ok_or(SHORT)?)?;
    let units = bytes.as_chunks::<2>().0;
    Ok(
        char::decode_utf16(units.iter().map(|&p| u16::from_le_bytes(p)))
            .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect(),
    )
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const UNITS: [&str; 6] = ["px", "dp", "sp", "pt", "in", "mm"];
        match self {
            Self::Null => f.write_str("@null"),
            Self::Reference(id) => write!(f, "@0x{id:08x}"),
            Self::Attribute(id) => write!(f, "?0x{id:08x}"),
            Self::String(text) => write!(f, "\"{text}\""),
            Self::Float(value) => value.fmt(f),
            Self::Dimension(value, unit) => {
                let unit = UNITS.get(usize::from(*unit)).unwrap_or(&"?");
                write!(f, "{value:.6}{unit}")
            }
            Self::Fraction(value, unit) => {
                write!(f, "{value:.6}{}", if *unit == 0 { "%" } else { "%p" })
            }
            Self::Int(value) => value.fmt(f),
            Self::Hex(value) => write!(f, "0x{value:08x}"),
            Self::Bool(value) => value.fmt(f),
            Self::Color(value) => write!(f, "#{value:08x}"),
            Self::Other(kind, data) => write!(f, "(type 0x{kind:02x})0x{data:08x}"),
        }
    }
}

fn print(f: &mut fmt::Formatter<'_>, nodes: &[Node], indent: usize) -> fmt::Result {
    for node in nodes {
        match node {
            Node::Namespace {
                prefix,
                uri,
                line,
                children,
            } => {
                writeln!(f, "{:indent$}N: {prefix}={uri} (line={line})", "")?;
                print(f, children, indent + 2)?;
            }
            Node::Element(element) => {
                let (name, line) = (&element.name, element.line);
                writeln!(f, "{:indent$}E: {name} (line={line})", "")?;
                for attribute in &element.attributes {
                    write!(f, "{:indent$}  A: ", "")?;
                    if let Some(namespace) = &attribute.namespace {
                        write!(f, "{namespace}:")?;
                    }
                    f.write_str(&attribute.name)?;
                    if let Some(id) = attribute.resource_id {
                        write!(f, "(0x{id:08x})")?;
                    }
                    write!(f, "={}", attribute.value)?;
                    if let Some(raw) = &attribute.raw {
                        write!(f, " (Raw: \"{raw}\")")?;
                    }
                    writeln!(f)?;
                }
                print(f, &element.children, indent + 4)?;
            }
            Node::Text(text) => writeln!(f, "{:indent$}T: '{text}'", "")?,
        }
    }
    Ok(())
}

impl fmt::Display for Document {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        print(f, &self.nodes, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dimensions_are_signed_like_android() {
        // -1px: mantissa -1 di bit 8 ke atas, koma di 23p0.
        assert_eq!(complex(0xffff_ff00), -1.0);
        // 16.5: mantissa 16.5 * 2^7, koma di 16p7.
        assert_eq!(complex(0x0008_4010), 16.5);
    }

    #[test]
    fn cesu_8_pairs_become_one_character() {
        let bytes = [2, 6, 0xed, 0xa0, 0xbd, 0xed, 0xb8, 0x80];
        assert_eq!(utf8_string(&bytes, 0).unwrap(), "😀");
        assert!(utf8_string(&[1, 1, 0xff], 0).is_err());
        assert!(utf8_string(&[1, 9, b'a'], 0).is_err());
    }
}
