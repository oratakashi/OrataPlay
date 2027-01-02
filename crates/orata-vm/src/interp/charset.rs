//! Native `com.android.icu.charset.NativeConverter` (P2-03) tanpa ICU4C: pustakanya di image
//! berupa ELF Linux.
//!
//! shortcut: hanya enam charset yang wajib ada di Java. Nama lain dilaporkan tidak ada sampai
//! ada aplikasi yang membutuhkannya.

use super::Exec;
use super::thread::Cx;
use crate::heap::ObjRef;
use crate::linker::Linker;
use crate::vm::VmError;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Charset {
    Utf8,
    Ascii,
    Latin1,
    Utf16,
    Utf16Be,
    Utf16Le,
}

impl Charset {
    fn of(name: &str) -> Option<Self> {
        let plain: String = name.chars().filter(|&c| c != '-' && c != '_').collect();
        Some(match plain.to_ascii_uppercase().as_str() {
            "UTF8" => Self::Utf8,
            "USASCII" | "ASCII" => Self::Ascii,
            "ISO88591" | "LATIN1" => Self::Latin1,
            "UTF16" => Self::Utf16,
            "UTF16BE" => Self::Utf16Be,
            "UTF16LE" => Self::Utf16Le,
            _ => return None,
        })
    }

    fn name(self) -> &'static str {
        match self {
            Self::Utf8 => "UTF-8",
            Self::Ascii => "US-ASCII",
            Self::Latin1 => "ISO-8859-1",
            Self::Utf16 => "UTF-16",
            Self::Utf16Be => "UTF-16BE",
            Self::Utf16Le => "UTF-16LE",
        }
    }

    fn max_bytes(self) -> u32 {
        match self {
            Self::Utf8 => 3,
            Self::Ascii | Self::Latin1 => 1,
            Self::Utf16 => 4,
            Self::Utf16Be | Self::Utf16Le => 2,
        }
    }
}

/// Urutan sama dengan `translateCodingErrorAction`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Action {
    #[default]
    Report,
    Ignore,
    Replace,
}

impl Action {
    fn of(value: u32) -> Self {
        match value {
            1 => Self::Ignore,
            2 => Self::Replace,
            _ => Self::Report,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Converter {
    charset: Charset,
    malformed: Action,
    unmappable: Action,
    decode_sub: Vec<u16>,
    encode_sub: Vec<u8>,
    /// Untuk `UTF-16`: urutan byte dari BOM sudah ditentukan (`true` = little endian).
    order: Option<bool>,
}

impl Converter {
    fn new(charset: Charset) -> Self {
        let encode_sub = match charset {
            Charset::Utf16 | Charset::Utf16Be => vec![0xff, 0xfd],
            Charset::Utf16Le => vec![0xfd, 0xff],
            _ => vec![b'?'],
        };
        Self {
            charset,
            malformed: Action::Report,
            unmappable: Action::Report,
            decode_sub: vec![0xfffd],
            encode_sub,
            order: None,
        }
    }
}

/// Kode kesalahan ICU yang dikenali `CharsetDecoderICU` dan `CharsetEncoderICU`.
const OK: u32 = 0;
const UNMAPPABLE: u32 = 10;
const MALFORMED: u32 = 12;
const OVERFLOW: u32 = 15;

struct Converted<T> {
    consumed: usize,
    output: Vec<T>,
    error: u32,
    invalid: usize,
}

enum Next {
    Char(char, usize),
    Bad(usize, u32),
    Incomplete,
}

fn next_decoded(converter: &mut Converter, bytes: &[u8]) -> Next {
    match converter.charset {
        Charset::Latin1 => Next::Char(char::from(bytes[0]), 1),
        Charset::Ascii if bytes[0] < 128 => Next::Char(char::from(bytes[0]), 1),
        Charset::Ascii => Next::Bad(1, MALFORMED),
        Charset::Utf8 => {
            let head = &bytes[..bytes.len().min(4)];
            let (valid, error) = match std::str::from_utf8(head) {
                Ok(text) => (text, None),
                Err(error) => {
                    let valid = &head[..error.valid_up_to()];
                    (std::str::from_utf8(valid).unwrap_or_default(), Some(error))
                }
            };
            match (valid.chars().next(), error.and_then(|e| e.error_len())) {
                (Some(c), _) => Next::Char(c, c.len_utf8()),
                (None, Some(length)) => Next::Bad(length, MALFORMED),
                (None, None) => Next::Incomplete,
            }
        }
        Charset::Utf16 | Charset::Utf16Be | Charset::Utf16Le => {
            let little = match converter.charset {
                Charset::Utf16Le => true,
                Charset::Utf16Be => false,
                _ => converter.order.unwrap_or(false),
            };
            let unit = |at: usize| {
                let pair = [*bytes.get(at)?, *bytes.get(at + 1)?];
                Some(if little {
                    u16::from_le_bytes(pair)
                } else {
                    u16::from_be_bytes(pair)
                })
            };
            let Some(first) = unit(0) else {
                return Next::Incomplete;
            };
            if !(0xd800..0xe000).contains(&first) {
                return Next::Char(char::from_u32(first.into()).unwrap_or('\u{fffd}'), 2);
            }
            if first >= 0xdc00 {
                return Next::Bad(2, MALFORMED);
            }
            let Some(second) = unit(2) else {
                return Next::Incomplete;
            };
            match char::decode_utf16([first, second]).next() {
                Some(Ok(c)) => Next::Char(c, 4),
                _ => Next::Bad(2, MALFORMED),
            }
        }
    }
}

fn decode(converter: &mut Converter, input: &[u8], room: usize, flush: bool) -> Converted<u16> {
    let mut out = Converted {
        consumed: 0,
        output: Vec::new(),
        error: OK,
        invalid: 0,
    };
    if converter.charset == Charset::Utf16 && converter.order.is_none() && input.len() >= 2 {
        let mark = [input[0], input[1]];
        converter.order = Some(mark == [0xff, 0xfe]);
        if mark == [0xff, 0xfe] || mark == [0xfe, 0xff] {
            out.consumed = 2;
        }
    }
    while out.consumed < input.len() {
        let rest = &input[out.consumed..];
        let (length, units, error) = match next_decoded(converter, rest) {
            Next::Char(c, length) => (length, c.encode_utf16(&mut [0; 2]).to_vec(), OK),
            Next::Incomplete if !flush => break,
            Next::Incomplete => (rest.len(), Vec::new(), MALFORMED),
            Next::Bad(length, error) => (length, Vec::new(), error),
        };
        let units = if error == OK {
            units
        } else {
            match converter.malformed {
                // Posisi dibiarkan di awal byte yang salah.
                Action::Report => {
                    (out.error, out.invalid) = (error, length);
                    break;
                }
                Action::Ignore => Vec::new(),
                Action::Replace => converter.decode_sub.clone(),
            }
        };
        if out.output.len() + units.len() > room {
            out.error = OVERFLOW;
            break;
        }
        out.output.extend(units);
        out.consumed += length;
    }
    out
}

fn encode(converter: &mut Converter, input: &[u16], room: usize, flush: bool) -> Converted<u8> {
    let mut out = Converted {
        consumed: 0,
        output: Vec::new(),
        error: OK,
        invalid: 0,
    };
    while out.consumed < input.len() {
        let rest = &input[out.consumed..];
        let next = match char::decode_utf16(rest.iter().copied()).next() {
            Some(Ok(c)) => Next::Char(c, c.len_utf16()),
            // Surrogate atas di ujung bisa dipasangkan dengan potongan berikutnya.
            _ if rest.len() == 1 && (0xd800..0xdc00).contains(&rest[0]) && !flush => break,
            _ => Next::Bad(1, MALFORMED),
        };
        let (length, mut bytes, error) = match next {
            Next::Char(c, length) => {
                let code = u32::from(c);
                let bytes = match converter.charset {
                    Charset::Utf8 => Some(c.encode_utf8(&mut [0; 4]).as_bytes().to_vec()),
                    Charset::Ascii => (code < 128).then(|| vec![code as u8]),
                    Charset::Latin1 => u8::try_from(code).ok().map(|byte| vec![byte]),
                    Charset::Utf16 | Charset::Utf16Be => Some(
                        c.encode_utf16(&mut [0; 2])
                            .iter()
                            .flat_map(|unit| unit.to_be_bytes())
                            .collect(),
                    ),
                    Charset::Utf16Le => Some(
                        c.encode_utf16(&mut [0; 2])
                            .iter()
                            .flat_map(|unit| unit.to_le_bytes())
                            .collect(),
                    ),
                };
                match bytes {
                    Some(bytes) => (length, bytes, OK),
                    None => (length, Vec::new(), UNMAPPABLE),
                }
            }
            Next::Bad(length, error) => (length, Vec::new(), error),
            Next::Incomplete => break,
        };
        if error != OK {
            let action = if error == MALFORMED {
                converter.malformed
            } else {
                converter.unmappable
            };
            match action {
                // `CharsetEncoderICU` memundurkan posisi sejumlah `invalid`.
                Action::Report => {
                    (out.error, out.invalid) = (error, length);
                    out.consumed += length;
                    break;
                }
                Action::Ignore => {}
                Action::Replace => bytes.clone_from(&converter.encode_sub),
            }
        }
        // `UTF-16` diawali BOM big endian.
        let mark = converter.charset == Charset::Utf16 && converter.order.is_none();
        if out.output.len() + bytes.len() + if mark { 2 } else { 0 } > room {
            out.error = OVERFLOW;
            break;
        }
        if mark && !bytes.is_empty() {
            out.output.extend([0xfe, 0xff]);
            converter.order = Some(false);
        }
        out.output.extend(bytes);
        out.consumed += length;
    }
    out
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Icu {
    Open,
    ForName,
    Decode,
    Encode,
    Reset,
    SubstitutionBytes,
    MaxBytes,
    AverageBytes,
    AverageChars,
    SetDecode,
    SetEncode,
    Finalizer,
    Close,
}

macro_rules! converter_natives {
    ($($method:literal => $native:ident,)+) => {
        &[$((concat!("Lcom/android/icu/charset/NativeConverter;.", $method), Icu::$native),)+]
    };
}

pub(super) const NATIVES: &[(&str, Icu)] = converter_natives! {
    "openConverter:(Ljava/lang/String;)J" => Open,
    "closeConverter:(J)V" => Close,
    "charsetForName:(Ljava/lang/String;)Ljava/nio/charset/Charset;" => ForName,
    "decode:(J[BI[CI[IZ)I" => Decode,
    "encode:(J[CI[BI[IZ)I" => Encode,
    "resetByteToChar:(J)V" => Reset,
    "resetCharToByte:(J)V" => Reset,
    "getSubstitutionBytes:(J)[B" => SubstitutionBytes,
    "getMaxBytesPerChar:(J)I" => MaxBytes,
    "getAveBytesPerChar:(J)F" => AverageBytes,
    "getAveCharsPerByte:(J)F" => AverageChars,
    "setCallbackDecode:(JIILjava/lang/String;)V" => SetDecode,
    "setCallbackEncode:(JII[B)V" => SetEncode,
    "getNativeFinalizer:()J" => Finalizer,
};

impl Cx<'_, '_, '_, '_> {
    pub(super) fn icu_native(
        &mut self,
        native: Icu,
        arguments: &[(u32, ObjRef)],
    ) -> Exec<(u64, ObjRef)> {
        let word = |at: usize| arguments.get(at).map_or(0, |a| a.0);
        let object = |at: usize| arguments.get(at).map_or(ObjRef::NULL, |a| a.1);
        let done = |value: u64| Ok((value, ObjRef::NULL));
        // Handle adalah nomor converter + 1, di argumen pertama.
        let index = (word(0) as usize).wrapping_sub(1);
        match native {
            Icu::Open => {
                let name = String::from_utf16_lossy(&self.units(object(0))?);
                let Some(charset) = Charset::of(&name) else {
                    return Err(self.throw("Ljava/lang/IllegalArgumentException;", Some(name)));
                };
                // shortcut: converter tidak pernah dibebaskan; jumlahnya sebanding dengan
                // encoder dan decoder yang dibuat aplikasi.
                let converters = &mut self.vm().machine.converters;
                converters.push(Converter::new(charset));
                done(converters.len() as u64)
            }
            Icu::ForName => self.new_charset(object(0)),
            Icu::Finalizer => done(1),
            Icu::Close => done(0),
            _ => {
                let Some(mut converter) = self.vm().machine.converters.get(index).cloned() else {
                    return Err(self.throw("Ljava/lang/IllegalArgumentException;", None));
                };
                let result = match native {
                    Icu::MaxBytes => done(converter.charset.max_bytes().into()),
                    Icu::AverageBytes => done(
                        (converter.charset.max_bytes().min(2) as f32)
                            .to_bits()
                            .into(),
                    ),
                    Icu::AverageChars => done(1f32.to_bits().into()),
                    Icu::Reset => {
                        converter.order = None;
                        done(0)
                    }
                    Icu::SubstitutionBytes => {
                        let bytes = converter.encode_sub.clone();
                        self.new_bytes(&bytes)
                    }
                    Icu::SetDecode => {
                        converter.malformed = Action::of(word(2));
                        converter.unmappable = Action::of(word(3));
                        converter.decode_sub = self.units(object(4))?;
                        done(0)
                    }
                    Icu::SetEncode => {
                        converter.malformed = Action::of(word(2));
                        converter.unmappable = Action::of(word(3));
                        let sub = self.array_values(object(4), 0, None)?;
                        converter.encode_sub = sub.into_iter().map(|v| v as u8).collect();
                        done(0)
                    }
                    _ => self.convert(native, &mut converter, arguments),
                }?;
                if let Some(slot) = self.vm().machine.converters.get_mut(index) {
                    *slot = converter;
                }
                Ok(result)
            }
        }
    }

    /// `decode` dan `encode`. Argumennya handle (2 word), sumber, ujung sumber, tujuan,
    /// ujung tujuan, `data`, dan `flush`.
    fn convert(
        &mut self,
        native: Icu,
        converter: &mut Converter,
        arguments: &[(u32, ObjRef)],
    ) -> Exec<(u64, ObjRef)> {
        let word = |at: usize| arguments.get(at).map_or(0, |a| a.0);
        let object = |at: usize| arguments.get(at).map_or(ObjRef::NULL, |a| a.1);
        let (source, target, data) = (object(2), object(4), object(6));
        let positions = self.array_values(data, 0, Some(3))?;
        let (from, to) = (positions[0] as i32, positions[1] as i32);
        let flush = word(7) != 0;
        let input = self.array_values(source, from, Some((word(3) as i32).saturating_sub(from)))?;
        let room = (word(5) as i32).saturating_sub(to).max(0) as usize;
        let (consumed, output, error, invalid): (usize, Vec<u64>, u32, usize) =
            if matches!(native, Icu::Decode) {
                let input: Vec<u8> = input.into_iter().map(|v| v as u8).collect();
                let done = decode(converter, &input, room, flush);
                let output = done.output.into_iter().map(u64::from).collect();
                (done.consumed, output, done.error, done.invalid)
            } else {
                let input: Vec<u16> = input.into_iter().map(|v| v as u16).collect();
                let done = encode(converter, &input, room, flush);
                let output = done.output.into_iter().map(u64::from).collect();
                (done.consumed, output, done.error, done.invalid)
            };
        self.set_array_values(target, to, &output)?;
        // Posisi tujuan milik `encode` absolut, milik `decode` relatif.
        let written = if matches!(native, Icu::Decode) {
            output.len() as u64
        } else {
            to as u64 + output.len() as u64
        };
        self.set_array_values(data, 0, &[consumed as u64, written, invalid as u64])?;
        Ok((error.into(), ObjRef::NULL))
    }

    /// `count` elemen mulai `from`; tanpa `count` berarti sampai ujung.
    pub(super) fn array_values(
        &mut self,
        array: ObjRef,
        from: i32,
        count: Option<i32>,
    ) -> Exec<Vec<u64>> {
        if array.is_null() {
            return Err(self.raise(VmError::NullPointer));
        }
        let length = self.vm().array_length_of(array) as i32;
        let count = count.unwrap_or(length.saturating_sub(from));
        if from < 0 || count < 0 || count > length.saturating_sub(from) {
            return Err(self.throw("Ljava/lang/ArrayIndexOutOfBoundsException;", None));
        }
        let mut values = Vec::with_capacity(count as usize);
        for index in from..from + count {
            let slot = self.vm().element(array, index);
            let (at, ty) = self.check(slot)?;
            values.push(self.vm().read_raw(array, at, ty));
        }
        Ok(values)
    }

    pub(super) fn set_array_values(&mut self, array: ObjRef, from: i32, values: &[u64]) -> Exec {
        for (index, &value) in (from..).zip(values) {
            let slot = self.vm().element(array, index);
            let (at, ty) = self.check(slot)?;
            self.vm().write_raw(array, at, ty, value);
        }
        Ok(())
    }

    fn new_array_of(&mut self, class: &str, length: usize) -> Exec<ObjRef> {
        let loaded = self.vm().linker.load_class(Linker::BOOT, class);
        let class = self.check(loaded)?;
        let created = self.vm().scope(|vm| {
            let array = vm.new_array(class, length as i32)?;
            Ok::<_, VmError>(vm.deref(array))
        });
        self.check(created)
    }

    pub(super) fn new_bytes(&mut self, bytes: &[u8]) -> Exec<(u64, ObjRef)> {
        let array = self.new_array_of("[B", bytes.len())?;
        let values: Vec<u64> = bytes.iter().map(|&b| b.into()).collect();
        self.set_array_values(array, 0, &values)?;
        Ok((array.0.into(), array))
    }

    /// `CharsetICU` tanpa alias, atau null kalau namanya tidak dikenal.
    fn new_charset(&mut self, name: ObjRef) -> Exec<(u64, ObjRef)> {
        const CHARSET: &str = "Ljava/nio/charset/Charset;";
        const ICU: &str = "Lcom/android/icu/charset/CharsetICU;";
        let name = String::from_utf16_lossy(&self.units(name)?);
        let Some(charset) = Charset::of(&name) else {
            return Ok((0, ObjRef::NULL));
        };
        let class = self.boot_class(ICU)?;
        self.ensure_initialized(class)?;
        let name_field = self.boot_field(CHARSET, "name", "Ljava/lang/String;")?;
        let aliases_field = self.boot_field(CHARSET, "aliases", "[Ljava/lang/String;")?;
        let icu_field = self.boot_field(ICU, "icuCanonicalName", "Ljava/lang/String;")?;
        let created = self.vm().scope(|vm| {
            let object = vm.new_object(class)?;
            Ok::<_, VmError>(vm.deref(object))
        });
        let object = self.check(created)?;
        // `result` adalah root, jadi objek hidup selama isinya dibuat.
        self.stack().result = (0, object);
        let aliases = self.new_array_of("[Ljava/lang/String;", 0)?;
        self.vm()
            .write_raw(object, aliases_field, b'L', aliases.0.into());
        let units: Vec<u16> = charset.name().encode_utf16().collect();
        let (_, string) = self.string_result(&units)?;
        self.vm()
            .write_raw(object, name_field, b'L', string.0.into());
        self.vm()
            .write_raw(object, icu_field, b'L', string.0.into());
        Ok((object.0.into(), object))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_and_reports_bad_bytes() {
        let mut utf8 = Converter::new(Charset::Utf8);
        // `é` terpotong di ujung: ditahan sampai `flush`.
        let partial = decode(&mut utf8, b"a\xc3", 8, false);
        assert_eq!((partial.consumed, partial.output), (1, vec![97]));
        let bad = decode(&mut utf8, b"a\xff", 8, false);
        assert_eq!((bad.consumed, bad.error, bad.invalid), (1, MALFORMED, 1));
        utf8.malformed = Action::Replace;
        let replaced = decode(&mut utf8, b"a\xc3", 8, true);
        assert_eq!(replaced.output, [97, 0xfffd]);
        assert_eq!(decode(&mut utf8, b"ab", 1, true).error, OVERFLOW);
        let mut utf16 = Converter::new(Charset::Utf16);
        assert_eq!(decode(&mut utf16, b"\xff\xfeA\0", 8, true).output, [65]);
    }

    #[test]
    fn encodes_with_replacement_and_bom() {
        let mut ascii = Converter::new(Charset::Ascii);
        let refused = encode(&mut ascii, &[97, 233], 8, true);
        assert_eq!((refused.consumed, refused.error), (2, UNMAPPABLE));
        ascii.unmappable = Action::Replace;
        assert_eq!(encode(&mut ascii, &[97, 233], 8, true).output, b"a?");
        let mut utf8 = Converter::new(Charset::Utf8);
        assert_eq!(encode(&mut utf8, &[0xd83d], 8, false).consumed, 0);
        let pair = encode(&mut utf8, &[0xd83d, 0xde00], 8, true);
        assert_eq!(pair.output, "😀".as_bytes());
        let mut utf16 = Converter::new(Charset::Utf16);
        assert_eq!(
            encode(&mut utf16, &[65], 8, true).output,
            [0xfe, 0xff, 0, 65]
        );
    }
}
