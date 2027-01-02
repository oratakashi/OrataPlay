//! Anotasi DEX untuk reflection (P2-07). Objeknya dibuat `libcore.reflect.AnnotationFactory`
//! lewat `orata.Annotations`.
//!
//! shortcut: baru anotasi field dan nilai default anotasi, dengan nilai primitif dan string.
//! Anotasi kelas, method, dan parameter, serta nilai enum, kelas, array, dan anotasi
//! bersarang, belum ada.

use orata_dex::{AnnotationsDirectory, EncodedValue, StringIdx, Visibility};

use super::Exec;
use super::thread::Cx;
use crate::class::{ClassId, FieldRef};
use crate::heap::ObjRef;
use crate::{InvokeKind, VmError};

impl Cx<'_, '_, '_, '_> {
    /// Anotasi semua anggota sebuah kelas, beserta nomor DEX-nya. Kelas tanpa DEX kosong.
    fn directory(&mut self, class: ClassId) -> Exec<(u32, AnnotationsDirectory)> {
        let linker = &self.vm().linker;
        let Some((dex, index)) = linker.class(class).definition else {
            return Ok((0, AnnotationsDirectory::default()));
        };
        let file = &linker.dex[dex as usize];
        let read = file
            .class_def(index)
            .and_then(|definition| file.annotations(&definition));
        match read {
            Ok(directory) => Ok((dex, directory)),
            Err(error) => self.verify_error(&error.to_string()),
        }
    }

    /// `Field.getAnnotationNative`: anotasi bertipe `wanted`, atau null.
    pub(super) fn field_annotation(&mut self, field: FieldRef, wanted: ObjRef) -> Exec<ObjRef> {
        let owner = self.vm().linker.field(field).class;
        let wanted_class = self.represented(wanted)?;
        let (dex, directory) = self.directory(owner)?;
        let linker = &self.vm().linker;
        let (name, ty) = (linker.field_name(field), linker.field_type(field));
        let descriptor = linker.descriptor(wanted_class);
        let file = linker.dex.get(dex as usize);
        let found = file.and_then(|file| {
            let text = |index: StringIdx| file.string(index).ok().map(|s| s.as_bytes());
            let member = directory.fields.iter().find(|member| {
                file.field(member.member).is_ok_and(|id| {
                    text(id.name) == Some(name.as_bytes())
                        && file.type_descriptor_idx(id.ty).ok().and_then(text) == Some(ty)
                })
            })?;
            member.annotations.iter().find(|annotation| {
                annotation.visibility == Visibility::Runtime
                    && file
                        .type_descriptor_idx(annotation.value.ty)
                        .ok()
                        .and_then(text)
                        == Some(descriptor.as_bytes())
            })
        });
        let Some(elements) = found.map(|annotation| annotation.value.elements.clone()) else {
            return Ok(ObjRef::NULL);
        };
        let base = self.stack().held.len();
        let built = self.build_annotation(owner, wanted, &elements);
        self.stack().held.truncate(base);
        built
    }

    /// Memanggil `orata.Annotations.create`. Object antara dipegang di `held`.
    fn build_annotation(
        &mut self,
        owner: ClassId,
        wanted: ObjRef,
        elements: &[(StringIdx, EncodedValue)],
    ) -> Exec<ObjRef> {
        let names = self.empty_array("[Ljava/lang/String;", elements.len())?;
        self.stack().held.push(names);
        let values = self.empty_array("[Ljava/lang/Object;", elements.len())?;
        self.stack().held.push(values);
        for (index, (name, value)) in (0..).zip(elements) {
            let units = self.constant_units(owner, *name)?;
            let name = self.string_result(&units)?.1;
            self.store_element(names, index, name)?;
            let value = self.annotation_value(owner, value)?;
            self.store_element(values, index, value)?;
        }
        let class = self.boot_class("Lorata/Annotations;")?;
        self.ensure_initialized(class)?;
        let found = self.vm().linker.find_method(
            class,
            class,
            "create",
            "(Ljava/lang/Class;[Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/Object;",
            InvokeKind::Static,
        );
        let create = self.check(found)?;
        let words = [(wanted.0, wanted), (names.0, names), (values.0, values)];
        self.call(create, &words)?;
        Ok(self.stack().result.1)
    }

    /// `Method.getDefaultValue`, dari `dalvik.annotation.AnnotationDefault` di kelasnya.
    pub(super) fn default_value(&mut self, method: ObjRef) -> Exec<ObjRef> {
        let method = self.executable_method(method)?;
        let owner = self.vm().linker.method(method).class;
        let name: Vec<u16> = self
            .vm()
            .linker
            .simple_name(method)
            .encode_utf16()
            .collect();
        let (dex, directory) = self.directory(owner)?;
        let defaults = directory.class.into_iter().find_map(|annotation| {
            let file = self.vm().linker.dex.get(dex as usize)?;
            let ty = file.type_descriptor_idx(annotation.value.ty).ok()?;
            if file.string(ty).ok()?.as_bytes() != b"Ldalvik/annotation/AnnotationDefault;" {
                return None;
            }
            match annotation.value.elements.into_iter().next()?.1 {
                EncodedValue::Annotation(defaults) => Some(defaults.elements),
                _ => None,
            }
        });
        for (element, value) in defaults.unwrap_or_default() {
            if self.constant_units(owner, element)? == name {
                return self.annotation_value(owner, &value);
            }
        }
        Ok(ObjRef::NULL)
    }

    fn empty_array(&mut self, descriptor: &str, length: usize) -> Exec<ObjRef> {
        let class = self.boot_class(descriptor)?;
        let created = self.vm().scope(|vm| {
            let array = vm.new_array(class, length as i32)?;
            Ok::<_, VmError>(vm.deref(array))
        });
        self.check(created)
    }

    fn constant_units(&mut self, owner: ClassId, index: StringIdx) -> Exec<Vec<u16>> {
        let units = self.vm().linker.string_constant(owner, index);
        self.check(units)
    }

    fn annotation_value(&mut self, owner: ClassId, value: &EncodedValue) -> Exec<ObjRef> {
        let (primitive, bits) = match *value {
            EncodedValue::Boolean(v) => (b'Z', v.into()),
            EncodedValue::Byte(v) => (b'B', v as u64),
            EncodedValue::Short(v) => (b'S', v as u64),
            EncodedValue::Char(v) => (b'C', v.into()),
            EncodedValue::Int(v) => (b'I', v as u64),
            EncodedValue::Long(v) => (b'J', v as u64),
            EncodedValue::Float(v) => (b'F', v.to_bits().into()),
            EncodedValue::Double(v) => (b'D', v.to_bits()),
            EncodedValue::String(index) => {
                let units = self.constant_units(owner, index)?;
                return Ok(self.string_result(&units)?.1);
            }
            EncodedValue::Null => return Ok(ObjRef::NULL),
            _ => {
                return Err(self.throw(
                    "Ljava/lang/UnsupportedOperationException;",
                    Some("tipe nilai anotasi ini belum didukung".to_owned()),
                ));
            }
        };
        self.boxed(primitive, bits)
    }
}
