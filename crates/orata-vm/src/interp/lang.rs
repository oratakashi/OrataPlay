//! Native milik core library mini (P0-08): string, angka, stdout, array, dan refleksi
//! secukupnya. Semuanya dibuang bersama `java/bootstrap` di P2-03.

use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};

use super::thread::Cx;
use super::{Exec, dotted};
use crate::class::ClassId;
use crate::heap::ObjRef;
use crate::linker::Linker;
use crate::vm::{Value, Vm, VmError};

#[derive(Debug, Clone, Copy)]
pub(super) enum Lang {
    StringLength,
    StringCharAt,
    StringFromChars,
    StringIntern,
    StringCase,
    CharCase,
    CharKind,
    Write,
    ArrayCopy,
    IdentityHash,
    Millis,
    Nanos,
    Exit,
    DoubleText,
    FloatText,
    ParseDouble,
    FloatBits,
    BitsFloat,
    DoubleBits,
    BitsDouble,
    Sqrt,
    Pow,
    Floor,
    Ceil,
    /// Fungsi `Math` satu dan dua argumen yang hasilnya sama dengan pustaka platform.
    Math1(fn(f64) -> f64),
    Math2(fn(f64, f64) -> f64),
    ClassName,
    IsInstance,
    IsAssignableFrom,
    IsInterface,
    Clone,
    NewArray,
    EnumValueOf,
}

macro_rules! natives {
    ($($class:literal $method:literal => $native:ident $(($inner:expr))?,)+) => {
        &[$((concat!("Ljava/lang/", $class, ";.", $method), Lang::$native $(($inner))?),)+]
    };
}

pub(super) const NATIVES: &[(&str, Lang)] = natives! {
    "String" "length:()I" => StringLength,
    "String" "charAt:(I)C" => StringCharAt,
    "String" "fromChars:([CII)Ljava/lang/String;" => StringFromChars,
    "String" "intern:()Ljava/lang/String;" => StringIntern,
    "String" "changeCase:(Z)Ljava/lang/String;" => StringCase,
    "Character" "changeCase:(IZ)I" => CharCase,
    "Character" "kind:(I)I" => CharKind,
    "System" "write:(ILjava/lang/String;)V" => Write,
    "System" "arraycopy:(Ljava/lang/Object;ILjava/lang/Object;II)V" => ArrayCopy,
    "System" "identityHashCode:(Ljava/lang/Object;)I" => IdentityHash,
    "System" "currentTimeMillis:()J" => Millis,
    "System" "nanoTime:()J" => Nanos,
    "System" "exit:(I)V" => Exit,
    "Double" "toString:(D)Ljava/lang/String;" => DoubleText,
    "Float" "toString:(F)Ljava/lang/String;" => FloatText,
    "Double" "parse:(Ljava/lang/String;)D" => ParseDouble,
    "Float" "floatToRawIntBits:(F)I" => FloatBits,
    "Float" "intBitsToFloat:(I)F" => BitsFloat,
    "Double" "doubleToRawLongBits:(D)J" => DoubleBits,
    "Double" "longBitsToDouble:(J)D" => BitsDouble,
    "Math" "sqrt:(D)D" => Sqrt,
    "Math" "pow:(DD)D" => Pow,
    "Math" "floor:(D)D" => Floor,
    "Math" "ceil:(D)D" => Ceil,
    "Math" "exp:(D)D" => Math1(f64::exp),
    "Math" "expm1:(D)D" => Math1(f64::exp_m1),
    "Math" "log:(D)D" => Math1(f64::ln),
    "Math" "log10:(D)D" => Math1(f64::log10),
    "Math" "log1p:(D)D" => Math1(f64::ln_1p),
    "Math" "cbrt:(D)D" => Math1(f64::cbrt),
    "Math" "sin:(D)D" => Math1(f64::sin),
    "Math" "cos:(D)D" => Math1(f64::cos),
    "Math" "tan:(D)D" => Math1(f64::tan),
    "Math" "asin:(D)D" => Math1(f64::asin),
    "Math" "acos:(D)D" => Math1(f64::acos),
    "Math" "atan:(D)D" => Math1(f64::atan),
    "Math" "sinh:(D)D" => Math1(f64::sinh),
    "Math" "cosh:(D)D" => Math1(f64::cosh),
    "Math" "tanh:(D)D" => Math1(f64::tanh),
    "Math" "rint:(D)D" => Math1(f64::round_ties_even),
    "Math" "atan2:(DD)D" => Math2(f64::atan2),
    "Math" "hypot:(DD)D" => Math2(f64::hypot),
    "Class" "getName:()Ljava/lang/String;" => ClassName,
    "Class" "isInstance:(Ljava/lang/Object;)Z" => IsInstance,
    "Class" "isAssignableFrom:(Ljava/lang/Class;)Z" => IsAssignableFrom,
    "Class" "isInterface:()Z" => IsInterface,
    "Object" "clone:()Ljava/lang/Object;" => Clone,
    "reflect/Array" "create:(Ljava/lang/Class;I)Ljava/lang/Object;" => NewArray,
    "Enum" "find:(Ljava/lang/Class;Ljava/lang/String;)Ljava/lang/Enum;" => EnumValueOf,
};

/// Bentuk `Double.toString`: desimal terpendek yang kembali ke nilai yang sama. `digits`
/// adalah keluaran `{:e}` milik Rust.
///
/// shortcut: JDK memakai minimal dua digit, sehingga beberapa nilai subnormal seperti
/// `Double.MIN_VALUE` berbeda (`4.9E-324` lawan `5.0E-324`).
fn java_float(special: f64, digits: &str) -> String {
    if special.is_nan() {
        return "NaN".to_owned();
    }
    if special.is_infinite() {
        let sign = if special < 0.0 { "-" } else { "" };
        return format!("{sign}Infinity");
    }
    let (sign, digits) = match digits.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", digits),
    };
    let (mantissa, exponent) = digits.split_once('e').unwrap_or((digits, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let mut digits: String = mantissa.chars().filter(|&c| c != '.').collect();
    if (-3..7).contains(&exponent) {
        let text = if exponent < 0 {
            format!("0.{}{digits}", "0".repeat((-exponent - 1) as usize))
        } else {
            let point = exponent as usize + 1;
            while digits.len() < point + 1 {
                digits.push('0');
            }
            format!("{}.{}", &digits[..point], &digits[point..])
        };
        format!("{sign}{text}")
    } else {
        if digits.len() == 1 {
            digits.push('0');
        }
        format!("{sign}{}.{}E{exponent}", &digits[..1], &digits[1..])
    }
}

/// Yang diterima `Double.parseDouble`, tanpa bentuk heksadesimal.
fn parse_double(text: &str) -> Option<f64> {
    let text = text.trim_matches(|c: char| c <= ' ');
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    let negative = text.starts_with('-');
    let value = match unsigned {
        "NaN" => f64::NAN,
        "Infinity" => f64::INFINITY,
        _ => {
            let number = unsigned
                .strip_suffix(['d', 'D', 'f', 'F'])
                .unwrap_or(unsigned);
            let starts = number.starts_with(|c: char| c.is_ascii_digit() || c == '.');
            let valid = number.chars().all(|c| "0123456789.eE+-".contains(c));
            if !starts || !valid {
                return None;
            }
            number.parse().ok()?
        }
    };
    Some(if negative { -value } else { value })
}

fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

impl Cx<'_, '_, '_, '_> {
    fn number_format(&mut self, text: &str) -> super::Unwind {
        let message = format!("For input string: \"{text}\"");
        self.throw("Ljava/lang/NumberFormatException;", Some(message))
    }

    fn string_length(&mut self, object: ObjRef) -> Exec<u32> {
        if object.is_null() {
            return Err(self.raise(VmError::NullPointer));
        }
        let length = self.vm().string_length(object);
        self.check(length)
    }

    /// Isi `java.lang.String` sebagai UTF-16.
    pub(super) fn units(&mut self, object: ObjRef) -> Exec<Vec<u16>> {
        if object.is_null() {
            return Err(self.raise(VmError::NullPointer));
        }
        let read = self.vm().scope(|vm| {
            let string = vm.local(object);
            vm.string(string)
        });
        self.check(read)
    }

    pub(super) fn string_result(&mut self, units: &[u16]) -> Exec<(u64, ObjRef)> {
        let created = self.vm().scope(|vm| {
            let string = vm.new_string(units)?;
            Ok::<_, VmError>(vm.deref(string))
        });
        let object = self.check(created)?;
        Ok((object.0.into(), object))
    }

    fn component_of(&mut self, array: ObjRef) -> Option<ClassId> {
        let class = self.class_of(array);
        self.vm().linker.class(class).component
    }

    fn array_copy(
        &mut self,
        source: ObjRef,
        from: i32,
        target: ObjRef,
        to: i32,
        length: i32,
    ) -> Exec {
        if source.is_null() || target.is_null() {
            return Err(self.raise(VmError::NullPointer));
        }
        let (Some(a), Some(b)) = (self.component_of(source), self.component_of(target)) else {
            return Err(self.throw("Ljava/lang/ArrayStoreException;", None));
        };
        let linker = &self.vm().linker;
        let (a, b) = (linker.class(a), linker.class(b));
        if (a.is_primitive || b.is_primitive) && a.name != b.name {
            return Err(self.throw("Ljava/lang/ArrayStoreException;", None));
        }
        let (size_a, size_b) = (
            self.vm().array_length_of(source),
            self.vm().array_length_of(target),
        );
        let inside = |start: i32, size: u32| {
            start >= 0 && length >= 0 && i64::from(start) + i64::from(length) <= i64::from(size)
        };
        if !inside(from, size_a) || !inside(to, size_b) {
            let (index, length) = (from, size_a as i32);
            return Err(self.raise(VmError::ArrayIndexOutOfBounds { index, length }));
        }
        // Dari belakang kalau rentangnya tumpang tindih ke arah depan.
        let backwards = source == target && from < to;
        for step in 0..length {
            let step = if backwards { length - 1 - step } else { step };
            let read = self.vm().element(source, from + step);
            let (offset, ty) = self.check(read)?;
            let bits = self.vm().read_raw(source, offset, ty);
            if matches!(ty, b'L' | b'[') {
                self.check_store(target, ObjRef(bits as u32))?;
            }
            let write = self.vm().element(target, to + step);
            let (offset, ty) = self.check(write)?;
            self.vm().write_raw(target, offset, ty, bits);
        }
        Ok(())
    }

    /// `Object.clone()`: salinan dangkal untuk array dan kelas `Cloneable`.
    fn clone_object(&mut self, object: ObjRef) -> Exec<ObjRef> {
        let class = self.class_of(object);
        if self.component_of(object).is_some() {
            let length = self.vm().array_length_of(object) as i32;
            let copy = self.new_array(class, length)?;
            // `copy` disimpan di hasil supaya menjadi root.
            self.stack().result = (copy.0.into(), copy);
            self.array_copy(object, 0, copy, 0, length)?;
            return Ok(copy);
        }
        let cloneable = self
            .vm()
            .linker
            .load_class(Linker::BOOT, "Ljava/lang/Cloneable;");
        let cloneable = self.check(cloneable)?;
        if !self.vm().linker.is_assignable(class, cloneable) {
            let message = Some(dotted(&self.vm().linker, class));
            return Err(self.throw("Ljava/lang/CloneNotSupportedException;", message));
        }
        let copied = self.vm().scope(|vm| vm.shallow_copy(object, class));
        self.check(copied)
    }

    pub(super) fn lang_native(
        &mut self,
        native: Lang,
        arguments: &[(u32, ObjRef)],
    ) -> Exec<(u64, ObjRef)> {
        let word = |at: usize| arguments.get(at).map_or(0, |&(value, _)| value);
        let int = |at: usize| word(at) as i32;
        let long = |at: usize| u64::from(word(at)) | u64::from(word(at + 1)) << 32;
        let double = |at: usize| f64::from_bits(long(at));
        let float = |at: usize| f32::from_bits(word(at));
        let object = |at: usize| {
            arguments
                .get(at)
                .map_or(ObjRef::NULL, |&(_, object)| object)
        };
        let value = |bits: u64| Ok((bits, ObjRef::NULL));
        let reference = |object: ObjRef| Ok((u64::from(object.0), object));
        let real = |number: f64| value(number.to_bits());
        match native {
            Lang::StringLength => value(self.string_length(object(0))?.into()),
            Lang::StringCharAt => {
                let length = self.string_length(object(0))?;
                let index = int(1);
                match u32::try_from(index).ok().filter(|&at| at < length) {
                    Some(at) => value(self.vm().string_unit(object(0), at).into()),
                    None => {
                        let message = format!("index {index}, length {length}");
                        let class = "Ljava/lang/StringIndexOutOfBoundsException;";
                        Err(self.throw(class, Some(message)))
                    }
                }
            }
            Lang::StringFromChars => {
                let (array, offset, count) = (object(0), int(1), int(2));
                let mut units = Vec::new();
                for index in 0..count.max(0) {
                    let found = self.vm().element(array, offset.wrapping_add(index));
                    let (at, ty) = self.check(found)?;
                    units.push(self.vm().read_raw(array, at, ty) as u16);
                }
                self.string_result(&units)
            }
            Lang::StringIntern => {
                let interned = self.vm().scope(|vm| {
                    let string = vm.local(object(0));
                    let interned = vm.intern(string)?;
                    Ok::<_, VmError>(vm.deref(interned))
                });
                reference(self.check(interned)?)
            }
            Lang::StringCase => {
                let text = String::from_utf16_lossy(&self.units(object(0))?);
                let changed = if word(1) != 0 {
                    text.to_uppercase()
                } else {
                    text.to_lowercase()
                };
                if changed == text {
                    reference(object(0))
                } else {
                    self.string_result(&utf16(&changed))
                }
            }
            Lang::CharCase => {
                // Hanya pemetaan satu karakter, seperti `Character.toUpperCase`.
                let code = word(0);
                let mapped = char::from_u32(code).and_then(|c| {
                    let mut mapped: Vec<char> = if word(1) != 0 {
                        c.to_uppercase().collect()
                    } else {
                        c.to_lowercase().collect()
                    };
                    (mapped.len() == 1).then(|| mapped.remove(0) as u32)
                });
                value(mapped.unwrap_or(code).into())
            }
            Lang::CharKind => {
                // shortcut: kategori Unicode milik Rust, sedikit berbeda dari Java di
                // luar ASCII.
                let c = char::from_u32(word(0)).unwrap_or('\0');
                let bits = u64::from(c.is_alphabetic())
                    | u64::from(c.is_numeric()) << 1
                    | u64::from(c.is_uppercase()) << 2
                    | u64::from(c.is_lowercase()) << 3;
                value(bits)
            }
            Lang::Write => {
                let units = self.units(object(1))?;
                // Surrogate tanpa pasangan menjadi `?`, seperti encoder UTF-8 milik JDK.
                let text: String = char::decode_utf16(units)
                    .map(|c| c.unwrap_or('?'))
                    .collect();
                // Pipa yang ditutup pembaca bukan kesalahan program.
                let _ = if int(0) == 2 {
                    std::io::stderr().write_all(text.as_bytes())
                } else {
                    std::io::stdout().write_all(text.as_bytes())
                };
                value(0)
            }
            Lang::ArrayCopy => {
                self.array_copy(object(0), int(1), object(2), int(3), int(4))?;
                value(0)
            }
            Lang::IdentityHash => {
                let target = object(0);
                if target.is_null() {
                    return value(0);
                }
                let vm = self.vm();
                value(
                    vm.machine
                        .monitors
                        .identity_hash(&mut vm.heap, target)
                        .into(),
                )
            }
            Lang::Millis => {
                let since = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default();
                value(since.as_millis() as u64)
            }
            // Monoton, sama dengan jam `SystemClock` dan vsync.
            Lang::Nanos => value(super::framework::uptime().as_nanos() as u64),
            Lang::Exit => Err(self.exit(int(0))),
            Lang::DoubleText => {
                let number = double(0);
                let text = java_float(number, &format!("{number:e}"));
                self.string_result(&utf16(&text))
            }
            Lang::FloatText => {
                let number = float(0);
                let text = java_float(number.into(), &format!("{number:e}"));
                self.string_result(&utf16(&text))
            }
            Lang::ParseDouble => {
                let text = String::from_utf16_lossy(&self.units(object(0))?);
                match parse_double(&text) {
                    Some(number) => real(number),
                    None => Err(self.number_format(&text)),
                }
            }
            Lang::FloatBits | Lang::BitsFloat => value(word(0).into()),
            Lang::DoubleBits | Lang::BitsDouble => value(long(0)),
            Lang::Sqrt => real(double(0).sqrt()),
            Lang::Pow => {
                let (x, y) = (double(0), double(2));
                // Java: pangkat NaN, dan 1 dipangkatkan tak hingga, adalah NaN.
                let nan = y.is_nan() || (x.abs() == 1.0 && y.is_infinite());
                real(if nan { f64::NAN } else { x.powf(y) })
            }
            Lang::Floor => real(double(0).floor()),
            Lang::Ceil => real(double(0).ceil()),
            Lang::Math1(function) => real(function(double(0))),
            Lang::Math2(function) => real(function(double(0), double(2))),
            Lang::ClassName => {
                let class = self.represented(object(0))?;
                let descriptor = self.vm().linker.descriptor(class);
                let name = match descriptor.as_str() {
                    "Z" => "boolean".to_owned(),
                    "B" => "byte".to_owned(),
                    "C" => "char".to_owned(),
                    "S" => "short".to_owned(),
                    "I" => "int".to_owned(),
                    "J" => "long".to_owned(),
                    "F" => "float".to_owned(),
                    "D" => "double".to_owned(),
                    "V" => "void".to_owned(),
                    array if array.starts_with('[') => array.replace('/', "."),
                    _ => dotted(&self.vm().linker, class),
                };
                self.string_result(&utf16(&name))
            }
            Lang::IsInstance => {
                let class = self.represented(object(0))?;
                let target = object(1);
                if target.is_null() {
                    return value(0);
                }
                let actual = self.class_of(target);
                value(self.vm().linker.is_assignable(actual, class).into())
            }
            Lang::IsAssignableFrom => {
                let to = self.represented(object(0))?;
                let from = self.represented(object(1))?;
                value(self.vm().linker.is_assignable(from, to).into())
            }
            Lang::IsInterface => {
                let class = self.represented(object(0))?;
                value(self.vm().linker.class(class).is_interface().into())
            }
            Lang::Clone => reference(self.clone_object(object(0))?),
            Lang::NewArray => {
                let component = self.represented(object(0))?;
                let name = format!("[{}", self.vm().linker.descriptor(component));
                let loader = self.vm().linker.class(component).loader;
                let array = self.vm().linker.load_class(loader, &name);
                let array = self.check(array)?;
                reference(self.new_array(array, int(1))?)
            }
            Lang::EnumValueOf => {
                let class = self.represented(object(0))?;
                let name = String::from_utf16_lossy(&self.units(object(1))?);
                self.ensure_initialized(class)?;
                let linker = &self.vm().linker;
                let descriptor = linker.descriptor(class);
                let field = linker
                    .lookup_signature(&name, &descriptor)
                    .and_then(|sig| linker.class(class).declared_fields.get(&sig).copied())
                    .filter(|&field| linker.field(field).is_static());
                let Some(field) = field else {
                    let message = format!("No enum constant {}.{name}", dotted(linker, class));
                    let class = "Ljava/lang/IllegalArgumentException;";
                    return Err(self.throw(class, Some(message)));
                };
                let read = self.vm().scope(|vm| {
                    let Value::Reference(constant) = vm.get_static(field)? else {
                        return Ok(ObjRef::NULL);
                    };
                    Ok::<_, VmError>(vm.deref(constant))
                });
                reference(self.check(read)?)
            }
        }
    }
}

impl Vm<'_> {
    /// Objek biasa baru dengan isi field yang sama.
    fn shallow_copy(&mut self, source: ObjRef, class: ClassId) -> Result<ObjRef, VmError> {
        let copy = self.new_object(class)?;
        let copy = self.deref(copy);
        // Kata pertama dan kedua adalah header: kelas dan lock word.
        let end = self.linker.class(class).instance_size;
        for offset in 8..end {
            let byte = self.heap.read::<1>(source, offset);
            self.heap.write(copy, offset, byte);
        }
        Ok(copy)
    }
}

#[cfg(test)]
mod tests {
    use super::{java_float, parse_double};

    #[test]
    fn doubles_print_like_java() {
        let text = |x: f64| java_float(x, &format!("{x:e}"));
        assert_eq!(text(0.0), "0.0");
        assert_eq!(text(-0.0), "-0.0");
        assert_eq!(text(100.0), "100.0");
        assert_eq!(text(0.001), "0.001");
        assert_eq!(text(0.0001), "1.0E-4");
        assert_eq!(text(1.5e7), "1.5E7");
        assert_eq!(text(-1234567.25), "-1234567.25");
        assert_eq!(text(1.0 / 0.0), "Infinity");
        assert_eq!(text(f64::NAN), "NaN");
    }

    #[test]
    fn only_java_number_forms_parse() {
        assert_eq!(parse_double(" -1.5e2d "), Some(-150.0));
        assert_eq!(parse_double("Infinity"), Some(f64::INFINITY));
        assert_eq!(parse_double("inf"), None);
        assert_eq!(parse_double("0x10"), None);
        assert_eq!(parse_double(""), None);
    }
}
