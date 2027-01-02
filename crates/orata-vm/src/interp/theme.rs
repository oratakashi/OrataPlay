//! Style dan tema (P2-06): urutan pencarian atribut mengikuti `AttributeResolution.cpp`, isi
//! tema mengikuti `Theme` di `AssetManager2.cpp`.

use std::collections::BTreeMap;

use orata_apk::table::{Data, Raw};
use orata_apk::xml::{Block, Tag};

use super::Exec;
use super::assets::{Assets, Found, Manager};
use super::thread::Cx;
use crate::heap::ObjRef;

const NULL: u8 = 0x00;
const REFERENCE: u8 = 0x01;
const ATTRIBUTE: u8 = 0x02;
/// `data` milik `TYPE_NULL` untuk `@empty`.
const EMPTY: u32 = 1;
const MAX_CHAIN: usize = 20;
/// Urutan `TypedArray.STYLE_*`.
const STYLE_ENTRIES: usize = 7;

/// Atribut menjadi cookie dan nilainya.
pub(super) type Theme = BTreeMap<u32, (i32, Raw)>;

/// Bag beserta parent-nya; tiap item ingat style yang menetapkannya.
pub(super) type Style = BTreeMap<u32, (Found, u32)>;

/// Satu bag di rantai parent.
struct Link {
    id: u32,
    cookie: i32,
    density: u16,
    items: Vec<(u32, Raw)>,
}

const ABSENT: Found = Found {
    cookie: -1,
    raw: Raw {
        kind: NULL,
        data: 0,
    },
    id: 0,
    density: 0,
};

fn undefined(raw: Raw) -> bool {
    raw.kind == NULL && raw.data != EMPTY
}

impl Assets {
    /// Item anak menimpa item parent.
    pub(super) fn style(&self, manager: &Manager, id: u32) -> Option<Style> {
        let mut chain: Vec<Link> = Vec::new();
        let mut next = id;
        while next != 0 && !chain.iter().any(|link| link.id == next) {
            let Some((cookie, config, entry)) = self.entry(manager, next, &manager.config) else {
                break;
            };
            let Data::Bag { parent, items } = entry.data else {
                break;
            };
            chain.push(Link {
                id: next,
                cookie,
                density: config.density,
                items,
            });
            next = parent;
        }
        if chain.is_empty() {
            return None;
        }
        let mut style = Style::new();
        for link in chain.into_iter().rev() {
            let Link {
                id,
                cookie,
                density,
                items,
            } = link;
            style.extend(items.into_iter().map(|(key, raw)| {
                let found = Found {
                    cookie,
                    raw,
                    id: 0,
                    density,
                };
                (key, (found, id))
            }));
        }
        Some(style)
    }

    fn apply(&self, manager: &Manager, theme: &mut Theme, id: u32, force: bool) {
        for (attribute, (found, _)) in self.style(manager, id).unwrap_or_default() {
            if !force && (undefined(found.raw) || theme.contains_key(&attribute)) {
                continue;
            }
            if undefined(found.raw) {
                theme.remove(&attribute);
            } else {
                theme.insert(attribute, (found.cookie, found.raw));
            }
        }
    }

    /// Nilai atribut di tema; referensi ke atribut lain diikuti.
    fn themed(&self, theme: &Theme, mut attribute: u32) -> Option<Found> {
        for _ in 0..=MAX_CHAIN {
            let &(cookie, raw) = theme.get(&attribute)?;
            if raw.kind != ATTRIBUTE {
                return Some(Found {
                    cookie,
                    raw,
                    ..ABSENT
                });
            }
            attribute = raw.data;
        }
        None
    }

    /// Referensi diikuti; `?attr` dicari di tema, dan dibiarkan kalau tidak ada.
    fn settle(&self, manager: &Manager, theme: Option<&Theme>, found: Found) -> Found {
        let found = match theme {
            Some(theme) if found.raw.kind == ATTRIBUTE => {
                match self.themed(theme, found.raw.data) {
                    Some(value) => value,
                    None => return found,
                }
            }
            _ => found,
        };
        self.follow(manager, found, &manager.config)
    }

    fn referenced(&self, manager: &Manager, value: Option<Found>) -> Option<Style> {
        let value = value.filter(|value| value.raw.kind == REFERENCE)?;
        self.style(manager, value.raw.data)
    }

    /// Isi `TypedArray` untuk tiap atribut di `attributes`.
    pub(super) fn resolve_style(
        &self,
        manager: &Manager,
        request: &Request<'_>,
        attributes: &[u32],
    ) -> Vec<[u32; STYLE_ENTRIES]> {
        let theme = request.theme;
        let from_theme = |attribute: u32| theme.and_then(|t| self.themed(t, attribute));
        let default = (request.default_attribute != 0)
            .then(|| self.referenced(manager, from_theme(request.default_attribute)))
            .flatten()
            .or_else(|| self.style(manager, request.default_style))
            .unwrap_or_default();
        let tag = request.xml.map(|(_, tag, _)| tag);
        let inline = tag.and_then(|tag| {
            let style = tag.attributes.get(usize::from(tag.style).checked_sub(1)?)?;
            match style.kind {
                ATTRIBUTE => self.referenced(manager, from_theme(style.data)),
                REFERENCE => self.style(manager, style.data),
                _ => None,
            }
        });
        let inline = inline.unwrap_or_default();
        let resolved = attributes.iter().enumerate().map(|(index, &attribute)| {
            let mut value = ABSENT;
            let mut source = 0;
            match request.values.get(index) {
                Some(&wanted) if wanted != 0 => {
                    value.raw = Raw {
                        kind: ATTRIBUTE,
                        data: wanted,
                    };
                }
                _ => {}
            }
            if let Some((block, tag, file)) = request.xml {
                let mut all = tag.attributes.iter();
                if let Some(found) = all.find(|a| block.resource_id(a.name) == Some(attribute)) {
                    value.raw = Raw {
                        kind: found.kind,
                        data: found.data,
                    };
                    source = file;
                }
            }
            for style in [&inline, &default] {
                if undefined(value.raw)
                    && let Some(&(found, from)) = style.get(&attribute)
                {
                    (value, source) = (found, from);
                }
            }
            if value.raw.kind != NULL {
                value = self.settle(manager, theme, value);
            } else if value.raw.data != EMPTY
                && let Some(found) = from_theme(attribute)
            {
                value = self.follow(manager, found, &manager.config);
            }
            if value.raw.kind == REFERENCE && value.raw.data == 0 {
                value = ABSENT;
            }
            [
                u32::from(value.raw.kind),
                value.raw.data,
                value.cookie as u32,
                value.id,
                0,
                u32::from(value.density),
                source,
            ]
        });
        resolved.collect()
    }
}

/// Sumber nilai untuk [`Assets::resolve_style`], yang paling diutamakan lebih dulu.
#[derive(Default)]
pub(super) struct Request<'a> {
    /// Atribut pengganti dari `resolveAttributes`.
    pub(super) values: &'a [u32],
    /// XML beserta tag yang sedang dibaca dan resource ID filenya.
    pub(super) xml: Option<(&'a Block, &'a Tag, u32)>,
    pub(super) default_attribute: u32,
    pub(super) default_style: u32,
    pub(super) theme: Option<&'a Theme>,
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Call {
    Create,
    ApplyToTheme,
    Rebase,
    Copy,
    Value,
    Changing,
    ApplyStyle,
    ResolveAttributes,
    RetrieveAttributes,
}

macro_rules! natives {
    ($(($name:literal, $call:ident)),* $(,)?) => {
        &[$((concat!("Landroid/content/res/AssetManager;.", $name), Call::$call)),*]
    };
}

pub(super) const NATIVES: &[(&str, Call)] = natives![
    ("nativeThemeCreate:(J)J", Create),
    ("nativeThemeApplyStyle:(JJIZ)V", ApplyToTheme),
    ("nativeThemeRebase:(JJ[I[ZI)V", Rebase),
    ("nativeThemeCopy:(JJJJ)V", Copy),
    (
        "nativeThemeGetAttributeValue:(JJILandroid/util/TypedValue;Z)I",
        Value
    ),
    ("nativeThemeGetChangingConfigurations:(J)I", Changing),
    ("nativeApplyStyle:(JJIIJ[IJJ)V", ApplyStyle),
    ("nativeResolveAttrs:(JJII[I[I[I[I)Z", ResolveAttributes),
    ("nativeRetrieveAttributes:(JJ[I[I[I)Z", RetrieveAttributes),
];

impl Cx<'_, '_, '_, '_> {
    pub(super) fn theme_native(
        &mut self,
        call: Call,
        arguments: &[(u32, ObjRef)],
    ) -> Exec<(u64, ObjRef)> {
        let word = |at: usize| arguments.get(at).map_or(0, |a| a.0);
        let object = |at: usize| arguments.get(at).map_or(ObjRef::NULL, |a| a.1);
        let long = |at: usize| (u64::from(word(at)) | u64::from(word(at + 1)) << 32) as usize;
        let number = |value: u64| Ok((value, ObjRef::NULL));
        match call {
            Call::Create => {
                // shortcut: tema tidak pernah dibebaskan; tambahkan kalau cleaner sudah jalan.
                let themes = &mut self.vm().machine.assets.themes;
                themes.push(Theme::new());
                number(themes.len() as u64)
            }
            Call::Changing => number(0),
            Call::ApplyToTheme => {
                let manager = self.manager(long(0))?.clone();
                let (id, force) = (word(4), word(5) != 0);
                let mut theme = self.take_theme(long(2))?;
                self.vm()
                    .machine
                    .assets
                    .apply(&manager, &mut theme, id, force);
                self.put_theme(long(2), theme);
                number(0)
            }
            Call::Rebase => {
                let manager = self.manager(long(0))?.clone();
                let count = word(6) as usize;
                let ids = self.words(object(4))?;
                let force = self.words(object(5))?;
                let mut theme = Theme::new();
                for (&id, &force) in ids.iter().zip(&force).take(count) {
                    self.vm()
                        .machine
                        .assets
                        .apply(&manager, &mut theme, id, force != 0);
                }
                self.take_theme(long(2))?;
                self.put_theme(long(2), theme);
                number(0)
            }
            // shortcut: cookie tidak dipetakan ulang antar `AssetManager`.
            Call::Copy => {
                let source = self.take_theme(long(6))?;
                let copy = source.clone();
                self.put_theme(long(6), source);
                self.take_theme(long(2))?;
                self.put_theme(long(2), copy);
                number(0)
            }
            Call::Value => {
                let manager = self.manager(long(0))?.clone();
                let (id, resolve) = (word(4), word(6) != 0);
                let theme = self.take_theme(long(2))?;
                let assets = &self.vm().machine.assets;
                let mut found = assets.themed(&theme, id);
                if resolve {
                    found = found.map(|f| assets.follow(&manager, f, &manager.config));
                }
                self.put_theme(long(2), theme);
                self.typed_value(object(5), found)
            }
            Call::ApplyStyle => {
                let manager = self.manager(long(0))?.clone();
                let attributes = self.words(object(8))?;
                let theme = self.take_theme(long(2))?;
                let assets = &self.vm().machine.assets;
                let request = Request {
                    xml: assets.tag(long(6)),
                    default_attribute: word(4),
                    default_style: word(5),
                    theme: Some(&theme),
                    ..Request::default()
                };
                let resolved = assets.resolve_style(&manager, &request, &attributes);
                self.put_theme(long(2), theme);
                let values = self.addressed(long(9))?;
                let indices = self.addressed(long(11))?;
                self.fill(values, indices, &resolved)?;
                number(0)
            }
            Call::ResolveAttributes => {
                let manager = self.manager(long(0))?.clone();
                let values = match object(6).is_null() {
                    true => Vec::new(),
                    false => self.words(object(6))?,
                };
                let attributes = self.words(object(7))?;
                let theme = self.take_theme(long(2))?;
                let request = Request {
                    values: &values,
                    default_attribute: word(4),
                    default_style: word(5),
                    theme: Some(&theme),
                    ..Request::default()
                };
                let assets = &self.vm().machine.assets;
                let resolved = assets.resolve_style(&manager, &request, &attributes);
                self.put_theme(long(2), theme);
                let out = self.present(object(8))?;
                self.fill(out, object(9), &resolved)?;
                number(1)
            }
            Call::RetrieveAttributes => {
                let manager = self.manager(long(0))?.clone();
                let attributes = self.words(object(4))?;
                let assets = &self.vm().machine.assets;
                let request = Request {
                    xml: assets.tag(long(2)),
                    ..Request::default()
                };
                let resolved = assets.resolve_style(&manager, &request, &attributes);
                let out = self.present(object(5))?;
                self.fill(out, object(6), &resolved)?;
                number(1)
            }
        }
    }

    /// Tema dipinjam keluar supaya tabel bisa dibaca selagi mengubahnya.
    fn take_theme(&mut self, handle: usize) -> Exec<Theme> {
        let themes = &mut self.vm().machine.assets.themes;
        match handle.checked_sub(1).and_then(|at| themes.get_mut(at)) {
            Some(theme) => Ok(std::mem::take(theme)),
            None => Err(self.raise(crate::vm::VmError::NullPointer)),
        }
    }

    fn put_theme(&mut self, handle: usize, theme: Theme) {
        let themes = &mut self.vm().machine.assets.themes;
        if let Some(slot) = handle.checked_sub(1).and_then(|at| themes.get_mut(at)) {
            *slot = theme;
        }
    }

    /// Isi `int[]` atau `boolean[]`.
    fn words(&mut self, array: ObjRef) -> Exec<Vec<u32>> {
        let array = self.present(array)?;
        let length = self.vm().array_length_of(array);
        (0..length)
            .map(|index| {
                let slot = self.vm().element(array, index as i32);
                let (at, ty) = self.check(slot)?;
                Ok(self.vm().read_raw(array, at, ty) as u32)
            })
            .collect()
    }

    /// `int[]` dari `VMRuntime.addressOf`. Alamat lain ditolak, karena Java yang memberinya.
    fn addressed(&mut self, address: usize) -> Exec<ObjRef> {
        let object = ObjRef(u32::try_from(address).unwrap_or(0));
        let vm = self.vm();
        if !vm.heap.is_object(object) {
            return Err(self.raise(crate::vm::VmError::NullPointer));
        }
        let class = self.class_of(object);
        if self.vm().linker.descriptor(class) != "[I" {
            return Err(self.throw("Ljava/lang/IllegalArgumentException;", None));
        }
        Ok(object)
    }

    /// `indices[0]` jumlah atribut yang terisi, selebihnya posisinya.
    fn fill(
        &mut self,
        values: ObjRef,
        indices: ObjRef,
        resolved: &[[u32; STYLE_ENTRIES]],
    ) -> Exec<()> {
        if resolved.len() * STYLE_ENTRIES > self.vm().array_length_of(values) as usize {
            return Err(self.throw("Ljava/lang/IndexOutOfBoundsException;", None));
        }
        let listed =
            !indices.is_null() && self.vm().array_length_of(indices) as usize > resolved.len();
        let mut count = 0;
        for (index, fields) in resolved.iter().enumerate() {
            for (field, &value) in fields.iter().enumerate() {
                self.set_int(values, index * STYLE_ENTRIES + field, value)?;
            }
            let [kind, data, ..] = *fields;
            if listed && (kind != u32::from(NULL) || data == EMPTY) {
                count += 1;
                self.set_int(indices, count, index as u32)?;
            }
        }
        if listed {
            self.set_int(indices, 0, count as u32)?;
        }
        Ok(())
    }
}
