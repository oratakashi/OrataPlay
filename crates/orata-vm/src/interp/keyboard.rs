//! Native `KeyCharacterMap` dan `KeyEvent` (IN-1).
//!
//! Satu peta untuk semua keyboard: US, seperti `Virtual.kcm`. Huruf dari layout Windows yang
//! aktif dikirim host bersama tombolnya dan mengalahkan peta US.

use std::collections::HashMap;

use super::keycodes::NAMES;
use super::thread::Cx;
use super::{Exec, framework::uptime};
use crate::heap::ObjRef;

#[derive(Debug, Clone, Copy)]
pub(super) enum KeyCall {
    Character,
    DisplayLabel,
    Number,
    Match,
    Events,
    Fallback,
    KeyboardType,
    MappedKey,
    Equals,
    ObtainEmpty,
    ObtainOverlay,
    ReadParcel,
    /// Petanya satu dan bawaan, jadi tidak ada yang perlu ditulis atau dilepas.
    Nothing,
    Name,
    FromName,
    NextId,
}

macro_rules! keys {
    ($($method:literal => $call:ident,)+) => {
        &[$((concat!("Landroid/view/", $method), KeyCall::$call),)+]
    };
}

pub(super) const NATIVES: &[(&str, KeyCall)] = keys! {
    "KeyCharacterMap;.nativeGetCharacter:(JII)C" => Character,
    "KeyCharacterMap;.nativeGetDisplayLabel:(JI)C" => DisplayLabel,
    "KeyCharacterMap;.nativeGetNumber:(JI)C" => Number,
    "KeyCharacterMap;.nativeGetMatch:(JI[CI)C" => Match,
    "KeyCharacterMap;.nativeGetEvents:(J[C)[Landroid/view/KeyEvent;" => Events,
    "KeyCharacterMap;.nativeGetFallbackAction:(JIILandroid/view/KeyCharacterMap$FallbackAction;)Z" => Fallback,
    "KeyCharacterMap;.nativeGetKeyboardType:(J)I" => KeyboardType,
    "KeyCharacterMap;.nativeGetMappedKey:(JI)I" => MappedKey,
    "KeyCharacterMap;.nativeEquals:(JJ)Z" => Equals,
    "KeyCharacterMap;.nativeObtainEmptyKeyCharacterMap:(I)Landroid/view/KeyCharacterMap;" => ObtainEmpty,
    "KeyCharacterMap;.nativeObtainMapWithOverlay:(JLjava/lang/String;Ljava/lang/String;)Landroid/view/KeyCharacterMap;" => ObtainOverlay,
    "KeyCharacterMap;.nativeReadFromParcel:(Landroid/os/Parcel;)J" => ReadParcel,
    "KeyCharacterMap;.nativeWriteToParcel:(JLandroid/os/Parcel;)V" => Nothing,
    "KeyCharacterMap;.nativeDispose:(J)V" => Nothing,
    "KeyEvent;.nativeKeyCodeToString:(I)Ljava/lang/String;" => Name,
    "KeyEvent;.nativeKeyCodeFromString:(Ljava/lang/String;)I" => FromName,
    "KeyEvent;.nativeNextId:()I" => NextId,
};

// `KeyEvent.META_*`.
const SHIFT: i32 = 1;
const CAPS: i32 = 0x10_0000;
const NUM: i32 = 0x20_0000;
/// Ctrl, alt, dan tombol Windows: kombinasi dengan ini tidak menghasilkan huruf.
const COMMAND: i32 = 0x1000 | 2 | 0x1_0000;

const ESCAPE: i32 = 111;
const BACK: i32 = 4;

/// Keadaan keyboard milik satu VM.
#[derive(Debug, Default)]
pub(crate) struct Keyboard {
    /// Huruf yang dilaporkan host untuk (keycode, shift dan caps). 0: tombol itu tidak
    /// menghasilkan huruf di layout ini, misalnya dead key.
    typed: HashMap<(i32, i32), u32>,
    next_id: u32,
}

impl Keyboard {
    /// Dicatat saat tombol ditekan. Enter, Tab, dan tombol tanpa huruf selalu memakai peta US.
    pub(super) fn learn(&mut self, code: i32, meta: i32, typed: Option<char>) {
        if meta & COMMAND == 0 && us(code, false, false).is_some_and(|c| !c.is_control()) {
            let typed = typed.map_or(0, u32::from);
            self.typed.insert((code, meta & (SHIFT | CAPS)), typed);
        }
    }

    fn character(&self, code: i32, meta: i32) -> u32 {
        if meta & COMMAND != 0 {
            return 0;
        }
        if let Some(&typed) = self.typed.get(&(code, meta & (SHIFT | CAPS))) {
            return typed;
        }
        // Angka numpad hanya dengan num lock.
        if (144..=153).contains(&code) && meta & NUM == 0 {
            return 0;
        }
        us(code, meta & SHIFT != 0, meta & CAPS != 0).map_or(0, u32::from)
    }
}

/// Huruf tombol `code` di layout US.
fn us(code: i32, shift: bool, caps: bool) -> Option<char> {
    let pick = |plain: char, shifted: char| if shift { shifted } else { plain };
    let at = |text: &str, from: i32| text.chars().nth((code - from) as usize);
    Some(match code {
        7..=16 => at(if shift { ")!@#$%^&*(" } else { "0123456789" }, 7)?,
        29..=54 => {
            let letter = at("abcdefghijklmnopqrstuvwxyz", 29)?;
            if shift != caps {
                letter.to_ascii_uppercase()
            } else {
                letter
            }
        }
        17 => '*',
        18 => '#',
        55 => pick(',', '<'),
        56 => pick('.', '>'),
        61 => '\t',
        62 => ' ',
        66 | 160 => '\n',
        68 => pick('`', '~'),
        69 => pick('-', '_'),
        70 => pick('=', '+'),
        71 => pick('[', '{'),
        72 => pick(']', '}'),
        73 => pick('\\', '|'),
        74 => pick(';', ':'),
        75 => pick('\'', '"'),
        76 => pick('/', '?'),
        77 => '@',
        81 => '+',
        144..=153 => at("0123456789", 144)?,
        154..=159 => at("/*-+.,", 154)?,
        161 => '=',
        162 => '(',
        163 => ')',
        _ => return None,
    })
}

/// Tombol dan shift yang menghasilkan `wanted`.
fn key_for(wanted: char) -> Option<(i32, bool)> {
    [false, true].into_iter().find_map(|shift| {
        let code = (7..=77).find(|&code| us(code, shift, false) == Some(wanted))?;
        Some((code, shift))
    })
}

impl Cx<'_, '_, '_, '_> {
    pub(super) fn key_native(
        &mut self,
        call: KeyCall,
        arguments: &[(u32, ObjRef)],
    ) -> Exec<(u64, ObjRef)> {
        let word = |at: usize| arguments.get(at).map_or(0, |a| a.0);
        let int = |at: usize| word(at) as i32;
        let object = |at: usize| arguments.get(at).map_or(ObjRef::NULL, |a| a.1);
        let number = |value: u64| Ok((value, ObjRef::NULL));
        // Argumen pertama `KeyCharacterMap` adalah pointer petanya, yang tidak dipakai.
        match call {
            KeyCall::Character => {
                let found = self.vm().machine.keyboard.character(int(2), int(3));
                number(found.into())
            }
            KeyCall::DisplayLabel => {
                let label = us(int(2), false, false).filter(|c| !c.is_control());
                number(label.map_or(0, |c| c.to_ascii_uppercase() as u64))
            }
            KeyCall::Number => {
                let digit = us(int(2), false, false).filter(char::is_ascii_digit);
                number(digit.map_or(0, u64::from))
            }
            KeyCall::Match => {
                let (code, meta) = (int(2), int(4));
                let keyboard = &self.vm().machine.keyboard;
                let candidates = [
                    keyboard.character(code, meta),
                    keyboard.character(code, 0),
                    keyboard.character(code, SHIFT),
                ];
                let offered = self.chars(object(3))?;
                let found = candidates
                    .into_iter()
                    .find(|&c| c != 0 && offered.iter().any(|&o| u32::from(o) == c));
                number(found.map_or(0, u64::from))
            }
            KeyCall::Events => self.key_events(object(2)),
            // Seperti `Generic.kcm`: Escape yang tidak dipakai menjadi Back.
            KeyCall::Fallback => {
                if int(2) != ESCAPE {
                    return number(0);
                }
                let action = object(4);
                let class = "Landroid/view/KeyCharacterMap$FallbackAction;";
                for (name, value) in [("keyCode", BACK), ("metaState", int(3))] {
                    let offset = self.boot_field(class, name, "I")?;
                    self.vm()
                        .write_raw(action, offset, b'I', value as u32 as u64);
                }
                number(1)
            }
            // `KeyCharacterMap.FULL`.
            KeyCall::KeyboardType => number(4),
            KeyCall::MappedKey => number(int(2) as u32 as u64),
            KeyCall::Equals => number(1),
            KeyCall::ObtainEmpty | KeyCall::ObtainOverlay => {
                let class = self.boot_class("Landroid/view/KeyCharacterMap;")?;
                let pointer = [(0, ObjRef::NULL); 2];
                let created = self.construct_class(class, "(J)V", &pointer)?;
                Ok((created.0.into(), created))
            }
            KeyCall::ReadParcel | KeyCall::Nothing => number(0),
            KeyCall::Name => match NAMES.get(word(0) as usize) {
                Some(name) => {
                    let units: Vec<u16> = name.encode_utf16().collect();
                    self.string_result(&units)
                }
                None => number(0),
            },
            KeyCall::FromName => {
                let name = String::from_utf16_lossy(&self.units(object(0))?);
                // `KEYCODE_UNKNOWN` kalau tidak ada.
                let found = NAMES.iter().position(|&known| known == name);
                number(found.unwrap_or(0) as u64)
            }
            KeyCall::NextId => {
                let keyboard = &mut self.vm().machine.keyboard;
                keyboard.next_id = keyboard.next_id.wrapping_add(1);
                number(keyboard.next_id.into())
            }
        }
    }

    fn chars(&mut self, array: ObjRef) -> Exec<Vec<u16>> {
        let length = self.vm().array_length_of(array);
        let mut found = Vec::new();
        for index in 0..length as i32 {
            let element = self.vm().element(array, index);
            let (offset, ty) = self.check(element)?;
            found.push(self.vm().read_raw(array, offset, ty) as u16);
        }
        Ok(found)
    }

    /// `KeyEvent` yang mengetik `chars`, atau null kalau ada huruf yang tidak ada di keyboard.
    fn key_events(&mut self, chars: ObjRef) -> Exec<(u64, ObjRef)> {
        let mut strokes = Vec::new();
        for unit in self.chars(chars)? {
            let Some((code, shift)) = char::from_u32(unit.into()).and_then(key_for) else {
                return Ok((0, ObjRef::NULL));
            };
            // (aksi, keycode, meta). 59 `SHIFT_LEFT`, meta `SHIFT_ON | SHIFT_LEFT_ON`.
            let meta = if shift { 0x41 } else { 0 };
            if shift {
                strokes.push((0, 59, meta));
            }
            strokes.extend([(0, code, meta), (1, code, meta)]);
            if shift {
                strokes.push((1, 59, 0));
            }
        }
        let event = self.boot_class("Landroid/view/KeyEvent;")?;
        let class = self.boot_class("[Landroid/view/KeyEvent;")?;
        let array = self.new_array(class, strokes.len() as i32)?;
        let now = uptime().as_millis() as u64;
        self.stack().held.push(array);
        let filled = (0..).zip(strokes).try_for_each(|(index, stroke)| {
            let (action, code, meta) = stroke;
            let time = [now as u32, (now >> 32) as u32];
            // Keyboard virtual ber-id -1, sumbernya `SOURCE_KEYBOARD`.
            let words: Vec<_> = time
                .into_iter()
                .chain(time)
                .chain([action, code, 0, meta, -1, 0, 0, 0x101].map(|v: i32| v as u32))
                .map(|word| (word, ObjRef::NULL))
                .collect();
            let created = self.construct_class(event, "(JJIIIIIIII)V", &words)?;
            let element = self.vm().element(array, index);
            let (offset, ty) = self.check(element)?;
            self.vm().write_raw(array, offset, ty, created.0.into());
            Ok(())
        });
        self.stack().held.pop();
        filled.map(|()| (array.0.into(), array))
    }
}

#[cfg(test)]
mod tests {
    use super::{Keyboard, NAMES, key_for};

    #[test]
    fn us_map_and_host_layout() {
        let mut keyboard = Keyboard::default();
        // A, shift+A, caps+A, shift+2, titik koma, Ctrl+A, Enter.
        let cases = [
            (29, 0),
            (29, 1),
            (29, 0x10_0000),
            (9, 1),
            (74, 0),
            (29, 0x1000),
            (66, 0),
        ];
        let typed: Vec<u32> = cases
            .iter()
            .map(|&(code, meta)| keyboard.character(code, meta))
            .collect();
        assert_eq!(typed, [97, 65, 65, 64, 59, 0, 10]);
        // Layout AZERTY: tombol di posisi Q menghasilkan "a", dead key tidak menghasilkan apa-apa.
        keyboard.learn(45, 0, Some('a'));
        keyboard.learn(71, 0, None);
        keyboard.learn(66, 0, None);
        assert_eq!(
            [45, 71, 66].map(|code| keyboard.character(code, 0)),
            [97, 0, 10]
        );
        assert_eq!(key_for('?'), Some((76, true)));
        assert_eq!((NAMES[29], NAMES[67]), ("A", "DEL"));
    }
}
