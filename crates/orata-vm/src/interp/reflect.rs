//! `java.lang.reflect` milik `core-oj` (P2-03). Objek `Constructor` dan `Method` menyimpan
//! nomor method VM di field `artMethod`.

use super::handles::widen;
use super::thread::Cx;
use super::{Exec, Unwind};
use crate::InvokeKind;
use crate::class::{ClassId, FieldRef, MethodRef};
use crate::heap::ObjRef;
use crate::linker::Linker;
use crate::vm::{Value, VmError};

const EXECUTABLE: &str = "Ljava/lang/reflect/Executable;";
const CLASS: &str = "Ljava/lang/Class;";

#[derive(Debug, Clone, Copy)]
pub(super) enum Reflect {
    DeclaredConstructor,
    DeclaredMethod,
    DeclaredField,
    DeclaredFields,
    ParameterTypes,
    FieldName,
    ArtField,
    Invoke,
}

pub(super) const NATIVES: &[(&str, Reflect)] = &[
    (
        "Ljava/lang/Class;.getDeclaredConstructorInternal:([Ljava/lang/Class;)Ljava/lang/reflect/Constructor;",
        Reflect::DeclaredConstructor,
    ),
    (
        "Ljava/lang/Class;.getDeclaredMethodInternal:(Ljava/lang/String;[Ljava/lang/Class;)Ljava/lang/reflect/Method;",
        Reflect::DeclaredMethod,
    ),
    (
        "Ljava/lang/Class;.getDeclaredField:(Ljava/lang/String;)Ljava/lang/reflect/Field;",
        Reflect::DeclaredField,
    ),
    (
        "Ljava/lang/Class;.getDeclaredFields:()[Ljava/lang/reflect/Field;",
        Reflect::DeclaredFields,
    ),
    (
        "Ljava/lang/reflect/Executable;.getParameterTypesInternal:()[Ljava/lang/Class;",
        Reflect::ParameterTypes,
    ),
    (
        "Ljava/lang/reflect/Field;.getNameInternal:()Ljava/lang/String;",
        Reflect::FieldName,
    ),
    (
        "Ljava/lang/reflect/Field;.getArtField:()J",
        Reflect::ArtField,
    ),
    (
        "Ljava/lang/reflect/Method;.invoke:(Ljava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;",
        Reflect::Invoke,
    ),
];

/// Kelas pembungkus tiap tipe primitif.
const BOXES: &[(u8, &str)] = &[
    (b'Z', "Ljava/lang/Boolean;"),
    (b'B', "Ljava/lang/Byte;"),
    (b'C', "Ljava/lang/Character;"),
    (b'S', "Ljava/lang/Short;"),
    (b'I', "Ljava/lang/Integer;"),
    (b'J', "Ljava/lang/Long;"),
    (b'F', "Ljava/lang/Float;"),
    (b'D', "Ljava/lang/Double;"),
];

/// Descriptor tiap parameter di prototipe, misalnya `([BI)V` menjadi `[B` dan `I`.
fn parameters(proto: &[u8]) -> Vec<&[u8]> {
    let mut rest = proto.strip_prefix(b"(").unwrap_or_default();
    let mut found = Vec::new();
    while rest.first().is_some_and(|&byte| byte != b')') {
        let mut end = rest.iter().take_while(|&&byte| byte == b'[').count();
        if rest.get(end) == Some(&b'L') {
            end += rest[end..].iter().take_while(|&&byte| byte != b';').count();
        }
        let (one, tail) = rest.split_at((end + 1).min(rest.len()));
        found.push(one);
        rest = tail;
    }
    found
}

impl Cx<'_, '_, '_, '_> {
    pub(super) fn reflect_native(
        &mut self,
        native: Reflect,
        arguments: &[(u32, ObjRef)],
    ) -> Exec<(u64, ObjRef)> {
        let object = |at: usize| arguments.get(at).map_or(ObjRef::NULL, |a| a.1);
        let found = match native {
            Reflect::DeclaredConstructor => {
                let class = self.represented(object(0))?;
                self.find_executable(class, "<init>", object(1))?
                    .map_or(Ok(ObjRef::NULL), |method| {
                        self.new_executable("Ljava/lang/reflect/Constructor;", method)
                    })?
            }
            Reflect::DeclaredMethod => {
                let class = self.represented(object(0))?;
                let name = String::from_utf16_lossy(&self.units(object(1))?);
                // `<init>` dan `<clinit>` bukan method.
                let found = if name.starts_with('<') {
                    None
                } else {
                    self.find_executable(class, &name, object(2))?
                };
                found.map_or(Ok(ObjRef::NULL), |method| {
                    self.new_executable("Ljava/lang/reflect/Method;", method)
                })?
            }
            Reflect::DeclaredField => {
                let class = self.represented(object(0))?;
                let name = String::from_utf16_lossy(&self.units(object(1))?);
                let linker = &self.vm().linker;
                let field = linker.class(class).fields.iter().copied().find(|&field| {
                    linker.field(field).class == class && linker.field_name(field) == name
                });
                match field {
                    Some(field) => self.new_field(field)?,
                    None => {
                        return Err(self.throw("Ljava/lang/NoSuchFieldException;", Some(name)));
                    }
                }
            }
            // "ArtField" bagi VM ini adalah nomor field.
            Reflect::ArtField => {
                let offset = self.boot_field("Ljava/lang/reflect/Field;", "artFieldIndex", "I")?;
                let index = self.vm().read_raw(object(0), offset, b'I');
                return Ok((index, ObjRef::NULL));
            }
            Reflect::Invoke => self.invoke_reflected(object(0), object(1), object(2))?,
            Reflect::DeclaredFields => {
                let class = self.represented(object(0))?;
                self.declared_fields(class)?
            }
            Reflect::FieldName => {
                let offset = self.boot_field("Ljava/lang/reflect/Field;", "artFieldIndex", "I")?;
                let field = FieldRef(self.vm().read_raw(object(0), offset, b'I') as u32);
                let name = self.vm().linker.field_name(field);
                return self.string_result(&name.encode_utf16().collect::<Vec<_>>());
            }
            Reflect::ParameterTypes => {
                let method = self.executable_method(object(0))?;
                let types = self.parameter_classes(method)?;
                self.class_array(&types)?
            }
        };
        Ok((found.0.into(), found))
    }

    /// Method milik `class` sendiri dengan nama dan parameter yang sama.
    ///
    /// shortcut: kalau hanya beda tipe hasil (bridge), yang pertama di DEX yang dipakai; ART
    /// memilih yang bukan synthetic.
    fn find_executable(
        &mut self,
        class: ClassId,
        name: &str,
        types: ObjRef,
    ) -> Exec<Option<MethodRef>> {
        let mut wanted = Vec::new();
        if !types.is_null() {
            for index in 0..self.vm().array_length_of(types) {
                let slot = self.vm().element(types, index as i32);
                let (offset, ty) = self.check(slot)?;
                let element = ObjRef(self.vm().read_raw(types, offset, ty) as u32);
                wanted.push(self.represented(element)?);
            }
        }
        let candidates = self.vm().linker.class(class).methods.clone();
        for method in candidates {
            let linker = &self.vm().linker;
            if linker.simple_name(method) != name
                || parameters(linker.proto(method)).len() != wanted.len()
                || linker.method(method).class != class
            {
                continue;
            }
            if self.parameter_classes(method)? == wanted {
                return Ok(Some(method));
            }
        }
        Ok(None)
    }

    fn parameter_classes(&mut self, method: MethodRef) -> Exec<Vec<ClassId>> {
        let linker = &self.vm().linker;
        let loader = linker.class(linker.method(method).class).loader;
        let proto = linker.proto(method).to_vec();
        parameters(&proto)
            .into_iter()
            .map(|descriptor| {
                let loaded = self.vm().linker.load(loader, descriptor);
                self.check(loaded)
            })
            .collect()
    }

    fn class_array(&mut self, classes: &[ClassId]) -> Exec<ObjRef> {
        let loaded = self
            .vm()
            .linker
            .load_class(Linker::BOOT, "[Ljava/lang/Class;");
        let array_class = self.check(loaded)?;
        let created = self.vm().scope(|vm| {
            let array = vm.new_array(array_class, classes.len() as i32)?;
            for (index, &class) in (0..).zip(classes) {
                let class = vm.class_object(class)?;
                vm.array_set(array, index, Value::Reference(class))?;
            }
            Ok::<_, VmError>(vm.deref(array))
        });
        self.check(created)
    }

    fn new_executable(&mut self, class: &str, method: MethodRef) -> Exec<ObjRef> {
        let class = self.boot_class(class)?;
        self.ensure_initialized(class)?;
        let art_method = self.boot_field(EXECUTABLE, "artMethod", "J")?;
        let declaring = self.boot_field(EXECUTABLE, "declaringClass", CLASS)?;
        let access = self.boot_field(EXECUTABLE, "accessFlags", "I")?;
        let (owner, flags) = {
            let declared = self.vm().linker.method(method);
            (declared.class, declared.access_flags)
        };
        let created = self.vm().scope(|vm| {
            let owner = vm.class_object(owner)?;
            let owner = vm.deref(owner);
            let executable = vm.new_object(class)?;
            let executable = vm.deref(executable);
            vm.write_raw(executable, art_method, b'J', method.0.into());
            vm.write_raw(executable, declaring, b'L', owner.0.into());
            vm.write_raw(executable, access, b'I', flags.into());
            Ok::<_, VmError>(executable)
        });
        self.check(created)
    }

    /// `Method.invoke`: membuka bungkus argumen, memanggil, lalu membungkus hasilnya.
    ///
    /// shortcut: akses (`private` tanpa `setAccessible`) tidak diperiksa.
    fn invoke_reflected(
        &mut self,
        reflected: ObjRef,
        receiver: ObjRef,
        array: ObjRef,
    ) -> Exec<ObjRef> {
        let method = self.executable_method(reflected)?;
        let declared = self.vm().linker.method(method);
        let (owner, is_static) = (declared.class, declared.is_static());
        let proto = self.vm().linker.proto(method).to_vec();
        let wanted = parameters(&proto);
        let given = if array.is_null() {
            0
        } else {
            self.vm().array_length_of(array) as usize
        };
        if given != wanted.len() {
            return Err(self.illegal_argument("wrong number of arguments"));
        }
        let mut words = Vec::new();
        let target = if is_static {
            self.ensure_initialized(owner)?;
            method
        } else {
            if receiver.is_null() {
                return Err(self.raise(VmError::NullPointer));
            }
            let class = self.class_of(receiver);
            if !self.vm().linker.is_assignable(class, owner) {
                return Err(self.illegal_argument("object is not an instance of declaring class"));
            }
            words.push((receiver.0, receiver));
            let kind = if self.vm().linker.class(owner).is_interface() {
                InvokeKind::Interface
            } else if self.vm().linker.method(method).vtable_index.is_some() {
                InvokeKind::Virtual
            } else {
                InvokeKind::Direct
            };
            let selected = self.vm().linker.select_method(class, method, kind);
            self.check(selected)?
        };
        let types = self.parameter_classes(method)?;
        for (index, (descriptor, class)) in wanted.iter().zip(types).enumerate() {
            let slot = self.vm().element(array, index as i32);
            let (offset, ty) = self.check(slot)?;
            let value = ObjRef(self.vm().read_raw(array, offset, ty) as u32);
            let primitive = descriptor[0];
            if matches!(primitive, b'L' | b'[') {
                if !value.is_null() {
                    let actual = self.class_of(value);
                    if !self.vm().linker.is_assignable(actual, class) {
                        return Err(self.illegal_argument("argument type mismatch"));
                    }
                }
                words.push((value.0, value));
                continue;
            }
            let bits = self.unbox(value, primitive)?;
            words.push((bits as u32, ObjRef::NULL));
            if matches!(primitive, b'J' | b'D') {
                words.push(((bits >> 32) as u32, ObjRef::NULL));
            }
        }
        if self.call(target, &words) == Err(Unwind::Thrown) {
            return Err(self.invocation_target());
        }
        let (bits, result) = self.stack().result;
        let returned = proto
            .iter()
            .position(|&b| b == b')')
            .map_or(b'V', |at| proto[at + 1]);
        match returned {
            b'V' => Ok(ObjRef::NULL),
            b'L' | b'[' => Ok(result),
            primitive => self.boxed(primitive, bits),
        }
    }

    fn illegal_argument(&mut self, why: &str) -> Unwind {
        self.throw("Ljava/lang/IllegalArgumentException;", Some(why.to_owned()))
    }

    fn unbox(&mut self, value: ObjRef, wanted: u8) -> Exec<u64> {
        if value.is_null() {
            return Err(self.illegal_argument("argument type mismatch"));
        }
        let class = self.class_of(value);
        let name = self.vm().linker.descriptor(class);
        let Some(&(from, class)) = BOXES.iter().find(|(_, class)| *class == name) else {
            return Err(self.illegal_argument("argument type mismatch"));
        };
        let field = (from as char).to_string();
        let offset = self.boot_field(class, "value", &field)?;
        let bits = self.vm().read_raw(value, offset, from);
        widen(from, wanted, bits).ok_or_else(|| self.illegal_argument("argument type mismatch"))
    }

    fn boxed(&mut self, primitive: u8, bits: u64) -> Exec<ObjRef> {
        let Some(&(_, name)) = BOXES.iter().find(|(ty, _)| *ty == primitive) else {
            return self.verify_error("tipe hasil tidak dikenal");
        };
        let class = self.boot_class(name)?;
        self.ensure_initialized(class)?;
        let proto = format!("({}){name}", primitive as char);
        let found =
            self.vm()
                .linker
                .find_method(class, class, "valueOf", &proto, InvokeKind::Static);
        let value_of = self.check(found)?;
        let mut words = vec![(bits as u32, ObjRef::NULL)];
        if matches!(primitive, b'J' | b'D') {
            words.push(((bits >> 32) as u32, ObjRef::NULL));
        }
        self.call(value_of, &words)?;
        Ok(self.stack().result.1)
    }

    /// Bungkus exception yang sedang tertunda dengan `InvocationTargetException`.
    fn invocation_target(&mut self) -> Unwind {
        const WRAPPER: &str = "Ljava/lang/reflect/InvocationTargetException;";
        // Dijaga di `caught` selama pembungkusnya dialokasikan.
        let thrown = self.stack().exception;
        self.stack().caught = thrown;
        self.throw(WRAPPER, None);
        let wrapper = self.stack().exception;
        let cause = std::mem::take(&mut self.stack().caught);
        match self.boot_field(WRAPPER, "target", "Ljava/lang/Throwable;") {
            Ok(offset) => {
                self.vm().write_raw(wrapper, offset, b'L', cause.0.into());
                Unwind::Thrown
            }
            Err(unwind) => unwind,
        }
    }

    fn declared_fields(&mut self, class: ClassId) -> Exec<ObjRef> {
        let linker = &self.vm().linker;
        let mut fields = linker.class(class).fields.clone();
        fields.retain(|&field| linker.field(field).class == class);
        // Inisialisasi dulu: sesudah array dibuat tidak boleh ada kode Java yang jalan.
        let element = self.boot_class("Ljava/lang/reflect/Field;")?;
        self.ensure_initialized(element)?;
        let array_class = self.boot_class("[Ljava/lang/reflect/Field;")?;
        let created = self.vm().scope(|vm| {
            let array = vm.new_array(array_class, fields.len() as i32)?;
            Ok::<_, VmError>(vm.deref(array))
        });
        let array = self.check(created)?;
        // `result` adalah root, jadi array hidup selama isinya dibuat.
        self.stack().result = (0, array);
        for (index, field) in (0..).zip(fields) {
            let reflected = self.new_field(field)?;
            let slot = self.vm().element(array, index);
            let (offset, ty) = self.check(slot)?;
            self.vm().write_raw(array, offset, ty, reflected.0.into());
        }
        Ok(array)
    }

    /// Objek `Field`. `offset`-nya bisa langsung dipakai `Unsafe`: untuk field static
    /// dihitung dari objek `Class` pemiliknya.
    fn new_field(&mut self, field: FieldRef) -> Exec<ObjRef> {
        const FIELD: &str = "Ljava/lang/reflect/Field;";
        let class = self.boot_class(FIELD)?;
        self.ensure_initialized(class)?;
        let access = self.boot_field(FIELD, "accessFlags", "I")?;
        let declaring = self.boot_field(FIELD, "declaringClass", CLASS)?;
        let index = self.boot_field(FIELD, "artFieldIndex", "I")?;
        let offset = self.boot_field(FIELD, "offset", "I")?;
        let type_offset = self.boot_field(FIELD, "type", CLASS)?;
        let linker = &self.vm().linker;
        let declared = linker.field(field);
        let (owner, flags, is_static) =
            (declared.class, declared.access_flags, declared.is_static());
        let mut position = declared.offset;
        let descriptor = linker.field_type(field).to_vec();
        let loader = linker.class(owner).loader;
        let loaded = self.vm().linker.load(loader, &descriptor);
        let ty = self.check(loaded)?;
        if is_static {
            let found = self.vm().static_field(field);
            position = self.check(found)?.1;
        }
        let created = self.vm().scope(|vm| {
            let owner = vm.class_object(owner)?;
            let owner = vm.deref(owner);
            let ty = vm.class_object(ty)?;
            let ty = vm.deref(ty);
            let reflected = vm.new_object(class)?;
            let reflected = vm.deref(reflected);
            vm.write_raw(reflected, access, b'I', flags.into());
            vm.write_raw(reflected, declaring, b'L', owner.0.into());
            vm.write_raw(reflected, index, b'I', field.0.into());
            vm.write_raw(reflected, offset, b'I', position.into());
            vm.write_raw(reflected, type_offset, b'L', ty.0.into());
            Ok::<_, VmError>(reflected)
        });
        self.check(created)
    }

    /// Method di balik sebuah objek `Constructor` atau `Method`.
    fn executable_method(&mut self, executable: ObjRef) -> Exec<MethodRef> {
        let offset = self.boot_field(EXECUTABLE, "artMethod", "J")?;
        // shortcut: nilainya dipercaya; aplikasi yang mengubah `artMethod` lewat `Unsafe`
        // bisa menunjuk method lain.
        Ok(MethodRef(
            self.vm().read_raw(executable, offset, b'J') as u32
        ))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn splits_parameter_descriptors() {
        let found = super::parameters(b"([BI[[Ljava/lang/String;JLa;)V");
        let expected: [&[u8]; 5] = [b"[B", b"I", b"[[Ljava/lang/String;", b"J", b"La;"];
        assert_eq!(found, expected);
        assert!(super::parameters(b"()V").is_empty());
    }
}
