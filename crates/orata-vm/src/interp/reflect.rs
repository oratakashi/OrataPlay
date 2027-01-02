//! `java.lang.reflect` milik `core-oj` (P2-03). Objek `Constructor` dan `Method` menyimpan
//! nomor method VM di field `artMethod`.

use super::handles::widen;
use super::thread::Cx;
use super::{Exec, Unwind};
use crate::class::flags;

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
    FieldAnnotation,
    DefaultValue,
    CompareParameters,
    ArtField,
    Invoke,
    DeclaredConstructors,
    PublicField,
    Interfaces,
    NewInstance,
    ParameterCount,
    MethodName,
    ReturnType,
    DeclaredMethods,
    GenerateProxy,
    ExceptionTypes,
    StackTrace,
    /// `Field.get*`, dengan tipe hasil yang diminta (`L` untuk `get`).
    Get(u8),
    /// `Field.set*`, dengan tipe nilai yang diberikan (`L` untuk `set`).
    Set(u8),
}

pub(super) const NATIVES: &[(&str, Reflect)] = &[
    (
        "Ljava/lang/Throwable;.nativeGetStackTrace:(Ljava/lang/Object;)[Ljava/lang/StackTraceElement;",
        Reflect::StackTrace,
    ),
    (
        "Ljava/lang/reflect/Method;.getExceptionTypes:()[Ljava/lang/Class;",
        Reflect::ExceptionTypes,
    ),
    (
        "Ljava/lang/Class;.getDeclaredMethodsUnchecked:(Z)[Ljava/lang/reflect/Method;",
        Reflect::DeclaredMethods,
    ),
    (
        "Ljava/lang/reflect/Proxy;.generateProxy:(Ljava/lang/String;[Ljava/lang/Class;Ljava/lang/ClassLoader;[Ljava/lang/reflect/Method;[[Ljava/lang/Class;)Ljava/lang/Class;",
        Reflect::GenerateProxy,
    ),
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
        "Ljava/lang/reflect/Field;.getAnnotationNative:(Ljava/lang/Class;)Ljava/lang/annotation/Annotation;",
        Reflect::FieldAnnotation,
    ),
    (
        "Ljava/lang/reflect/Method;.getDefaultValue:()Ljava/lang/Object;",
        Reflect::DefaultValue,
    ),
    (
        "Ljava/lang/reflect/Executable;.compareMethodParametersInternal:(Ljava/lang/reflect/Method;)I",
        Reflect::CompareParameters,
    ),
    (
        "Ljava/lang/reflect/Field;.getArtField:()J",
        Reflect::ArtField,
    ),
    (
        "Ljava/lang/reflect/Method;.invoke:(Ljava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;",
        Reflect::Invoke,
    ),
    (
        "Ljava/lang/Class;.getDeclaredConstructorsInternal:(Z)[Ljava/lang/reflect/Constructor;",
        Reflect::DeclaredConstructors,
    ),
    (
        "Ljava/lang/Class;.getPublicFieldRecursive:(Ljava/lang/String;)Ljava/lang/reflect/Field;",
        Reflect::PublicField,
    ),
    (
        "Ljava/lang/Class;.getInterfacesInternal:()[Ljava/lang/Class;",
        Reflect::Interfaces,
    ),
    (
        "Ljava/lang/reflect/Constructor;.newInstance0:([Ljava/lang/Object;)Ljava/lang/Object;",
        Reflect::NewInstance,
    ),
    (
        "Ljava/lang/reflect/Executable;.getParameterCountInternal:()I",
        Reflect::ParameterCount,
    ),
    (
        "Ljava/lang/reflect/Executable;.getMethodNameInternal:()Ljava/lang/String;",
        Reflect::MethodName,
    ),
    (
        "Ljava/lang/reflect/Executable;.getMethodReturnTypeInternal:()Ljava/lang/Class;",
        Reflect::ReturnType,
    ),
    (
        "Ljava/lang/reflect/Field;.get:(Ljava/lang/Object;)Ljava/lang/Object;",
        Reflect::Get(b'L'),
    ),
    (
        "Ljava/lang/reflect/Field;.set:(Ljava/lang/Object;Ljava/lang/Object;)V",
        Reflect::Set(b'L'),
    ),
    (
        "Ljava/lang/reflect/Field;.getBoolean:(Ljava/lang/Object;)Z",
        Reflect::Get(b'Z'),
    ),
    (
        "Ljava/lang/reflect/Field;.setBoolean:(Ljava/lang/Object;Z)V",
        Reflect::Set(b'Z'),
    ),
    (
        "Ljava/lang/reflect/Field;.getByte:(Ljava/lang/Object;)B",
        Reflect::Get(b'B'),
    ),
    (
        "Ljava/lang/reflect/Field;.setByte:(Ljava/lang/Object;B)V",
        Reflect::Set(b'B'),
    ),
    (
        "Ljava/lang/reflect/Field;.getChar:(Ljava/lang/Object;)C",
        Reflect::Get(b'C'),
    ),
    (
        "Ljava/lang/reflect/Field;.setChar:(Ljava/lang/Object;C)V",
        Reflect::Set(b'C'),
    ),
    (
        "Ljava/lang/reflect/Field;.getShort:(Ljava/lang/Object;)S",
        Reflect::Get(b'S'),
    ),
    (
        "Ljava/lang/reflect/Field;.setShort:(Ljava/lang/Object;S)V",
        Reflect::Set(b'S'),
    ),
    (
        "Ljava/lang/reflect/Field;.getInt:(Ljava/lang/Object;)I",
        Reflect::Get(b'I'),
    ),
    (
        "Ljava/lang/reflect/Field;.setInt:(Ljava/lang/Object;I)V",
        Reflect::Set(b'I'),
    ),
    (
        "Ljava/lang/reflect/Field;.getLong:(Ljava/lang/Object;)J",
        Reflect::Get(b'J'),
    ),
    (
        "Ljava/lang/reflect/Field;.setLong:(Ljava/lang/Object;J)V",
        Reflect::Set(b'J'),
    ),
    (
        "Ljava/lang/reflect/Field;.getFloat:(Ljava/lang/Object;)F",
        Reflect::Get(b'F'),
    ),
    (
        "Ljava/lang/reflect/Field;.setFloat:(Ljava/lang/Object;F)V",
        Reflect::Set(b'F'),
    ),
    (
        "Ljava/lang/reflect/Field;.getDouble:(Ljava/lang/Object;)D",
        Reflect::Get(b'D'),
    ),
    (
        "Ljava/lang/reflect/Field;.setDouble:(Ljava/lang/Object;D)V",
        Reflect::Set(b'D'),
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
            Reflect::NewInstance => self.new_instance(object(0), object(1))?,
            Reflect::DeclaredConstructors => {
                let class = self.represented(object(0))?;
                let public_only = arguments.get(1).is_some_and(|a| a.0 != 0);
                self.declared_executables(class, true, public_only)?
            }
            Reflect::DeclaredMethods => {
                let class = self.represented(object(0))?;
                let public_only = arguments.get(1).is_some_and(|a| a.0 != 0);
                self.declared_executables(class, false, public_only)?
            }
            // shortcut: anotasi `Throws` belum dibaca, jadi daftarnya selalu kosong.
            Reflect::ExceptionTypes => self.class_array(&[])?,
            Reflect::StackTrace => self.stack_trace_elements(object(0))?,
            Reflect::GenerateProxy => {
                self.generate_proxy(object(0), object(1), object(2), object(3))?
            }
            Reflect::PublicField => {
                let class = self.represented(object(0))?;
                let name = String::from_utf16_lossy(&self.units(object(1))?);
                // `fields` sudah termasuk warisan; yang paling turunan ada di akhir.
                let linker = &self.vm().linker;
                let found = linker.class(class).fields.iter().rev().find(|&&field| {
                    linker.field(field).access_flags & flags::PUBLIC != 0
                        && linker.field_name(field) == name
                });
                match found.copied() {
                    Some(field) => self.new_field(field)?,
                    None => ObjRef::NULL,
                }
            }
            Reflect::Interfaces => {
                let class = self.represented(object(0))?;
                let interfaces = self.vm().linker.class(class).interfaces.clone();
                self.class_array(&interfaces)?
            }
            Reflect::ParameterCount => {
                let method = self.executable_method(object(0))?;
                let count = parameters(self.vm().linker.proto(method)).len();
                return Ok((count as u64, ObjRef::NULL));
            }
            Reflect::MethodName => {
                let method = self.executable_method(object(0))?;
                let name = self.vm().linker.simple_name(method).to_owned();
                return self.member_name(&name);
            }
            Reflect::ReturnType => {
                let method = self.executable_method(object(0))?;
                let class = self.return_class(method)?;
                let created = self.vm().scope(|vm| {
                    let class = vm.class_object(class)?;
                    Ok::<_, VmError>(vm.deref(class))
                });
                self.check(created)?
            }
            Reflect::Get(wanted) => return self.get_reflected(wanted, object(0), object(1)),
            Reflect::Set(given) => {
                self.set_reflected(given, arguments)?;
                return Ok((0, ObjRef::NULL));
            }
            Reflect::DeclaredFields => {
                let class = self.represented(object(0))?;
                self.declared_fields(class)?
            }
            Reflect::FieldAnnotation => {
                let offset = self.boot_field("Ljava/lang/reflect/Field;", "artFieldIndex", "I")?;
                let field = FieldRef(self.vm().read_raw(object(0), offset, b'I') as u32);
                self.field_annotation(field, object(1))?
            }
            Reflect::DefaultValue => self.default_value(object(0))?,
            // `Proxy` mengurutkan method bernama sama; yang penting 0 hanya untuk yang sama.
            Reflect::CompareParameters => {
                let first = self.executable_method(object(0))?;
                let second = self.executable_method(object(1))?;
                let linker = &self.vm().linker;
                let parameters = |method| linker.proto(method).split(|&b| b == b')').next();
                let order = parameters(first).cmp(&parameters(second)) as i32;
                return Ok((u64::from(order as u32), ObjRef::NULL));
            }
            Reflect::FieldName => {
                let offset = self.boot_field("Ljava/lang/reflect/Field;", "artFieldIndex", "I")?;
                let field = FieldRef(self.vm().read_raw(object(0), offset, b'I') as u32);
                let name = self.vm().linker.field_name(field);
                return self.member_name(&name);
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
        words.extend(self.unpack(method, array)?);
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

    /// `Constructor.newInstance`.
    ///
    /// shortcut: `java.lang.String` tidak bisa dibuat lewat jalur ini.
    fn new_instance(&mut self, reflected: ObjRef, array: ObjRef) -> Exec<ObjRef> {
        let method = self.executable_method(reflected)?;
        let owner = self.vm().linker.method(method).class;
        let class = self.vm().linker.class(owner);
        if class.is_abstract() || class.is_interface() {
            return Err(self.throw("Ljava/lang/InstantiationException;", None));
        }
        self.ensure_initialized(owner)?;
        let arguments = self.unpack(method, array)?;
        let created = self.vm().scope(|vm| {
            let object = vm.new_object(owner)?;
            Ok::<_, VmError>(vm.deref(object))
        });
        let object = self.check(created)?;
        let mut words = vec![(object.0, object)];
        words.extend(arguments);
        // Konstruktor boleh menimpa register `this`, jadi dipegang terpisah.
        self.stack().held.push(object);
        let called = self.call(method, &words);
        self.stack().held.pop();
        match called {
            Err(Unwind::Thrown) => Err(self.invocation_target()),
            called => called.map(|()| object),
        }
    }

    /// Argumen `Object[]` menjadi kata register, sesuai parameter `method`.
    fn unpack(&mut self, method: MethodRef, array: ObjRef) -> Exec<Vec<(u32, ObjRef)>> {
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
        Ok(words)
    }

    fn return_class(&mut self, method: MethodRef) -> Exec<ClassId> {
        let linker = &self.vm().linker;
        let loader = linker.class(linker.method(method).class).loader;
        let proto = linker.proto(method);
        let at = proto.iter().position(|&b| b == b')').map_or(0, |at| at + 1);
        let descriptor = proto[at..].to_vec();
        let loaded = self.vm().linker.load(loader, &descriptor);
        self.check(loaded)
    }

    fn declared_executables(
        &mut self,
        class: ClassId,
        constructors: bool,
        public_only: bool,
    ) -> Exec<ObjRef> {
        let linker = &self.vm().linker;
        let mut methods = linker.class(class).methods.clone();
        methods.retain(|&method| {
            let declared = linker.method(method);
            let name = linker.simple_name(method);
            declared.class == class
                && (name == "<init>") == constructors
                && name != "<clinit>"
                && (!public_only || declared.access_flags & flags::PUBLIC != 0)
        });
        let element = match constructors {
            true => "Ljava/lang/reflect/Constructor;",
            false => "Ljava/lang/reflect/Method;",
        };
        let array_class = self.boot_class(&format!("[{element}"))?;
        let created = self.vm().scope(|vm| {
            let array = vm.new_array(array_class, methods.len() as i32)?;
            Ok::<_, VmError>(vm.deref(array))
        });
        let array = self.check(created)?;
        self.stack().held.push(array);
        for (index, method) in (0..).zip(methods) {
            let reflected = self.new_executable(element, method);
            let stored =
                reflected.and_then(|reflected| self.store_element(array, index, reflected));
            if let Err(unwind) = stored {
                self.stack().held.pop();
                return Err(unwind);
            }
        }
        self.stack().held.pop();
        Ok(array)
    }

    pub(super) fn store_element(&mut self, array: ObjRef, index: i32, value: ObjRef) -> Exec {
        let slot = self.vm().element(array, index);
        let (offset, ty) = self.check(slot)?;
        self.vm().write_raw(array, offset, ty, value.0.into());
        Ok(())
    }

    /// Objek penampung, offset, dan tipe field yang ditunjuk objek `Field`.
    ///
    /// shortcut: akses dan `final` tidak diperiksa.
    fn field_slot(&mut self, reflected: ObjRef, receiver: ObjRef) -> Exec<(ObjRef, u32, FieldRef)> {
        let index = self.boot_field("Ljava/lang/reflect/Field;", "artFieldIndex", "I")?;
        let field = FieldRef(self.vm().read_raw(reflected, index, b'I') as u32);
        let declared = self.vm().linker.field(field);
        let (owner, offset) = (declared.class, declared.offset);
        if declared.is_static() {
            self.ensure_initialized(owner)?;
            let found = self.vm().static_field(field);
            let (holder, offset, _) = self.check(found)?;
            return Ok((holder, offset, field));
        }
        if receiver.is_null() {
            return Err(self.raise(VmError::NullPointer));
        }
        let class = self.class_of(receiver);
        if !self.vm().linker.is_assignable(class, owner) {
            return Err(self.illegal_argument("object is not an instance of declaring class"));
        }
        Ok((receiver, offset, field))
    }

    fn get_reflected(
        &mut self,
        wanted: u8,
        reflected: ObjRef,
        receiver: ObjRef,
    ) -> Exec<(u64, ObjRef)> {
        let (holder, offset, field) = self.field_slot(reflected, receiver)?;
        let ty = self.vm().linker.field_type(field)[0];
        let bits = self.vm().read_raw(holder, offset, ty);
        if matches!(ty, b'L' | b'[') {
            if wanted != b'L' {
                return Err(self.illegal_argument("field is not primitive"));
            }
            let value = ObjRef(bits as u32);
            return Ok((bits, value));
        }
        if wanted == b'L' {
            let value = self.boxed(ty, bits)?;
            return Ok((value.0.into(), value));
        }
        let widened = widen(ty, wanted, bits);
        let widened = widened.ok_or_else(|| self.illegal_argument("field type mismatch"))?;
        Ok((widened, ObjRef::NULL))
    }

    /// `arguments`: `Field`, objek penerima, lalu nilai baru.
    fn set_reflected(&mut self, given: u8, arguments: &[(u32, ObjRef)]) -> Exec {
        let at = |at: usize| arguments.get(at).copied().unwrap_or((0, ObjRef::NULL));
        let (holder, offset, field) = self.field_slot(at(0).1, at(1).1)?;
        let descriptor = self.vm().linker.field_type(field).to_vec();
        let ty = descriptor[0];
        let bits = if matches!(ty, b'L' | b'[') {
            if given != b'L' {
                return Err(self.illegal_argument("field is not primitive"));
            }
            let value = at(2).1;
            if !value.is_null() {
                let linker = &self.vm().linker;
                let loader = linker.class(linker.field(field).class).loader;
                let loaded = self.vm().linker.load(loader, &descriptor);
                let wanted = self.check(loaded)?;
                let actual = self.class_of(value);
                if !self.vm().linker.is_assignable(actual, wanted) {
                    return Err(self.illegal_argument("field type mismatch"));
                }
            }
            value.0.into()
        } else if given == b'L' {
            self.unbox(at(2).1, ty)?
        } else {
            let value = u64::from(at(2).0) | u64::from(at(3).0) << 32;
            let widened = widen(given, ty, value);
            widened.ok_or_else(|| self.illegal_argument("field type mismatch"))?
        };
        self.vm().write_raw(holder, offset, ty, bits);
        Ok(())
    }

    fn illegal_argument(&mut self, why: &str) -> Unwind {
        self.throw("Ljava/lang/IllegalArgumentException;", Some(why.to_owned()))
    }

    fn objects(&mut self, array: ObjRef) -> Exec<Vec<ObjRef>> {
        let mut found = Vec::new();
        for index in 0..self.vm().array_length_of(array) {
            let slot = self.vm().element(array, index as i32);
            let (offset, ty) = self.check(slot)?;
            found.push(ObjRef(self.vm().read_raw(array, offset, ty) as u32));
        }
        Ok(found)
    }

    /// `Proxy.generateProxy`. Keunikan nama dan cache diurus kode Java.
    fn generate_proxy(
        &mut self,
        name: ObjRef,
        interfaces: ObjRef,
        loader: ObjRef,
        methods: ObjRef,
    ) -> Exec<ObjRef> {
        let name = String::from_utf16_lossy(&self.units(name)?);
        let name = format!("L{};", name.replace('.', "/"));
        let loader = match loader.is_null() {
            true => Linker::BOOT,
            false => self.vm().linker.newest_loader(),
        };
        let interfaces = self
            .objects(interfaces)?
            .into_iter()
            .map(|object| self.represented(object))
            .collect::<Exec<Vec<_>>>()?;
        let methods = self
            .objects(methods)?
            .into_iter()
            .map(|object| self.executable_method(object))
            .collect::<Exec<Vec<_>>>()?;
        let superclass = self.boot_class("Ljava/lang/reflect/Proxy;")?;
        let constructor = self.vm().linker.find_method(
            superclass,
            superclass,
            "<init>",
            "(Ljava/lang/reflect/InvocationHandler;)V",
            InvokeKind::Direct,
        );
        let constructor = self.check(constructor)?;
        let defined = self.vm().linker.define_proxy(
            loader,
            name.as_bytes(),
            superclass,
            interfaces,
            constructor,
            &methods,
        );
        let class = self.check(defined)?;
        let prepared = self.vm().prepare(class);
        self.check(prepared)
    }

    /// Method kelas proxy: argumen dibungkus lalu diserahkan ke `Proxy.invoke`.
    ///
    /// shortcut: checked exception yang tidak dideklarasikan diteruskan apa adanya,
    /// tanpa `UndeclaredThrowableException`.
    pub(super) fn proxy_invoke(
        &mut self,
        original: MethodRef,
        arguments: &[(u32, ObjRef)],
    ) -> Exec<(u64, ObjRef)> {
        let held = self.stack().held.len();
        let result = self.proxy_call(original, arguments);
        self.stack().held.truncate(held);
        result
    }

    fn proxy_call(
        &mut self,
        original: MethodRef,
        arguments: &[(u32, ObjRef)],
    ) -> Exec<(u64, ObjRef)> {
        let proxy = arguments.first().map_or(ObjRef::NULL, |a| a.1);
        let proto = self.vm().linker.proto(original).to_vec();
        let wanted = parameters(&proto);
        let array = if wanted.is_empty() {
            ObjRef::NULL
        } else {
            let class = self.boot_class("[Ljava/lang/Object;")?;
            let count = wanted.len() as i32;
            let created = self.vm().scope(|vm| {
                let array = vm.new_array(class, count)?;
                Ok::<_, VmError>(vm.deref(array))
            });
            let array = self.check(created)?;
            self.stack().held.push(array);
            let mut at = 1;
            for (index, descriptor) in (0..).zip(&wanted) {
                let (low, reference) = arguments.get(at).copied().unwrap_or((0, ObjRef::NULL));
                at += 1;
                let value = match descriptor[0] {
                    b'L' | b'[' => reference,
                    primitive @ (b'J' | b'D') => {
                        let high = arguments.get(at).map_or(0, |a| a.0);
                        at += 1;
                        self.boxed(primitive, u64::from(low) | u64::from(high) << 32)?
                    }
                    primitive => self.boxed(primitive, low.into())?,
                };
                self.store_element(array, index, value)?;
            }
            array
        };
        let method = self.new_executable("Ljava/lang/reflect/Method;", original)?;
        self.stack().held.push(method);
        let class = self.boot_class("Ljava/lang/reflect/Proxy;")?;
        let invoke = self.vm().linker.find_method(
            class,
            class,
            "invoke",
            "(Ljava/lang/reflect/Proxy;Ljava/lang/reflect/Method;[Ljava/lang/Object;)Ljava/lang/Object;",
            InvokeKind::Static,
        );
        let invoke = self.check(invoke)?;
        let words = [(proxy.0, proxy), (method.0, method), (array.0, array)];
        self.call(invoke, &words)?;
        let returned = self.stack().result.1;
        let at = proto.iter().position(|&b| b == b')').map_or(0, |at| at + 1);
        match proto.get(at) {
            Some(b'V') | None => Ok((0, ObjRef::NULL)),
            Some(b'L' | b'[') => {
                if !returned.is_null() {
                    let wanted = self.return_class(original)?;
                    let actual = self.class_of(returned);
                    if !self.vm().linker.is_assignable(actual, wanted) {
                        return Err(self.throw("Ljava/lang/ClassCastException;", None));
                    }
                }
                Ok((returned.0.into(), returned))
            }
            Some(&primitive) => {
                if returned.is_null() {
                    return Err(self.raise(VmError::NullPointer));
                }
                Ok((self.unbox(returned, primitive)?, ObjRef::NULL))
            }
        }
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

    pub(super) fn boxed(&mut self, primitive: u8, bits: u64) -> Exec<ObjRef> {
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
                // `getCause` membaca `target`; `cause` diisi juga untuk laporan VM.
                let field = self.vm().known.cause;
                let _ = self.vm().scope(|vm| {
                    let wrapper = vm.local(wrapper);
                    let cause = vm.local(cause);
                    vm.set_field(wrapper, field, Value::Reference(cause))
                });
                Unwind::Thrown
            }
            Err(unwind) => unwind,
        }
    }

    /// Nama method atau field. Di-intern: `Method.equals` membandingkannya dengan `==`.
    fn member_name(&mut self, name: &str) -> Exec<(u64, ObjRef)> {
        let units: Vec<u16> = name.encode_utf16().collect();
        let interned = self.vm().scope(|vm| {
            let string = vm.intern_units(&units)?;
            Ok::<_, VmError>(vm.deref(string))
        });
        let object = self.check(interned)?;
        Ok((object.0.into(), object))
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
    pub(super) fn executable_method(&mut self, executable: ObjRef) -> Exec<MethodRef> {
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
