//! Native `android.content.res.XmlBlock` (P2-06), mengikuti `android_util_XmlBlock.cpp`.

use orata_apk::xml::{Block, Kind, NO_STRING, RawAttribute, Tag};

use super::Exec;
use super::assets::Assets;
use super::thread::Cx;
use crate::heap::ObjRef;

/// Handle pool string milik sebuah XML, dibedakan dari pool milik APK.
pub(super) const XML_POOL: u64 = 1 << 32;

const REFERENCE: u8 = 0x01;
const ATTRIBUTE: u8 = 0x02;

// Nilai `XmlPullParser`.
const END_DOCUMENT: i32 = 1;
const START_TAG: i32 = 2;
const END_TAG: i32 = 3;
const TEXT: i32 = 4;

/// Posisi satu parser di sebuah XML.
#[derive(Default)]
pub(super) struct Parser {
    block: usize,
    /// Event berikutnya; yang sekarang ada tepat sebelumnya.
    next: usize,
    /// Resource ID file XML-nya.
    source: u32,
}

/// Menaruh `value` di slot kosong; handle-nya indeks ditambah satu.
pub(super) fn insert<T>(slots: &mut Vec<Option<T>>, value: T) -> usize {
    let slot = slots.iter().position(Option::is_none);
    let slot = slot.unwrap_or_else(|| {
        slots.push(None);
        slots.len() - 1
    });
    slots[slot] = Some(value);
    slot + 1
}

fn get<T>(slots: &[Option<T>], handle: usize) -> Option<&T> {
    slots.get(handle.checked_sub(1)?)?.as_ref()
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Call {
    Create,
    StringBlock,
    CreateParser,
    DestroyParser,
    Destroy,
    Next,
    Namespace,
    Name,
    Text,
    Line,
    AttributeCount,
    AttributeNamespace,
    AttributeName,
    AttributeResource,
    AttributeType,
    AttributeData,
    AttributeString,
    AttributeIndex,
    IdAttribute,
    ClassAttribute,
    StyleAttribute,
    Source,
    FlagInfo,
}

macro_rules! natives {
    ($(($name:literal, $call:ident)),* $(,)?) => {
        &[$((concat!("Landroid/content/res/XmlBlock;.", $name), Call::$call)),*]
    };
}

pub(super) const NATIVES: &[(&str, Call)] = natives![
    ("nativeCreate:([BII)J", Create),
    ("nativeGetStringBlock:(J)J", StringBlock),
    ("nativeCreateParseState:(JI)J", CreateParser),
    ("nativeDestroyParseState:(J)V", DestroyParser),
    ("nativeDestroy:(J)V", Destroy),
    ("nativeNext:(J)I", Next),
    ("nativeGetNamespace:(J)I", Namespace),
    ("nativeGetName:(J)I", Name),
    ("nativeGetText:(J)I", Text),
    ("nativeGetLineNumber:(J)I", Line),
    ("nativeGetAttributeCount:(J)I", AttributeCount),
    ("nativeGetAttributeNamespace:(JI)I", AttributeNamespace),
    ("nativeGetAttributeName:(JI)I", AttributeName),
    ("nativeGetAttributeResource:(JI)I", AttributeResource),
    ("nativeGetAttributeDataType:(JI)I", AttributeType),
    ("nativeGetAttributeData:(JI)I", AttributeData),
    ("nativeGetAttributeStringValue:(JI)I", AttributeString),
    (
        "nativeGetAttributeIndex:(JLjava/lang/String;Ljava/lang/String;)I",
        AttributeIndex
    ),
    ("nativeGetIdAttribute:(J)I", IdAttribute),
    ("nativeGetClassAttribute:(J)I", ClassAttribute),
    ("nativeGetStyleAttribute:(J)I", StyleAttribute),
    ("nativeGetSourceResId:(J)I", Source),
    // shortcut: feature flag di XML diabaikan.
    (
        "nativeGetFlagInfo:(J)Landroid/content/res/XmlBlock$FlagInfo;",
        FlagInfo
    ),
];

impl Assets {
    /// XML, tag yang sedang dibaca parser ini, dan resource ID filenya.
    pub(super) fn tag(&self, parser: usize) -> Option<(&Block, &Tag, u32)> {
        let parser = get(&self.parsers, parser)?;
        let block = get(&self.blocks, parser.block)?;
        let event = block.events.get(parser.next.checked_sub(1)?)?;
        match &event.kind {
            Kind::Start(tag) => Some((block, tag, parser.source)),
            _ => None,
        }
    }
}

/// Atribut ke-`at` yang posisinya ditambah satu, seperti `idIndex`.
fn marked(tag: &Tag, at: u16) -> Option<&RawAttribute> {
    tag.attributes.get(usize::from(at).checked_sub(1)?)
}

impl Cx<'_, '_, '_, '_> {
    pub(super) fn xml_native(
        &mut self,
        call: Call,
        arguments: &[(u32, ObjRef)],
    ) -> Exec<(u64, ObjRef)> {
        let word = |at: usize| arguments.get(at).map_or(0, |a| a.0);
        let object = |at: usize| arguments.get(at).map_or(ObjRef::NULL, |a| a.1);
        let handle = (u64::from(word(0)) | u64::from(word(1)) << 32) as usize;
        let number = |value: u64| Ok((value, ObjRef::NULL));
        let int = |value: i32| number(u64::from(value as u32));
        match call {
            Call::Create => {
                let array = object(0);
                if array.is_null() {
                    return Err(self.raise(crate::vm::VmError::NullPointer));
                }
                let bytes = self.byte_range(array, word(1) as i32, word(2) as i32)?;
                let Ok(block) = Block::parse(&bytes) else {
                    return Err(self.throw("Ljava/lang/IllegalArgumentException;", None));
                };
                let blocks = &mut self.vm().machine.assets.blocks;
                return number(insert(blocks, block) as u64);
            }
            Call::StringBlock => return number(XML_POOL | handle as u64),
            Call::CreateParser => {
                let parser = Parser {
                    block: handle,
                    next: 0,
                    source: word(2),
                };
                let parsers = &mut self.vm().machine.assets.parsers;
                return number(insert(parsers, parser) as u64);
            }
            Call::DestroyParser | Call::Destroy => {
                let assets = &mut self.vm().machine.assets;
                let at = handle.wrapping_sub(1);
                if matches!(call, Call::Destroy) {
                    assets.blocks.get_mut(at).and_then(Option::take);
                } else {
                    assets.parsers.get_mut(at).and_then(Option::take);
                }
                return number(0);
            }
            Call::FlagInfo => return number(0),
            _ => {}
        }
        // Nama yang dicari dibaca sebelum meminjam XML-nya.
        let mut wanted = [None, None];
        if matches!(call, Call::AttributeIndex) {
            for (slot, at) in wanted.iter_mut().zip(2..) {
                if !object(at).is_null() {
                    *slot = Some(String::from_utf16_lossy(&self.units(object(at))?));
                }
            }
        }
        let assets = &mut self.vm().machine.assets;
        let blocks = &assets.blocks;
        let parser = assets.parsers.get_mut(handle.wrapping_sub(1));
        let parser = parser.and_then(Option::as_mut);
        let found = parser.and_then(|parser| Some((get(blocks, parser.block)?, parser)));
        let Some((block, parser)) = found else {
            return int(if matches!(call, Call::Next) {
                END_DOCUMENT
            } else {
                -1
            });
        };
        if matches!(call, Call::Next) {
            // Namespace dilewati.
            while let Some(event) = block.events.get(parser.next) {
                parser.next += 1;
                let code = match event.kind {
                    Kind::Start(_) => START_TAG,
                    Kind::End { .. } => END_TAG,
                    Kind::Text(_) => TEXT,
                    Kind::StartNamespace { .. } | Kind::EndNamespace => continue,
                };
                return int(code);
            }
            return int(END_DOCUMENT);
        }
        let event = parser
            .next
            .checked_sub(1)
            .and_then(|at| block.events.get(at));
        let kind = event.map(|event| &event.kind);
        let tag = match kind {
            Some(Kind::Start(tag)) => Some(tag),
            _ => None,
        };
        let attribute = tag.and_then(|tag| tag.attributes.get(word(2) as usize));
        // Indeks string, dengan `NO_STRING` yang sama dengan -1.
        let index = |value: Option<u32>| number(value.unwrap_or(NO_STRING).into());
        match call {
            Call::Namespace => index(match kind {
                Some(Kind::Start(tag)) => Some(tag.namespace),
                Some(Kind::End { namespace, .. }) => Some(*namespace),
                _ => None,
            }),
            Call::Name => index(match kind {
                Some(Kind::Start(tag)) => Some(tag.name),
                Some(Kind::End { name, .. }) => Some(*name),
                _ => None,
            }),
            Call::Text => index(match kind {
                Some(Kind::Text(text)) => Some(*text),
                _ => None,
            }),
            Call::Line => int(event.map_or(-1, |event| event.line as i32)),
            Call::AttributeCount => number(tag.map_or(0, |t| t.attributes.len() as u64)),
            Call::AttributeNamespace => index(attribute.map(|a| a.namespace)),
            Call::AttributeName => index(attribute.map(|a| a.name)),
            Call::AttributeString => index(attribute.map(|a| a.raw)),
            Call::AttributeResource => {
                let id = attribute.and_then(|a| block.resource_id(a.name));
                number(id.unwrap_or(0).into())
            }
            Call::AttributeType => number(attribute.map_or(0, |a| a.kind).into()),
            Call::AttributeData => number(attribute.map_or(0, |a| a.data).into()),
            Call::AttributeIndex => {
                let [namespace, name] = wanted;
                let Some(name) = name else {
                    return Err(self.raise(crate::vm::VmError::NullPointer));
                };
                let text = |index: u32| block.string(index).map(|s| &**s);
                let found = tag.and_then(|tag| {
                    tag.attributes.iter().position(|a| {
                        text(a.name) == Some(&*name) && text(a.namespace) == namespace.as_deref()
                    })
                });
                int(found.map_or(-1, |at| at as i32))
            }
            Call::IdAttribute => index(tag.and_then(|t| marked(t, t.id)).map(|a| a.raw)),
            Call::ClassAttribute => index(tag.and_then(|t| marked(t, t.class)).map(|a| a.raw)),
            Call::StyleAttribute => {
                let style = tag.and_then(|t| marked(t, t.style));
                let style = style.filter(|a| matches!(a.kind, REFERENCE | ATTRIBUTE));
                number(style.map_or(0, |a| a.data).into())
            }
            Call::Source => number(parser.source.into()),
            Call::Create
            | Call::StringBlock
            | Call::CreateParser
            | Call::DestroyParser
            | Call::Destroy
            | Call::Next
            | Call::FlagInfo => number(0),
        }
    }
}
