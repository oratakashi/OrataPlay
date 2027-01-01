//! Resolusi rujukan field dan method, aturan akses, dan pemilihan method saat invoke.

use orata_dex::{FieldIdx, MethodIdx, TypeIdx};

use crate::class::{Class, ClassId, FieldRef, MethodRef, SigId, Target, flags};
use crate::error::{ErrorKind, LinkError, Result};
use crate::linker::Linker;

/// Keluarga instruksi `invoke`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InvokeKind {
    Virtual,
    Super,
    Direct,
    Static,
    Interface,
}

fn error(kind: ErrorKind, message: impl Into<String>) -> LinkError {
    LinkError::new(kind, message)
}

impl Linker<'_> {
    fn same_package(&self, a: &Class, b: &Class) -> bool {
        a.loader == b.loader && a.package() == b.package()
    }

    /// Untuk array, yang menentukan adalah tipe elemen paling dalam.
    pub(crate) fn can_access_class<'s>(&'s self, from: &Class, mut target: &'s Class) -> bool {
        while let Some(component) = target.component {
            target = self.class(component);
        }
        target.is_public() || self.same_package(from, target)
    }

    /// `owner` berisi `accessor`, atau turunannya.
    fn is_subclass(&self, mut accessor: ClassId, owner: ClassId) -> bool {
        loop {
            if accessor == owner {
                return true;
            }
            match self.class(accessor).superclass {
                Some(superclass) => accessor = superclass,
                None => return false,
            }
        }
    }

    /// Aturannya mengikuti `Class::CanAccessMember` di ART.
    pub(crate) fn can_access_member(
        &self,
        from: ClassId,
        owner: ClassId,
        access_flags: u32,
    ) -> bool {
        if from == owner || access_flags & flags::PUBLIC != 0 {
            return true;
        }
        if access_flags & orata_dex::access::PRIVATE != 0 {
            return false;
        }
        (access_flags & flags::PROTECTED != 0 && self.is_subclass(from, owner))
            || self.same_package(self.class(from), self.class(owner))
    }

    fn dex_of(&self, from: ClassId) -> Result<u32> {
        self.class(from)
            .definition
            .map(|(dex, _)| dex)
            .ok_or_else(|| error(ErrorKind::Linkage, "kelas tanpa kode"))
    }

    /// Memuat tipe yang dirujuk kode milik `from`, lalu memeriksa aksesnya.
    pub fn resolve_type(&mut self, from: ClassId, dex: u32, ty: TypeIdx) -> Result<ClassId> {
        let file = &self.dex[dex as usize];
        let name = file.type_descriptor(ty)?.as_bytes();
        let id = self.load(self.class(from).loader, name)?;
        if self.can_access_class(self.class(from), self.class(id)) {
            Ok(id)
        } else {
            Err(error(ErrorKind::IllegalAccess, self.descriptor(id)))
        }
    }

    /// Mencari method menurut JVMS 5.4.3.3 dan 5.4.3.4.
    fn lookup_method(&self, class: ClassId, sig: SigId, constructor: bool) -> Option<MethodRef> {
        let declared = |id: ClassId| self.class(id).declared_methods.get(&sig).copied();
        // Konstruktor tidak diwariskan.
        if constructor {
            return declared(class);
        }
        let target = self.class(class);
        if target.is_interface() {
            let public_instance = |method: &MethodRef| {
                let method = self.method(*method);
                method.is_public() && !method.is_static()
            };
            let from_object = || declared(target.superclass?).filter(public_instance);
            if let Some(method) = declared(class).or_else(from_object) {
                return Some(method);
            }
        } else {
            let mut current = Some(class);
            while let Some(id) = current {
                if let Some(method) = declared(id) {
                    return Some(method);
                }
                current = self.class(id).superclass;
            }
        }
        let candidates: Vec<_> = target
            .all_interfaces
            .iter()
            .filter_map(|&id| Some((id, declared(id)?)))
            .filter(|(_, method)| {
                let method = self.method(*method);
                !method.is_private() && !method.is_static()
            })
            .collect();
        if candidates.is_empty() {
            return None;
        }
        Some(match self.default_target(&candidates) {
            Target::Method(method) | Target::Abstract(method) | Target::Conflict(method) => method,
        })
    }

    /// Resolusi method `name` dengan prototipe `proto` milik `class`, dipakai oleh `from`.
    pub fn find_method(
        &self,
        from: ClassId,
        class: ClassId,
        name: &str,
        proto: &str,
        kind: InvokeKind,
    ) -> Result<MethodRef> {
        let missing = || {
            let message = format!("{}.{name}:{proto}", self.descriptor(class));
            error(ErrorKind::NoSuchMethod, message)
        };
        let sig = self.lookup_signature(name, proto).ok_or_else(missing)?;
        let constructor = name == "<init>";
        self.find_method_by_signature(from, class, sig, constructor, kind)?
            .ok_or_else(missing)
    }

    /// `None` kalau tidak ada method dengan signature itu.
    fn find_method_by_signature(
        &self,
        from: ClassId,
        class: ClassId,
        sig: SigId,
        constructor: bool,
        kind: InvokeKind,
    ) -> Result<Option<MethodRef>> {
        let interface = self.class(class).is_interface();
        if (interface && kind == InvokeKind::Virtual)
            || (!interface && kind == InvokeKind::Interface)
        {
            let message = format!("jenis invoke salah untuk {}", self.descriptor(class));
            return Err(error(ErrorKind::IncompatibleClassChange, message));
        }
        let Some(found) = self.lookup_method(class, sig, constructor) else {
            return Ok(None);
        };
        let method = self.method(found);
        if method.is_static() != (kind == InvokeKind::Static) {
            let message = self.method_name(found);
            return Err(error(ErrorKind::IncompatibleClassChange, message));
        }
        if !self.can_access_member(from, method.class, method.access_flags) {
            return Err(error(ErrorKind::IllegalAccess, self.method_name(found)));
        }
        Ok(Some(found))
    }

    /// Resolusi rujukan `invoke` di kode milik `from`.
    pub fn resolve_method(
        &mut self,
        from: ClassId,
        index: MethodIdx,
        kind: InvokeKind,
    ) -> Result<MethodRef> {
        let dex = self.dex_of(from)?;
        let reference = self.dex[dex as usize].method(index)?;
        let class = self.resolve_type(from, dex, reference.class)?;
        let (name, proto) = self.method_parts(dex, index)?;
        let found = match self.lookup_signature_bytes(name, &proto) {
            Some(sig) => {
                let constructor = name == b"<init>";
                self.find_method_by_signature(from, class, sig, constructor, kind)?
            }
            None => None,
        };
        found.ok_or_else(|| {
            let message = self.dex[dex as usize]
                .method_signature(index)
                .unwrap_or_default();
            error(ErrorKind::NoSuchMethod, message)
        })
    }

    /// Resolusi field menurut JVMS 5.4.3.2.
    pub fn find_field(
        &self,
        from: ClassId,
        class: ClassId,
        name: &str,
        ty: &str,
        is_static: bool,
    ) -> Result<FieldRef> {
        let missing = || {
            let message = format!("{}.{name}:{ty}", self.descriptor(class));
            error(ErrorKind::NoSuchField, message)
        };
        let sig = self.lookup_signature(name, ty).ok_or_else(missing)?;
        self.find_field_by_signature(from, class, sig, is_static)?
            .ok_or_else(missing)
    }

    fn find_field_by_signature(
        &self,
        from: ClassId,
        class: ClassId,
        sig: SigId,
        is_static: bool,
    ) -> Result<Option<FieldRef>> {
        let declared = |id: ClassId| self.class(id).declared_fields.get(&sig).copied();
        let mut current = Some(class);
        let mut found = None;
        while let Some(id) = current {
            let interfaces = self.class(id).all_interfaces.iter().rev().copied();
            found = [id].into_iter().chain(interfaces).find_map(declared);
            if found.is_some() {
                break;
            }
            current = self.class(id).superclass;
        }
        let Some(found) = found else {
            return Ok(None);
        };
        let field = self.field(found);
        let name = || {
            format!(
                "{}.{}",
                self.descriptor(field.class),
                self.field_name(found)
            )
        };
        if field.is_static() != is_static {
            return Err(error(ErrorKind::IncompatibleClassChange, name()));
        }
        if !self.can_access_member(from, field.class, field.access_flags) {
            return Err(error(ErrorKind::IllegalAccess, name()));
        }
        Ok(Some(found))
    }

    /// Resolusi rujukan field di kode milik `from`.
    pub fn resolve_field(
        &mut self,
        from: ClassId,
        index: FieldIdx,
        is_static: bool,
    ) -> Result<FieldRef> {
        let dex = self.dex_of(from)?;
        let reference = self.dex[dex as usize].field(index)?;
        let class = self.resolve_type(from, dex, reference.class)?;
        let file = &self.dex[dex as usize];
        let name = file.string(reference.name)?.as_bytes();
        let ty = file.type_descriptor(reference.ty)?.as_bytes();
        let found = match self.lookup_signature_bytes(name, ty) {
            Some(sig) => self.find_field_by_signature(from, class, sig, is_static)?,
            None => None,
        };
        found.ok_or_else(|| {
            let message = self.dex[dex as usize]
                .field_signature(index)
                .unwrap_or_default();
            error(ErrorKind::NoSuchField, message)
        })
    }

    /// Method yang benar-benar dijalankan. `receiver` adalah kelas objek untuk invoke
    /// virtual dan interface, dan kelas pemanggil untuk `invoke-super`.
    pub fn select_method(
        &self,
        receiver: ClassId,
        resolved: MethodRef,
        kind: InvokeKind,
    ) -> Result<MethodRef> {
        let method = self.method(resolved);
        let owner = self.class(method.class);
        let incompatible = || {
            let message = format!(
                "{} tidak punya {}",
                self.descriptor(receiver),
                self.method_name(resolved)
            );
            error(ErrorKind::IncompatibleClassChange, message)
        };
        let abstract_method = || error(ErrorKind::AbstractMethod, self.method_name(resolved));
        let class = match kind {
            InvokeKind::Static | InvokeKind::Direct => None,
            InvokeKind::Virtual | InvokeKind::Interface if method.is_private() => None,
            InvokeKind::Virtual | InvokeKind::Interface => Some(receiver),
            // `super` ke interface menjalankan default method-nya langsung.
            InvokeKind::Super if owner.is_interface() => None,
            InvokeKind::Super => self.class(receiver).superclass,
        };
        let Some(class) = class else {
            return if method.is_abstract() {
                Err(abstract_method())
            } else {
                Ok(resolved)
            };
        };
        let class = self.class(class);
        let index = method.vtable_index.ok_or_else(incompatible)?;
        let index = if owner.is_interface() {
            let table = class.itables.get(&method.class).ok_or_else(incompatible)?;
            *table.get(index as usize).ok_or_else(incompatible)?
        } else {
            index
        };
        let slot = class.vtable.get(index as usize).ok_or_else(incompatible)?;
        // Objek yang bukan turunan pemilik method bisa punya method lain di posisi itu.
        if slot.sig != method.sig {
            return Err(incompatible());
        }
        match slot.target {
            Target::Method(target) => {
                if owner.is_interface() && !self.method(target).is_public() {
                    Err(error(ErrorKind::IllegalAccess, self.method_name(target)))
                } else {
                    Ok(target)
                }
            }
            Target::Abstract(_) => Err(abstract_method()),
            Target::Conflict(_) => Err(error(
                ErrorKind::IncompatibleClassChange,
                format!("default method bertabrakan: {}", self.method_name(resolved)),
            )),
        }
    }
}
