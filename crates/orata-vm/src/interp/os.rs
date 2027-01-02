//! Lapisan OS milik `core-libart` (P2-03): `VMRuntime`, `libcore.io.Linux`, dan versi ICU.
//!
//! shortcut: hanya yang dipakai saat boot dan untuk stdin/stdout/stderr; file sungguhan
//! butuh pemetaan path di sandbox.

use std::io::Write;

use super::Exec;
use super::thread::Cx;
use crate::heap::ObjRef;
use crate::linker::Linker;
use crate::vm::VmError;

#[derive(Debug, Clone, Copy)]
pub(super) enum Os {
    Text(&'static str),
    Number(u32),
    /// `null`, atau method `void` yang tidak perlu berbuat apa-apa.
    Nothing,
    NoProperties,
    Uname,
    Passwd,
    Write,
    Log,
    StringFromBytes,
    StringFromChars,
    StringFromString,
    StringFromUtf8,
    StringFromUtf16,
}

pub(super) const NATIVES: &[(&str, Os)] = &[
    (
        "Ldalvik/system/VMRuntime;.bootClassPath:()Ljava/lang/String;",
        Os::Text(""),
    ),
    (
        "Ldalvik/system/VMRuntime;.classPath:()Ljava/lang/String;",
        Os::Text("."),
    ),
    (
        "Ldalvik/system/VMRuntime;.vmVersion:()Ljava/lang/String;",
        Os::Text("2.1.0"),
    ),
    (
        "Ldalvik/system/VMRuntime;.vmLibrary:()Ljava/lang/String;",
        Os::Text("libart.so"),
    ),
    (
        "Ldalvik/system/VMRuntime;.properties:()[Ljava/lang/String;",
        Os::NoProperties,
    ),
    (
        "Ljava/lang/System;.specialProperties:()[Ljava/lang/String;",
        Os::NoProperties,
    ),
    (
        "Ljava/lang/System;.log:(CLjava/lang/String;Ljava/lang/Throwable;)V",
        Os::Log,
    ),
    // shortcut: versi ICU dikosongkan sampai ICU sungguhan ada.
    (
        "Llibcore/icu/ICU;.getIcuVersion:()Ljava/lang/String;",
        Os::Text(""),
    ),
    (
        "Llibcore/icu/ICU;.getUnicodeVersion:()Ljava/lang/String;",
        Os::Text(""),
    ),
    (
        "Llibcore/icu/ICU;.getCldrVersion:()Ljava/lang/String;",
        Os::Text(""),
    ),
    (
        "Llibcore/io/Linux;.getenv:(Ljava/lang/String;)Ljava/lang/String;",
        Os::Nothing,
    ),
    (
        "Ljava/lang/StringFactory;.newStringFromBytes:([BIII)Ljava/lang/String;",
        Os::StringFromBytes,
    ),
    (
        "Ljava/lang/StringFactory;.newStringFromChars:(II[C)Ljava/lang/String;",
        Os::StringFromChars,
    ),
    (
        "Ljava/lang/StringFactory;.newStringFromString:(Ljava/lang/String;)Ljava/lang/String;",
        Os::StringFromString,
    ),
    (
        "Ljava/lang/StringFactory;.newStringFromUtf8Bytes:([BII)Ljava/lang/String;",
        Os::StringFromUtf8,
    ),
    (
        "Ljava/lang/StringFactory;.newStringFromUtf16Bytes:([BII)Ljava/lang/String;",
        Os::StringFromUtf16,
    ),
    ("Ljava/io/FileDescriptor;.getAppend:(I)Z", Os::Number(0)),
    // Alokasi native tidak dipantau; interval besar supaya GC tidak pernah diberi tahu.
    (
        "Ldalvik/system/VMRuntime;.getNotifyNativeInterval:()I",
        Os::Number(i32::MAX as u32),
    ),
    (
        "Ldalvik/system/VMRuntime;.registerNativeAllocation:(J)V",
        Os::Nothing,
    ),
    ("Llibcore/io/Linux;.nativeGetuid:()I", Os::Number(10000)),
    (
        "Llibcore/io/Linux;.getpwuid:(I)Landroid/system/StructPasswd;",
        Os::Passwd,
    ),
    (
        "Llibcore/io/Linux;.uname:()Landroid/system/StructUtsname;",
        Os::Uname,
    ),
    (
        "Llibcore/io/Linux;.writeBytes:(Ljava/io/FileDescriptor;Ljava/lang/Object;II)I",
        Os::Write,
    ),
    // shortcut: semua `sysconf` menjawab 1 karena konstantanya masih 0. Jawaban itu benar
    // untuk jumlah prosesor (VM menjalankan satu thread pada satu waktu), satu-satunya yang
    // dipanggil saat boot.
    ("Llibcore/io/Linux;.sysconf:(I)J", Os::Number(1)),
];

impl Cx<'_, '_, '_, '_> {
    pub(super) fn os_native(
        &mut self,
        native: Os,
        arguments: &[(u32, ObjRef)],
    ) -> Exec<(u64, ObjRef)> {
        let word = |at: usize| arguments.get(at).map_or(0, |a| a.0);
        let object = |at: usize| arguments.get(at).map_or(ObjRef::NULL, |a| a.1);
        match native {
            Os::Nothing => Ok((0, ObjRef::NULL)),
            Os::Number(value) => Ok((value.into(), ObjRef::NULL)),
            Os::Text(text) => self.string_result(&text.encode_utf16().collect::<Vec<_>>()),
            Os::NoProperties => {
                let loaded = self
                    .vm()
                    .linker
                    .load_class(Linker::BOOT, "[Ljava/lang/String;");
                let class = self.check(loaded)?;
                let created = self.vm().scope(|vm| {
                    let array = vm.new_array(class, 0)?;
                    Ok::<_, VmError>(vm.deref(array))
                });
                let array = self.check(created)?;
                Ok((array.0.into(), array))
            }
            Os::Uname => self.new_struct(
                "Landroid/system/StructUtsname;",
                &[
                    ("sysname", "Linux"),
                    ("nodename", "localhost"),
                    ("release", "6.6.0"),
                    ("version", "#1"),
                    ("machine", "x86_64"),
                ],
            ),
            Os::Passwd => self.new_struct("Landroid/system/StructPasswd;", &[("pw_name", "u0_a0")]),
            // Argumen: 0 `Linux`, 1 `FileDescriptor`, 2 buffer, 3 offset, 4 jumlah.
            Os::Write => {
                let bytes = self.byte_range(object(2), word(3) as i32, word(4) as i32)?;
                let field = self.boot_field("Ljava/io/FileDescriptor;", "descriptor", "I")?;
                if object(1).is_null() {
                    return Err(self.raise(VmError::NullPointer));
                }
                // Pipa yang ditutup pembaca bukan kesalahan program.
                let _ = match self.vm().read_raw(object(1), field, b'I') {
                    1 => std::io::stdout().write_all(&bytes),
                    2 => std::io::stderr().write_all(&bytes),
                    _ => return Err(self.throw("Ljava/lang/UnsupportedOperationException;", None)),
                };
                Ok((bytes.len() as u64, ObjRef::NULL))
            }
            // Keduanya static: argumennya mulai dari posisi 0.
            Os::StringFromBytes => {
                let bytes = self.byte_range(object(0), word(2) as i32, word(3) as i32)?;
                let high = (word(1) as u16) << 8;
                let units: Vec<u16> = bytes.iter().map(|&b| high | u16::from(b)).collect();
                self.string_result(&units)
            }
            Os::StringFromUtf8 => {
                let bytes = self.byte_range(object(0), word(1) as i32, word(2) as i32)?;
                // shortcut: urutan tidak sah diganti U+FFFD menurut aturan Rust, yang untuk
                // sebagian kasus beda jumlah dengan decoder ART.
                let text = String::from_utf8_lossy(&bytes);
                self.string_result(&text.encode_utf16().collect::<Vec<_>>())
            }
            Os::StringFromUtf16 => {
                // Argumen ketiga jumlah karakter, bukan byte.
                let count = (word(2) as i32).checked_mul(2).unwrap_or(-1);
                let bytes = self.byte_range(object(0), word(1) as i32, count)?;
                let units: Vec<u16> = bytes
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|&pair| u16::from_le_bytes(pair))
                    .collect();
                self.string_result(&units)
            }
            Os::StringFromChars => {
                let (offset, count, data) = (word(0) as i32, word(1) as i32, object(2));
                if data.is_null() {
                    return Err(self.raise(VmError::NullPointer));
                }
                let mut units = Vec::new();
                for index in 0..count.max(0) {
                    let slot = self.vm().element(data, offset.saturating_add(index));
                    let (at, ty) = self.check(slot)?;
                    units.push(self.vm().read_raw(data, at, ty) as u16);
                }
                self.string_result(&units)
            }
            Os::StringFromString => {
                let units = self.units(object(0))?;
                self.string_result(&units)
            }
            Os::Log => {
                if !object(1).is_null() {
                    let message = String::from_utf16_lossy(&self.units(object(1))?);
                    eprintln!("System.log: {message}");
                }
                Ok((0, ObjRef::NULL))
            }
        }
    }

    /// Isi `byte[]` dari `offset` sebanyak `count`.
    ///
    /// shortcut: `ByteBuffer` langsung belum didukung.
    fn byte_range(&mut self, array: ObjRef, offset: i32, count: i32) -> Exec<Vec<u8>> {
        if array.is_null() {
            return Err(self.raise(VmError::NullPointer));
        }
        let class = self.class_of(array);
        if self.vm().linker.descriptor(class) != "[B" {
            return Err(self.throw("Ljava/lang/UnsupportedOperationException;", None));
        }
        let length = self.vm().array_length_of(array) as i64;
        if offset < 0 || count < 0 || i64::from(offset) + i64::from(count) > length {
            return Err(self.throw("Ljava/lang/ArrayIndexOutOfBoundsException;", None));
        }
        let mut bytes = Vec::with_capacity(count as usize);
        for index in offset..offset + count {
            let slot = self.vm().element(array, index);
            let (at, ty) = self.check(slot)?;
            bytes.push(self.vm().read_raw(array, at, ty) as u8);
        }
        Ok(bytes)
    }

    /// Objek tanpa menjalankan constructor-nya, dengan field `String` yang diisi.
    pub(super) fn new_struct(
        &mut self,
        class: &str,
        fields: &[(&str, &str)],
    ) -> Exec<(u64, ObjRef)> {
        let id = self.boot_class(class)?;
        self.ensure_initialized(id)?;
        let created = self.vm().scope(|vm| {
            let object = vm.new_object(id)?;
            Ok::<_, VmError>(vm.deref(object))
        });
        let object = self.check(created)?;
        // `result` adalah root, jadi objek hidup selama string-nya dibuat.
        self.stack().result = (0, object);
        for &(name, value) in fields {
            let offset = self.boot_field(class, name, "Ljava/lang/String;")?;
            let (_, string) = self.string_result(&value.encode_utf16().collect::<Vec<_>>())?;
            self.vm().write_raw(object, offset, b'L', string.0.into());
        }
        Ok((object.0.into(), object))
    }
}
