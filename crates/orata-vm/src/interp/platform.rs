//! `Runtime`, `System`, `Thread`, dan `SystemProperties` (P2-04).

use std::collections::HashMap;

use super::Exec;
use super::thread::Cx;
use crate::heap::ObjRef;

#[derive(Debug, Clone, Copy)]
pub(super) enum Platform {
    FreeMemory,
    TotalMemory,
    MaxMemory,
    Gc,
    HoldsLock,
    LibraryName,
    PropertyFind,
    /// `native_get(handle)`.
    PropertyText,
    PropertyTextOr,
    PropertyBool(Key),
    PropertyInt(Key),
    PropertyLong(Key),
    PropertySet,
    Utf8Bytes,
    Nothing,
}

/// Cara `SystemProperties` menunjuk properti: nama, atau handle dari `native_find`.
#[derive(Debug, Clone, Copy)]
pub(super) enum Key {
    Name,
    Handle,
}

macro_rules! properties {
    ($(($name:literal, $native:expr)),* $(,)?) => {
        &[$((concat!("Landroid/os/SystemProperties;.", $name), $native)),*]
    };
}

pub(super) const PROPERTIES: &[(&str, Platform)] = properties![
    ("native_find:(Ljava/lang/String;)J", Platform::PropertyFind),
    ("native_get:(J)Ljava/lang/String;", Platform::PropertyText),
    (
        "native_get:(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
        Platform::PropertyTextOr
    ),
    (
        "native_get_boolean:(JZ)Z",
        Platform::PropertyBool(Key::Handle)
    ),
    (
        "native_get_boolean:(Ljava/lang/String;Z)Z",
        Platform::PropertyBool(Key::Name)
    ),
    ("native_get_int:(JI)I", Platform::PropertyInt(Key::Handle)),
    (
        "native_get_int:(Ljava/lang/String;I)I",
        Platform::PropertyInt(Key::Name)
    ),
    ("native_get_long:(JJ)J", Platform::PropertyLong(Key::Handle)),
    (
        "native_get_long:(Ljava/lang/String;J)J",
        Platform::PropertyLong(Key::Name)
    ),
    (
        "native_set:(Ljava/lang/String;Ljava/lang/String;)V",
        Platform::PropertySet
    ),
    // shortcut: callback perubahan properti tidak pernah dipanggil.
    ("native_add_change_callback:()V", Platform::Nothing),
    ("native_report_sysprop_change:()V", Platform::Nothing),
];

pub(super) const NATIVES: &[(&str, Platform)] = &[
    (
        "Llibcore/util/CharsetUtils;.toUtf8Bytes:(Ljava/lang/String;II)[B",
        Platform::Utf8Bytes,
    ),
    ("Ljava/lang/Runtime;.freeMemory:()J", Platform::FreeMemory),
    ("Ljava/lang/Runtime;.totalMemory:()J", Platform::TotalMemory),
    ("Ljava/lang/Runtime;.maxMemory:()J", Platform::MaxMemory),
    ("Ljava/lang/Runtime;.nativeGc:()V", Platform::Gc),
    (
        "Ljava/lang/Thread;.holdsLock:(Ljava/lang/Object;)Z",
        Platform::HoldsLock,
    ),
    (
        "Ljava/lang/System;.mapLibraryName:(Ljava/lang/String;)Ljava/lang/String;",
        Platform::LibraryName,
    ),
];

/// Properti sistem. Urutannya tetap, jadi posisinya bisa dipakai sebagai handle.
pub(super) struct Properties {
    entries: Vec<(String, String)>,
    positions: HashMap<String, usize>,
}

impl Default for Properties {
    fn default() -> Self {
        let mut properties = Self {
            entries: Vec::new(),
            positions: HashMap::new(),
        };
        // shortcut: hanya identitas dan versi; `build.prop` image belum dibaca.
        for (name, value) in [
            ("ro.product.brand", "orata.id"),
            ("ro.product.manufacturer", "orata.id"),
            ("ro.product.model", "OrataPlay by Oratakashi"),
            ("ro.product.name", "orataplay"),
            ("ro.product.device", "orataplay"),
            ("ro.product.cpu.abi", "x86_64"),
            ("ro.product.cpu.abilist", "x86_64"),
            ("ro.product.cpu.abilist64", "x86_64"),
            ("ro.system.product.cpu.abilist", "x86_64"),
            ("ro.build.version.release", "17"),
            ("ro.build.version.sdk", "37"),
            ("ro.build.version.codename", "REL"),
            ("ro.build.version.sdk_full", "37.0"),
            ("ro.build.version.release_or_codename", "17"),
            ("ro.build.version.release_or_preview_display", "17"),
            ("ro.build.version.all_codenames", "REL"),
            ("ro.build.version.min_supported_target_sdk", "28"),
        ] {
            properties.set(name, value);
        }
        properties
    }
}

impl Properties {
    /// Handle mulai dari 1; 0 berarti tidak ada.
    fn find(&self, name: &str) -> u64 {
        self.positions.get(name).map_or(0, |&at| at as u64 + 1)
    }

    fn value(&self, handle: u64) -> &str {
        let at = (handle as usize).checked_sub(1);
        at.and_then(|at| self.entries.get(at))
            .map_or("", |entry| &entry.1)
    }

    /// shortcut: properti `ro.` juga bisa ditimpa; Android menolaknya.
    fn set(&mut self, name: &str, value: &str) {
        match self.positions.get(name) {
            Some(&at) => value.clone_into(&mut self.entries[at].1),
            None => {
                self.positions.insert(name.to_owned(), self.entries.len());
                self.entries.push((name.to_owned(), value.to_owned()));
            }
        }
    }
}

/// Aturan `android::base::ParseBool`.
fn parse_bool(value: &str) -> Option<bool> {
    match value {
        "1" | "y" | "yes" | "on" | "true" => Some(true),
        "0" | "n" | "no" | "off" | "false" => Some(false),
        _ => None,
    }
}

/// Desimal atau `0x` heksadesimal, seperti `android::base::ParseInt`.
fn parse_int(value: &str) -> Option<i64> {
    let (sign, rest) = match value.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, value),
    };
    let (radix, digits) = match rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) {
        Some(digits) => (16, digits),
        None => (10, rest),
    };
    if digits.starts_with(['+', '-']) {
        return None;
    }
    let number = i128::from_str_radix(digits, radix).ok()?;
    i64::try_from(number.checked_mul(sign)?).ok()
}

impl Cx<'_, '_, '_, '_> {
    pub(super) fn platform_native(
        &mut self,
        native: Platform,
        arguments: &[(u32, ObjRef)],
    ) -> Exec<(u64, ObjRef)> {
        let word = |at: usize| u64::from(arguments.get(at).map_or(0, |a| a.0));
        let long = |at: usize| word(at) | word(at + 1) << 32;
        let object = |at: usize| arguments.get(at).map_or(ObjRef::NULL, |a| a.1);
        let number = |value: u64| Ok((value, ObjRef::NULL));
        match native {
            Platform::Nothing => number(0),
            Platform::Gc => {
                self.vm().collect();
                number(0)
            }
            Platform::FreeMemory | Platform::TotalMemory | Platform::MaxMemory => {
                let stats = self.vm().stats();
                number(match native {
                    Platform::FreeMemory => stats.committed.saturating_sub(stats.used) as u64,
                    Platform::TotalMemory => stats.committed as u64,
                    _ => self.vm().heap_limit() as u64,
                })
            }
            Platform::HoldsLock => {
                // `holdsLock` adalah static: objeknya argumen pertama.
                let target = object(0);
                if target.is_null() {
                    return Err(self.raise(crate::vm::VmError::NullPointer));
                }
                let tid = self.tid;
                let vm = self.vm();
                let held = vm.machine.monitors.owned(&mut vm.heap, target, tid);
                number(held.is_some().into())
            }
            Platform::LibraryName => {
                let name = String::from_utf16_lossy(&self.units(object(0))?);
                let mapped: Vec<u16> = format!("lib{name}.so").encode_utf16().collect();
                self.string_result(&mapped)
            }
            Platform::Utf8Bytes => {
                let units = self.units(object(0))?;
                let (from, length) = (word(1) as usize, word(2) as usize);
                let part = units.get(from..).and_then(|rest| rest.get(..length));
                let Some(part) = part else {
                    let message = Some(format!("offset {from}, length {length}"));
                    return Err(self.throw("Ljava/lang/StringIndexOutOfBoundsException;", message));
                };
                // Surrogate yang tidak berpasangan menjadi `?`.
                let text: String = char::decode_utf16(part.iter().copied())
                    .map(|one| one.unwrap_or('?'))
                    .collect();
                self.new_bytes(text.as_bytes())
            }
            Platform::PropertySet => {
                let name = String::from_utf16_lossy(&self.units(object(0))?);
                let value = match object(1) {
                    value if value.is_null() => String::new(),
                    value => String::from_utf16_lossy(&self.units(value)?),
                };
                self.vm().machine.properties.set(&name, &value);
                number(0)
            }
            Platform::PropertyFind => {
                let name = String::from_utf16_lossy(&self.units(object(0))?);
                number(self.vm().machine.properties.find(&name))
            }
            Platform::PropertyText => {
                let value = self.vm().machine.properties.value(long(0));
                let units: Vec<u16> = value.encode_utf16().collect();
                self.string_result(&units)
            }
            Platform::PropertyTextOr => {
                let value = self.property(Key::Name, arguments)?;
                if value.is_empty() && !object(1).is_null() {
                    return Ok((object(1).0.into(), object(1)));
                }
                let units: Vec<u16> = value.encode_utf16().collect();
                self.string_result(&units)
            }
            Platform::PropertyBool(key) => {
                let found = parse_bool(&self.property(key, arguments)?);
                let default = word(key.words());
                number(found.map_or(default, u64::from))
            }
            Platform::PropertyInt(key) => {
                let found = parse_int(&self.property(key, arguments)?);
                let default = word(key.words());
                let found = found.and_then(|value| i32::try_from(value).ok());
                number(found.map_or(default, |value| u64::from(value as u32)))
            }
            Platform::PropertyLong(key) => {
                let found = parse_int(&self.property(key, arguments)?);
                let default = long(key.words());
                number(found.map_or(default, |value| value as u64))
            }
        }
    }

    fn property(&mut self, key: Key, arguments: &[(u32, ObjRef)]) -> Exec<String> {
        let handle = match key {
            Key::Handle => {
                let word = |at: usize| u64::from(arguments.get(at).map_or(0, |a| a.0));
                word(0) | word(1) << 32
            }
            Key::Name => {
                let name = arguments.first().map_or(ObjRef::NULL, |a| a.1);
                let name = String::from_utf16_lossy(&self.units(name)?);
                self.vm().machine.properties.find(&name)
            }
        };
        Ok(self.vm().machine.properties.value(handle).to_owned())
    }
}

impl Key {
    /// Banyaknya kata argumen yang dipakai kunci; nilai default ada sesudahnya.
    fn words(self) -> usize {
        match self {
            Key::Name => 1,
            Key::Handle => 2,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Properties, parse_bool, parse_int};

    #[test]
    fn parses_property_values_like_android() {
        assert_eq!(parse_bool("yes"), Some(true));
        assert_eq!(parse_bool("TRUE"), None);
        assert_eq!(parse_int("-0x10"), Some(-16));
        assert_eq!(parse_int("-9223372036854775808"), Some(i64::MIN));
        assert_eq!(parse_int("+-1"), None);
        assert_eq!(parse_int("-+1"), None);
        assert_eq!(parse_int(""), None);
    }

    #[test]
    fn handles_stay_valid_after_a_change() {
        let mut properties = Properties::default();
        let handle = properties.find("ro.product.brand");
        properties.set("ro.product.brand", "lain");
        assert_eq!(properties.value(handle), "lain");
        assert_eq!(properties.find("tidak.ada"), 0);
        assert_eq!(properties.value(0), "");
    }
}
