//! Native milik `core-oj` dan `core-libart` (P2-03).

use super::Exec;
use super::thread::Cx;
use crate::class::ClassId;
use crate::gc::array_data;
use crate::heap::ObjRef;
use crate::linker::Linker;
use crate::vm::{Handle, Value, Vm, VmError};

#[derive(Debug, Clone, Copy)]
pub(super) enum Core {
    CallerOfCaller,
    ForName,
    PrimitiveClass,
    ExtData,
    SimpleName,
    MultiArray,
    IsDigit,
    IsLetter,
    IsLetterOrDigit,
    IsLowerCase,
    IsUpperCase,
    IsWhitespace,
    ToLowerCase,
    ToUpperCase,
    Digit,
    CharType,
    Directionality,
    Backtrace,
    RefersTo,
    Referent,
    SecondArgument,
    ArrayBase,
    ArrayScale,
    /// `Unsafe` pada field atau elemen sebuah objek; isinya tipe DEX-nya.
    Get(u8),
    Put(u8),
    Cas(u8),
    /// Fence: semua thread VM berjalan bergantian, jadi urutan memori sudah terjaga.
    Nothing,
    Compare,
    Concat,
    Substring,
    ToChars,
    GetChars,
    FillLatin1,
    FillUtf16,
    Replace,
    Repeat,
    /// Nilai tetap, misalnya ukuran pointer.
    Constant(u32),
}

macro_rules! unsafe_natives {
    ($($method:literal => $native:expr,)+) => {
        &[$((concat!("Ljdk/internal/misc/Unsafe;.", $method), $native),)+]
    };
}

macro_rules! accessors {
    ($($name:literal $ty:literal $code:literal,)+) => {
        &[$(
            (concat!("Ljdk/internal/misc/Unsafe;.get", $name, ":(Ljava/lang/Object;J)", $ty), Core::Get($code)),
            (concat!("Ljdk/internal/misc/Unsafe;.get", $name, "Volatile:(Ljava/lang/Object;J)", $ty), Core::Get($code)),
            (concat!("Ljdk/internal/misc/Unsafe;.put", $name, ":(Ljava/lang/Object;J", $ty, ")V"), Core::Put($code)),
            (concat!("Ljdk/internal/misc/Unsafe;.put", $name, "Volatile:(Ljava/lang/Object;J", $ty, ")V"), Core::Put($code)),
        )+]
    };
}

pub(super) const ACCESSORS: &[(&str, Core)] = accessors! {
    "Boolean" "Z" b'Z', "Byte" "B" b'B', "Char" "C" b'C', "Short" "S" b'S',
    "Int" "I" b'I', "Float" "F" b'F', "Long" "J" b'J', "Double" "D" b'D',
    "Reference" "Ljava/lang/Object;" b'L',
};

pub(super) const UNSAFE: &[(&str, Core)] = unsafe_natives! {
    "getArrayBaseOffsetForComponentType:(Ljava/lang/Class;)I" => Core::ArrayBase,
    "getArrayIndexScaleForComponentType:(Ljava/lang/Class;)I" => Core::ArrayScale,
    "compareAndSetInt:(Ljava/lang/Object;JII)Z" => Core::Cas(b'I'),
    "compareAndSetLong:(Ljava/lang/Object;JJJ)Z" => Core::Cas(b'J'),
    "compareAndSetReference:(Ljava/lang/Object;JLjava/lang/Object;Ljava/lang/Object;)Z" => Core::Cas(b'L'),
    "addressSize:()I" => Core::Constant(8),
    "pageSize:()I" => Core::Constant(4096),
    "fullFence:()V" => Core::Nothing,
    "loadFence:()V" => Core::Nothing,
    "storeFence:()V" => Core::Nothing,
};

macro_rules! string_natives {
    ($($method:literal => $native:ident,)+) => {
        &[$((concat!("Ljava/lang/String;.", $method), Core::$native),)+]
    };
}

pub(super) const STRING: &[(&str, Core)] = string_natives! {
    "compareTo:(Ljava/lang/String;)I" => Compare,
    "concat:(Ljava/lang/String;)Ljava/lang/String;" => Concat,
    "fastSubstring:(II)Ljava/lang/String;" => Substring,
    "toCharArray:()[C" => ToChars,
    "getCharsNoCheck:(II[CI)V" => GetChars,
    "doReplace:(CC)Ljava/lang/String;" => Replace,
    "doRepeat:(I)Ljava/lang/String;" => Repeat,
    "fillBytesLatin1:([BI)V" => FillLatin1,
    "fillBytesUTF16:([BI)V" => FillUtf16,
};

macro_rules! character_natives {
    ($($method:literal => $native:ident,)+) => {
        &[$((concat!("Ljava/lang/Character;.", $method), Core::$native),)+]
    };
}

pub(super) const CHARACTER: &[(&str, Core)] = character_natives! {
    "isDigitImpl:(I)Z" => IsDigit,
    "isLetterImpl:(I)Z" => IsLetter,
    "isLetterOrDigitImpl:(I)Z" => IsLetterOrDigit,
    "isLowerCaseImpl:(I)Z" => IsLowerCase,
    "isUpperCaseImpl:(I)Z" => IsUpperCase,
    "isWhitespaceImpl:(I)Z" => IsWhitespace,
    "toLowerCaseImpl:(I)I" => ToLowerCase,
    "toUpperCaseImpl:(I)I" => ToUpperCase,
    "digitImpl:(II)I" => Digit,
    "getTypeImpl:(I)I" => CharType,
    "getDirectionalityImpl:(I)B" => Directionality,
};

pub(super) const NATIVES: &[(&str, Core)] = &[
    (
        "Ljava/lang/Class;.getSimpleNameNative:()Ljava/lang/String;",
        Core::SimpleName,
    ),
    (
        "Ljava/lang/reflect/Array;.createMultiArray:(Ljava/lang/Class;[I)Ljava/lang/Object;",
        Core::MultiArray,
    ),
    (
        "Ljava/lang/Thread;.setNativeName:(Ljava/lang/String;)V",
        Core::Nothing,
    ),
    // shortcut: anotasi `EnclosingMethod` belum dibaca, jadi tidak ada kelas yang dianggap
    // lokal atau anonim di dalam method.
    (
        "Ljava/lang/Class;.getEnclosingMethodNative:()Ljava/lang/reflect/Method;",
        Core::Nothing,
    ),
    (
        "Ljava/lang/Class;.getEnclosingConstructorNative:()Ljava/lang/reflect/Constructor;",
        Core::Nothing,
    ),
    ("Ljava/lang/Class;.isAnonymousClass:()Z", Core::Constant(0)),
    (
        "Ljava/lang/Class;.getEnclosingClass:()Ljava/lang/Class;",
        Core::Nothing,
    ),
    (
        "Ljava/lang/Class;.getDeclaringClass:()Ljava/lang/Class;",
        Core::Nothing,
    ),
    ("Ljava/lang/Thread;.setPriority0:(II)V", Core::Nothing),
    ("Ljava/lang/Thread;.setNiceness0:(I)I", Core::Constant(0)),
    (
        "Ljava/lang/Thread;.nicenessForPriority:(I)I",
        Core::Constant(0),
    ),
    (
        "Ldalvik/system/VMRuntime;.getSdkVersionNative:(I)I",
        Core::Constant(37),
    ),
    // shortcut: konstanta errno, sysconf, dan kawan-kawan dibiarkan 0; isi nilai Linux-nya
    // bersama lapisan `libcore.io` saat ada program yang membandingkannya.
    (
        "Landroid/system/OsConstantsHolder;.initConstants:()V",
        Core::Nothing,
    ),
    (
        "Ldalvik/system/VMStack;.getStackClass2:()Ljava/lang/Class;",
        Core::CallerOfCaller,
    ),
    (
        "Ljava/lang/Class;.classForName:(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;",
        Core::ForName,
    ),
    (
        "Ljava/lang/Class;.getPrimitiveClass:(Ljava/lang/String;)Ljava/lang/Class;",
        Core::PrimitiveClass,
    ),
    (
        "Ljava/lang/Throwable;.nativeFillInStackTrace:()Ljava/lang/Object;",
        Core::Backtrace,
    ),
    (
        "Ljava/lang/ref/Reference;.refersTo0:(Ljava/lang/Object;)Z",
        Core::RefersTo,
    ),
    (
        "Ljava/lang/ref/Reference;.getReferent:()Ljava/lang/Object;",
        Core::Referent,
    ),
    (
        "Ljava/lang/Class;.getInnerClassFlags:(I)I",
        Core::SecondArgument,
    ),
    (
        "Ldalvik/system/VMRuntime;.getIntSystemProperty:(Ljava/lang/String;I)I",
        Core::SecondArgument,
    ),
    (
        "Ljava/lang/Class;.ensureExtDataPresent0:()Ldalvik/system/ClassExt;",
        Core::ExtData,
    ),
];

impl Cx<'_, '_, '_, '_> {
    /// `Array.newInstance` berdimensi banyak: semua array dalamnya ikut dibuat.
    fn multi_array(&mut self, component: ObjRef, lengths: ObjRef) -> Exec<(u64, ObjRef)> {
        let component = self.represented(component)?;
        if lengths.is_null() {
            return Err(self.raise(VmError::NullPointer));
        }
        let mut sizes = Vec::new();
        for index in 0..self.vm().array_length_of(lengths) {
            let slot = self.vm().element(lengths, index as i32);
            let (offset, ty) = self.check(slot)?;
            sizes.push(self.vm().read_raw(lengths, offset, ty) as i32);
        }
        if sizes.is_empty() || sizes.len() > 255 {
            return Err(self.throw("Ljava/lang/IllegalArgumentException;", None));
        }
        let loader = self.vm().linker.class(component).loader;
        let mut name = self.vm().linker.descriptor(component).into_bytes();
        // Kelas array dari yang paling dalam ke paling luar.
        let mut classes = Vec::new();
        for _ in 0..sizes.len() {
            name.insert(0, b'[');
            let loaded = self.vm().linker.load(loader, &name);
            classes.push(self.check(loaded)?);
        }
        let created = self.vm().scope(|vm| {
            let array = nested(vm, &classes, &sizes)?;
            Ok::<_, VmError>(vm.deref(array))
        });
        let array = self.check(created)?;
        Ok((array.0.into(), array))
    }

    pub(super) fn core_native(
        &mut self,
        native: Core,
        arguments: &[(u32, ObjRef)],
    ) -> Exec<(u64, ObjRef)> {
        let word = |at: usize| arguments.get(at).map_or(0, |a| a.0);
        let long = |at: usize| u64::from(word(at)) | u64::from(word(at + 1)) << 32;
        let object = |at: usize| arguments.get(at).map_or(ObjRef::NULL, |a| a.1);
        // Argumen `Unsafe`: 0 objek `Unsafe`, 1 sasaran, 2 dan 3 offset.
        let target = arguments.get(1).map_or(ObjRef::NULL, |a| a.1);
        match native {
            Core::ArrayBase | Core::ArrayScale => {
                // Static atau tidak berbeda antar versi; `Class`-nya selalu argumen terakhir.
                let component = self.represented(arguments.last().map_or(ObjRef::NULL, |a| a.1))?;
                // Ukuran elemen array, sama dengan yang dipakai heap.
                let size = match self.vm().linker.descriptor(component).as_str() {
                    "Z" | "B" => 1,
                    "C" | "S" => 2,
                    "J" | "D" => 8,
                    _ => 4,
                };
                let value = if matches!(native, Core::ArrayBase) {
                    array_data(size)
                } else {
                    size
                };
                Ok((value.into(), ObjRef::NULL))
            }
            Core::PrimitiveClass => {
                let units = self.units(arguments.first().map_or(ObjRef::NULL, |a| a.1))?;
                let descriptor = match String::from_utf16_lossy(&units).as_str() {
                    "boolean" => "Z",
                    "byte" => "B",
                    "char" => "C",
                    "short" => "S",
                    "int" => "I",
                    "long" => "J",
                    "float" => "F",
                    "double" => "D",
                    _ => "V",
                };
                let found = self.vm().linker.load_class(Linker::BOOT, descriptor);
                let class = self.check(found)?;
                let prepared = self.vm().prepare(class);
                let object = self.check(prepared)?;
                Ok((object.0.into(), object))
            }
            // Nilai bawaan dari pemanggil: tidak ada system property.
            //
            // shortcut: juga dipakai `getInnerClassFlags`, karena anotasi `InnerClass` belum
            // dibaca; perlu saat aplikasi memakai `getModifiers` pada kelas dalam.
            Core::SecondArgument => Ok((word(1).into(), ObjRef::NULL)),
            Core::Referent => {
                let offset = self.boot_field(
                    "Ljava/lang/ref/Reference;",
                    "referent",
                    "Ljava/lang/Object;",
                )?;
                let referent = ObjRef(self.vm().read_raw(object(0), offset, b'L') as u32);
                Ok((referent.0.into(), referent))
            }
            Core::RefersTo => {
                let offset = self.boot_field(
                    "Ljava/lang/ref/Reference;",
                    "referent",
                    "Ljava/lang/Object;",
                )?;
                let referent = self.vm().read_raw(object(0), offset, b'L') as u32;
                Ok(((referent == object(1).0).into(), ObjRef::NULL))
            }
            Core::Backtrace => {
                let created = self.backtrace();
                let trace = self.check(created)?;
                Ok((trace.0.into(), trace))
            }
            // shortcut: anotasi `InnerClass` belum dibaca; namanya ditebak dari pola `javac`
            // (`Luar$Dalam`, `Luar$1Lokal`, `Luar$1` untuk anonim).
            Core::SimpleName => {
                let class = self.represented(object(0))?;
                let descriptor = self.vm().linker.descriptor(class);
                let name = descriptor.trim_start_matches('L').trim_end_matches(';');
                let name = name.rsplit('/').next().unwrap_or(name);
                let simple = match name.rsplit_once('$') {
                    Some((_, inner)) => inner.trim_start_matches(|c: char| c.is_ascii_digit()),
                    None => name,
                };
                self.string_result(&simple.encode_utf16().collect::<Vec<_>>())
            }
            Core::MultiArray => self.multi_array(object(0), object(1)),
            // shortcut: kategori Unicode milik Rust, sedikit berbeda dari Java di luar ASCII.
            Core::IsDigit
            | Core::IsLetter
            | Core::IsLetterOrDigit
            | Core::IsLowerCase
            | Core::IsUpperCase
            | Core::IsWhitespace => {
                let c = char::from_u32(word(0)).unwrap_or('\0');
                let result = match native {
                    Core::IsDigit => c.is_numeric(),
                    Core::IsLetter => c.is_alphabetic(),
                    Core::IsLetterOrDigit => c.is_alphanumeric(),
                    Core::IsLowerCase => c.is_lowercase(),
                    Core::IsUpperCase => c.is_uppercase(),
                    // Java tidak menganggap spasi tanpa pemisahan sebagai whitespace.
                    _ => {
                        matches!(c, '\x1c'..='\x1f')
                            || (c.is_whitespace()
                                && !matches!(c, '\u{85}' | '\u{a0}' | '\u{2007}' | '\u{202f}'))
                    }
                };
                Ok((result.into(), ObjRef::NULL))
            }
            Core::CharType => Ok((char_type(word(0)).into(), ObjRef::NULL)),
            Core::Directionality => Ok((directionality(word(0)).into(), ObjRef::NULL)),
            Core::ToLowerCase | Core::ToUpperCase => {
                // Hanya pemetaan satu karakter, seperti `Character.toUpperCase`.
                let mapped = char::from_u32(word(0)).and_then(|c| {
                    let mut mapped: Vec<char> = if matches!(native, Core::ToUpperCase) {
                        c.to_uppercase().collect()
                    } else {
                        c.to_lowercase().collect()
                    };
                    (mapped.len() == 1).then(|| mapped.remove(0) as u32)
                });
                Ok((mapped.unwrap_or(word(0)).into(), ObjRef::NULL))
            }
            Core::Digit => {
                let radix = word(1).clamp(2, 36);
                let digit = char::from_u32(word(0)).and_then(|c| c.to_digit(radix));
                let value = digit.map_or(-1, |digit| digit as i32);
                Ok((u64::from(value as u32), ObjRef::NULL))
            }
            Core::ExtData => {
                const EXT: &str = "Ldalvik/system/ClassExt;";
                let created = self.new_struct(EXT, &[])?;
                let offset = self.boot_field("Ljava/lang/Class;", "extData", EXT)?;
                self.vm()
                    .write_raw(object(0), offset, b'L', created.1.0.into());
                Ok(created)
            }
            Core::Nothing => Ok((0, ObjRef::NULL)),
            Core::Compare => {
                let this = self.units(object(0))?;
                let other = self.units(object(1))?;
                // Selisih unit pertama yang beda, kalau tidak ada selisih panjang.
                let differs = this.iter().zip(&other).find(|(a, b)| a != b);
                let result = match differs {
                    Some((&a, &b)) => i32::from(a) - i32::from(b),
                    None => this.len() as i32 - other.len() as i32,
                };
                Ok((u64::from(result as u32), ObjRef::NULL))
            }
            Core::Concat => {
                let mut units = self.units(object(0))?;
                units.extend(self.units(object(1))?);
                self.string_result(&units)
            }
            // Batasnya sudah diperiksa pemanggil di `String`, tapi tetap tidak dipercaya.
            Core::Substring => {
                let units = self.units(object(0))?;
                let start = word(1) as usize;
                let end = start.saturating_add(word(2) as usize);
                let Some(part) = units.get(start..end) else {
                    return Err(self.throw("Ljava/lang/StringIndexOutOfBoundsException;", None));
                };
                self.string_result(part)
            }
            Core::ToChars => {
                let units = self.units(object(0))?;
                let loaded = self.vm().linker.load_class(Linker::BOOT, "[C");
                let class = self.check(loaded)?;
                let created = self.vm().scope(|vm| {
                    let array = vm.new_array(class, units.len() as i32)?;
                    let array = vm.deref(array);
                    for (index, &unit) in (0..).zip(&units) {
                        let (offset, ty) = vm.element(array, index)?;
                        vm.write_raw(array, offset, ty, unit.into());
                    }
                    Ok::<_, VmError>(array)
                });
                let array = self.check(created)?;
                Ok((array.0.into(), array))
            }
            Core::GetChars => {
                let units = self.units(object(0))?;
                let Some(part) = units.get(word(1) as usize..word(2) as usize) else {
                    return Err(self.throw("Ljava/lang/StringIndexOutOfBoundsException;", None));
                };
                let (buffer, at) = (object(3), word(4) as i32);
                for (index, &unit) in (0..).zip(part) {
                    let slot = self.vm().element(buffer, at.saturating_add(index));
                    let (offset, ty) = self.check(slot)?;
                    self.vm().write_raw(buffer, offset, ty, unit.into());
                }
                Ok((0, ObjRef::NULL))
            }
            // Argumen: string, `byte[]` tujuan, dan posisi dalam byte.
            Core::FillLatin1 | Core::FillUtf16 => {
                let units = self.units(object(0))?;
                let wide = matches!(native, Core::FillUtf16);
                let bytes: Vec<u8> = if wide {
                    units.iter().flat_map(|unit| unit.to_le_bytes()).collect()
                } else {
                    units.iter().map(|&unit| unit as u8).collect()
                };
                // Posisinya sudah dalam byte, juga untuk UTF-16.
                let at = word(2) as i32;
                let buffer = object(1);
                if buffer.is_null() {
                    return Err(self.raise(VmError::NullPointer));
                }
                for (index, &byte) in (0..).zip(&bytes) {
                    let slot = self.vm().element(buffer, at.saturating_add(index));
                    let (offset, ty) = self.check(slot)?;
                    self.vm().write_raw(buffer, offset, ty, byte.into());
                }
                Ok((0, ObjRef::NULL))
            }
            Core::Replace => {
                let mut units = self.units(object(0))?;
                for unit in &mut units {
                    if u32::from(*unit) == word(1) {
                        *unit = word(2) as u16;
                    }
                }
                self.string_result(&units)
            }
            Core::Repeat => {
                let units = self.units(object(0))?;
                let total = units.len().checked_mul(word(1) as usize);
                if total.is_none_or(|total| total > i32::MAX as usize >> 1) {
                    return Err(self.raise(VmError::OutOfMemory));
                }
                self.string_result(&units.repeat(word(1) as usize))
            }
            Core::Constant(value) => Ok((value.into(), ObjRef::NULL)),
            Core::Get(_) | Core::Put(_) | Core::Cas(_) if target.is_null() => {
                // shortcut: alamat mentah (objek null) belum didukung; butuh memori native.
                Err(self.raise(VmError::NullPointer))
            }
            // ART tidak memeriksa ini dan bisa crash; VM menolaknya supaya objek lain tidak rusak.
            // shortcut: menulis angka ke slot referensi di dalam objek tetap tidak dicegah.
            Core::Get(ty) | Core::Put(ty) | Core::Cas(ty)
                if !self.vm().in_bounds(target, long(2), width(ty)) =>
            {
                let message = format!("offset Unsafe {} di luar objek", long(2) as i64);
                Err(self.throw("Ljava/lang/IllegalArgumentException;", Some(message)))
            }
            Core::Get(ty) => {
                let bits = self.vm().read_raw(target, long(2) as u32, ty);
                let object = if ty == b'L' {
                    ObjRef(bits as u32)
                } else {
                    ObjRef::NULL
                };
                Ok((bits, object))
            }
            Core::Put(ty) => {
                let bits = if matches!(ty, b'J' | b'D') {
                    long(4)
                } else {
                    word(4).into()
                };
                self.vm().write_raw(target, long(2) as u32, ty, bits);
                Ok((0, ObjRef::NULL))
            }
            Core::Cas(ty) => {
                let (expected, new) = if ty == b'J' {
                    (long(4), long(6))
                } else {
                    (word(4).into(), word(5).into())
                };
                let offset = long(2) as u32;
                // Atomik karena hanya satu thread VM yang berjalan pada satu waktu.
                let equal = self.vm().read_raw(target, offset, ty) == expected;
                if equal {
                    self.vm().write_raw(target, offset, ty, new);
                }
                Ok((equal.into(), ObjRef::NULL))
            }
            Core::CallerOfCaller => {
                // Native tidak punya frame: paling atas `getCallerClass`, lalu method yang
                // memanggilnya, lalu pemanggil yang dicari.
                let method = self.stack().frames.iter().rev().nth(2).map(|f| f.method);
                let Some(method) = method else {
                    return Ok((0, ObjRef::NULL));
                };
                let class = self.vm().linker.method(method).class;
                let prepared = self.vm().prepare(class);
                let object = self.check(prepared)?;
                Ok((object.0.into(), object))
            }
            Core::ForName => {
                let units = self.units(arguments.first().map_or(ObjRef::NULL, |a| a.1))?;
                let name = String::from_utf16_lossy(&units);
                let binary = name.replace('.', "/");
                let descriptor = if name.starts_with('[') {
                    binary
                } else {
                    format!("L{binary};")
                };
                // shortcut: belum ada objek `ClassLoader` per loader; yang bukan null dianggap
                // loader aplikasi, yang juga melihat kelas boot. Cukup selama hanya ada dua.
                let loader = if arguments.get(2).is_none_or(|a| a.1.is_null()) {
                    Linker::BOOT
                } else {
                    self.vm().linker.newest_loader()
                };
                let found = self.vm().linker.load_class(loader, &descriptor);
                let class = match found {
                    Ok(class) => class,
                    Err(_) => {
                        return Err(self.throw("Ljava/lang/ClassNotFoundException;", Some(name)));
                    }
                };
                if arguments.get(1).is_some_and(|a| a.0 != 0) {
                    self.ensure_initialized(class)?;
                }
                let prepared = self.vm().prepare(class);
                let object = self.check(prepared)?;
                Ok((object.0.into(), object))
            }
        }
    }
}

fn nested(vm: &mut Vm<'_>, classes: &[ClassId], sizes: &[i32]) -> Result<Handle, VmError> {
    let (Some((&class, inner)), Some((&size, rest))) = (classes.split_last(), sizes.split_first())
    else {
        return Err(VmError::Invalid("dimensi array tidak cocok"));
    };
    let array = vm.new_array(class, size)?;
    if !rest.is_empty() {
        for index in 0..size {
            let element = nested(vm, inner, rest)?;
            vm.array_set(array, index, Value::Reference(element))?;
        }
    }
    Ok(array)
}

/// Lebar field bertipe `ty` di heap, dalam byte.
fn width(ty: u8) -> u64 {
    match ty {
        b'Z' | b'B' => 1,
        b'C' | b'S' => 2,
        b'J' | b'D' => 8,
        _ => 4,
    }
}

/// Konstanta `java.lang.Character` untuk kategori umum Unicode.
fn char_type(code: u32) -> u8 {
    use unicode_general_category::GeneralCategory as Category;
    let Some(c) = char::from_u32(code) else {
        // `SURROGATE`, atau `UNASSIGNED` di luar Unicode.
        return if code <= 0xDFFF { 19 } else { 0 };
    };
    match unicode_general_category::get_general_category(c) {
        Category::UppercaseLetter => 1,
        Category::LowercaseLetter => 2,
        Category::TitlecaseLetter => 3,
        Category::ModifierLetter => 4,
        Category::OtherLetter => 5,
        Category::NonspacingMark => 6,
        Category::EnclosingMark => 7,
        Category::SpacingMark => 8,
        Category::DecimalNumber => 9,
        Category::LetterNumber => 10,
        Category::OtherNumber => 11,
        Category::SpaceSeparator => 12,
        Category::LineSeparator => 13,
        Category::ParagraphSeparator => 14,
        Category::Control => 15,
        Category::Format => 16,
        Category::PrivateUse => 18,
        Category::Surrogate => 19,
        Category::DashPunctuation => 20,
        Category::OpenPunctuation => 21,
        Category::ClosePunctuation => 22,
        Category::ConnectorPunctuation => 23,
        Category::OtherPunctuation => 24,
        Category::MathSymbol => 25,
        Category::CurrencySymbol => 26,
        Category::ModifierSymbol => 27,
        Category::OtherSymbol => 28,
        Category::InitialPunctuation => 29,
        Category::FinalPunctuation => 30,
        _ => 0,
    }
}

/// Konstanta `Character.DIRECTIONALITY_*`, kelas bidi Unicode.
fn directionality(code: u32) -> u8 {
    use unicode_bidi::BidiClass::*;
    match unicode_bidi::bidi_class(char::from_u32(code).unwrap_or('a')) {
        L => 0,
        R => 1,
        AL => 2,
        EN => 3,
        ES => 4,
        ET => 5,
        AN => 6,
        CS => 7,
        NSM => 8,
        BN => 9,
        B => 10,
        S => 11,
        WS => 12,
        ON => 13,
        LRE => 14,
        LRO => 15,
        RLE => 16,
        RLO => 17,
        PDF => 18,
        LRI => 19,
        RLI => 20,
        FSI => 21,
        PDI => 22,
    }
}
