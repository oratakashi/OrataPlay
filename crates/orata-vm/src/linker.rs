//! Memuat kelas dari DEX, dengan delegasi class loader ke induk lebih dulu.

use std::collections::{HashMap, HashSet};

use orata_dex::{
    ClassData, ClassDef, DexContainer, DexFile, EncodedValue, MethodIdx, StringIdx, TypeIdx, access,
};

use crate::class::{Class, ClassId, Field, FieldRef, LoaderId, Method, MethodRef, SigId, flags};
use crate::error::{ErrorKind, LinkError, Result};
use crate::layout::{FieldType, lay_out};
use crate::modifiers;

const OBJECT: &[u8] = b"Ljava/lang/Object;";
const ARRAY_INTERFACES: [&[u8]; 2] = [b"Ljava/lang/Cloneable;", b"Ljava/io/Serializable;"];
const PRIMITIVES: &[u8] = b"ZBSCIJFDV";
const MAX_DIMENSIONS: usize = 255;
/// Batas yang sama dengan jumlah method yang bisa dirujuk satu DEX.
pub(crate) const MAX_TABLE: usize = 0xffff;

struct Loader<'a> {
    parent: Option<LoaderId>,
    /// Descriptor ke nomor DEX dan nomor `class_def`. Definisi pertama yang dipakai.
    definitions: HashMap<&'a [u8], (u32, u32)>,
}

/// Nama dan tipe, atau nama dan prototipe.
type NameAndType = (Box<[u8]>, Box<[u8]>);

/// Semua kelas yang sudah dimuat, beserta method dan field-nya.
pub struct Linker<'a> {
    pub(crate) dex: Vec<DexFile<'a>>,
    loaders: Vec<Loader<'a>>,
    /// Method kelas `Proxy` buatan VM, ke method interface yang diwakilinya.
    proxied: HashMap<MethodRef, MethodRef>,
    /// Hasil memuat nama dari sebuah loader, termasuk yang gagal.
    loaded: HashMap<(LoaderId, Box<[u8]>), Result<ClassId>>,
    pub(crate) classes: Vec<Class>,
    pub(crate) methods: Vec<Method>,
    pub(crate) fields: Vec<Field>,
    signatures: HashMap<NameAndType, SigId>,
    signature_names: Vec<NameAndType>,
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Nama dalam MUTF-8, sama dengan yang tersimpan di DEX.
pub(crate) fn mutf8(name: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(name.len());
    for unit in name.encode_utf16() {
        match unit {
            1..=0x7f => bytes.push(unit as u8),
            0 | 0x80..=0x7ff => {
                bytes.extend([0xc0 | (unit >> 6) as u8, 0x80 | (unit & 0x3f) as u8]);
            }
            _ => bytes.extend([
                0xe0 | (unit >> 12) as u8,
                0x80 | (unit >> 6 & 0x3f) as u8,
                0x80 | (unit & 0x3f) as u8,
            ]),
        }
    }
    bytes
}

/// MUTF-8 yang sudah divalidasi parser menjadi UTF-16.
fn utf16(bytes: &[u8]) -> Vec<u16> {
    let mut units = Vec::with_capacity(bytes.len());
    let mut bytes = bytes.iter().map(|&byte| u16::from(byte));
    while let Some(first) = bytes.next() {
        let mut next = || bytes.next().unwrap_or_default() & 0x3f;
        units.push(match first {
            0..=0x7f => first,
            0x80..=0xdf => (first & 0x1f) << 6 | next(),
            _ => {
                let middle = next();
                (first & 0x0f) << 12 | middle << 6 | next()
            }
        });
    }
    units
}

fn invalid(class: &[u8], reason: &str) -> LinkError {
    LinkError::new(ErrorKind::ClassFormat, format!("{}: {reason}", text(class)))
}

fn next_id(len: usize) -> Result<u32> {
    u32::try_from(len).map_err(|_| LinkError::new(ErrorKind::Linkage, "terlalu banyak anggota"))
}

impl<'a> Linker<'a> {
    pub const BOOT: LoaderId = LoaderId(0);

    /// `boot` berisi core library. Kelas primitif langsung tersedia.
    pub fn new(boot: &[DexContainer<'a>]) -> Result<Self> {
        let mut linker = Self {
            dex: Vec::new(),
            loaders: Vec::new(),
            proxied: HashMap::new(),
            loaded: HashMap::new(),
            classes: Vec::new(),
            methods: Vec::new(),
            fields: Vec::new(),
            signatures: HashMap::new(),
            signature_names: Vec::new(),
        };
        linker.push_loader(None, boot)?;
        for &name in PRIMITIVES {
            let mut class = empty_class(Box::new([name]), Self::BOOT);
            class.access_flags = flags::PUBLIC | flags::FINAL | access::ABSTRACT;
            class.is_primitive = true;
            linker.define(class)?;
        }
        Ok(linker)
    }

    /// Loader anak. Ia bertanya ke `parent` sebelum mencari di DEX-nya sendiri.
    pub fn add_loader(
        &mut self,
        parent: LoaderId,
        containers: &[DexContainer<'a>],
    ) -> Result<LoaderId> {
        self.push_loader(Some(parent), containers)
    }

    fn push_loader(
        &mut self,
        parent: Option<LoaderId>,
        containers: &[DexContainer<'a>],
    ) -> Result<LoaderId> {
        let id = LoaderId(next_id(self.loaders.len())?);
        let mut definitions = HashMap::new();
        for dex in containers.iter().flat_map(DexContainer::dex_files) {
            let dex_index = next_id(self.dex.len())?;
            for index in 0..dex.class_def_count() {
                let class = dex.class_def(index)?;
                let idx = dex.type_descriptor_idx(class.class)?;
                let name = dex.string(idx)?.as_bytes();
                definitions.entry(name).or_insert((dex_index, index));
            }
            self.dex.push(dex.clone());
        }
        self.loaders.push(Loader {
            parent,
            definitions,
        });
        Ok(id)
    }

    /// Loader yang terakhir ditambahkan: milik aplikasi, atau boot kalau tidak ada.
    pub(crate) fn newest_loader(&self) -> LoaderId {
        LoaderId(self.loaders.len().saturating_sub(1) as u32)
    }

    pub fn class(&self, id: ClassId) -> &Class {
        &self.classes[id.index()]
    }

    pub fn method(&self, method: MethodRef) -> &Method {
        &self.methods[method.index()]
    }

    pub fn field(&self, field: FieldRef) -> &Field {
        &self.fields[field.index()]
    }

    pub fn class_count(&self) -> usize {
        self.classes.len()
    }

    /// Descriptor kelas, misalnya `Ljava/lang/Object;`.
    pub fn descriptor(&self, id: ClassId) -> String {
        text(&self.class(id).name)
    }

    /// Misalnya `Ljava/lang/Object;.hashCode:()I`.
    pub fn method_name(&self, method: MethodRef) -> String {
        let method = self.method(method);
        let (name, proto) = &self.signature_names[method.sig.0 as usize];
        format!(
            "{}.{}:{}",
            self.descriptor(method.class),
            text(name),
            text(proto)
        )
    }

    /// Nama method tanpa kelas dan prototipe, misalnya `hashCode`.
    pub(crate) fn simple_name(&self, method: MethodRef) -> String {
        let (name, _) = &self.signature_names[self.method(method).sig.0 as usize];
        text(name)
    }

    /// Descriptor prototipe method, misalnya `()I`.
    pub(crate) fn proto(&self, method: MethodRef) -> &[u8] {
        &self.signature_names[self.method(method).sig.0 as usize].1
    }

    pub(crate) fn is_constructor(&self, method: MethodRef) -> bool {
        let (name, _) = &self.signature_names[self.method(method).sig.0 as usize];
        &**name == b"<init>"
    }

    /// `true` kalau objek kelas `from` boleh dipakai sebagai `to`.
    pub(crate) fn is_assignable(&self, mut from: ClassId, mut to: ClassId) -> bool {
        loop {
            if from == to {
                return true;
            }
            let (source, target) = (self.class(from), self.class(to));
            if target.is_interface() {
                return source.all_interfaces.contains(&to);
            }
            if let (Some(a), Some(b)) = (source.component, target.component) {
                (from, to) = (a, b);
                continue;
            }
            match source.superclass {
                Some(superclass) => from = superclass,
                None => return false,
            }
        }
    }

    /// Nama field tanpa kelas, misalnya `count`.
    pub fn field_name(&self, field: FieldRef) -> String {
        let (name, _) = &self.signature_names[self.field(field).sig.0 as usize];
        text(name)
    }

    /// Descriptor tipe field, misalnya `I`.
    pub(crate) fn field_type(&self, field: FieldRef) -> &[u8] {
        &self.signature_names[self.field(field).sig.0 as usize].1
    }

    /// `true` kalau `finalize()` milik kelas ini bukan yang dari `Object`.
    pub(crate) fn has_finalizer(&self, class: ClassId, object: ClassId) -> bool {
        let Some(sig) = self.lookup_signature("finalize", "()V") else {
            return false;
        };
        let slots = &self.class(class).vtable;
        slots
            .iter()
            .filter(|slot| slot.sig == sig)
            .any(|slot| self.method(slot.method()).class != object)
    }

    fn definition(&self, class: ClassId) -> Result<(&DexFile<'a>, u32)> {
        let (dex, index) = self
            .class(class)
            .definition
            .ok_or_else(|| LinkError::new(ErrorKind::ClassFormat, "kelas tanpa definisi"))?;
        Ok((&self.dex[dex as usize], index))
    }

    /// Nilai awal field static, sesuai urutan deklarasinya. Bisa lebih sedikit.
    pub(crate) fn static_values(&self, class: ClassId) -> Result<Vec<EncodedValue>> {
        if self.class(class).definition.is_none() {
            return Ok(Vec::new());
        }
        let (dex, index) = self.definition(class)?;
        Ok(dex.static_values(&dex.class_def(index)?)?)
    }

    /// String di DEX milik `class`, sebagai UTF-16.
    pub(crate) fn string_constant(&self, class: ClassId, index: StringIdx) -> Result<Vec<u16>> {
        let (dex, _) = self.definition(class)?;
        Ok(utf16(dex.string(index)?.as_bytes()))
    }

    /// Kelas yang dirujuk sebuah konstanta di DEX milik `class`.
    pub(crate) fn type_constant(&mut self, class: ClassId, index: TypeIdx) -> Result<ClassId> {
        let (dex, _) = self.definition(class)?;
        let name = dex.type_descriptor(index)?.as_bytes();
        self.load(self.class(class).loader, name)
    }

    pub(crate) fn intern(&mut self, name: &[u8], ty: &[u8]) -> Result<SigId> {
        let key = (Box::from(name), Box::from(ty));
        if let Some(id) = self.signatures.get(&key) {
            return Ok(*id);
        }
        let id = SigId(next_id(self.signature_names.len())?);
        self.signature_names.push(key.clone());
        self.signatures.insert(key, id);
        Ok(id)
    }

    /// Signature yang sudah pernah dilihat. Yang belum pasti tidak dimiliki kelas mana pun.
    pub(crate) fn lookup_signature(&self, name: &str, ty: &str) -> Option<SigId> {
        self.lookup_signature_bytes(&mutf8(name), &mutf8(ty))
    }

    pub(crate) fn lookup_signature_bytes(&self, name: &[u8], ty: &[u8]) -> Option<SigId> {
        self.signatures
            .get(&(Box::from(name), Box::from(ty)))
            .copied()
    }

    fn type_name(&self, dex: u32, ty: TypeIdx) -> Result<&'a [u8]> {
        let dex = &self.dex[dex as usize];
        let idx = dex.type_descriptor_idx(ty)?;
        Ok(dex.string(idx)?.as_bytes())
    }

    /// Nama method dan descriptor prototipenya.
    pub(crate) fn method_parts(&self, dex: u32, index: MethodIdx) -> Result<(&'a [u8], Vec<u8>)> {
        let file = &self.dex[dex as usize];
        let method = file.method(index)?;
        let proto = file.proto(method.proto)?;
        let mut descriptor = vec![b'('];
        for parameter in proto.parameters {
            descriptor.extend_from_slice(self.type_name(dex, parameter)?);
        }
        descriptor.push(b')');
        descriptor.extend_from_slice(self.type_name(dex, proto.return_type)?);
        Ok((file.string(method.name)?.as_bytes(), descriptor))
    }

    /// Mencari definisi dengan urutan induk lebih dulu.
    fn find_definition(&self, loader: LoaderId, name: &[u8]) -> Option<(LoaderId, u32, u32)> {
        let mut chain = vec![loader];
        while let Some(parent) = self.loaders[chain[chain.len() - 1].index()].parent {
            chain.push(parent);
        }
        chain.into_iter().rev().find_map(|id| {
            let (dex, class) = *self.loaders[id.index()].definitions.get(name)?;
            Some((id, dex, class))
        })
    }

    /// Memuat kelas beserta semua supertype-nya, tanpa rekursi: rantai pewarisan yang
    /// sangat panjang di DEX tidak boleh menghabiskan stack.
    pub fn load_class(&mut self, loader: LoaderId, descriptor: &str) -> Result<ClassId> {
        self.load(loader, &mutf8(descriptor))
    }

    pub(crate) fn load(&mut self, loader: LoaderId, descriptor: &[u8]) -> Result<ClassId> {
        let key = (loader, Box::<[u8]>::from(descriptor));
        if let Some(result) = self.loaded.get(&key) {
            return result.clone();
        }
        // Setiap elemen bergantung pada elemen di atasnya.
        let mut stack = vec![key.clone()];
        let mut waiting: HashSet<(LoaderId, Box<[u8]>)> = HashSet::new();
        while let Some((initiating, name)) = stack.last().cloned() {
            match self.step(initiating, &name, &mut waiting) {
                Ok(Step::Needs(dependency)) => stack.push(dependency),
                Ok(Step::Done(id)) => {
                    self.loaded.insert((initiating, name), Ok(id));
                    stack.pop();
                }
                // Semua yang menunggu ikut gagal dengan error yang sama.
                Err(error) => {
                    for entry in stack.drain(..) {
                        self.loaded.insert(entry, Err(error.clone()));
                    }
                }
            }
        }
        self.loaded[&key].clone()
    }

    /// Satu langkah untuk kelas teratas: selesaikan, atau sebut yang harus dimuat dulu.
    fn step(
        &mut self,
        loader: LoaderId,
        name: &[u8],
        waiting: &mut HashSet<(LoaderId, Box<[u8]>)>,
    ) -> Result<Step> {
        let not_found = || LinkError::new(ErrorKind::NoClassDefFound, text(name));
        if let Some(result) = self.loaded.get(&(loader, Box::from(name))) {
            return result.clone().map(Step::Done);
        }
        if let [primitive] = name
            && PRIMITIVES.contains(primitive)
        {
            return self.loaded[&(Self::BOOT, Box::from(name))]
                .clone()
                .map(Step::Done);
        }
        if name.first() == Some(&b'[') {
            return self.step_array(loader, name);
        }
        let (defining, dex, index) = self.find_definition(loader, name).ok_or_else(not_found)?;
        let key = (defining, Box::<[u8]>::from(name));
        if let Some(result) = self.loaded.get(&key) {
            return result.clone().map(Step::Done);
        }
        let definition = self.dex[dex as usize].class_def(index)?;
        let supertypes = definition
            .superclass
            .iter()
            .chain(&definition.interfaces)
            .map(|ty| self.type_name(dex, *ty))
            .collect::<Result<Vec<_>>>()?;
        for supertype in &supertypes {
            let dependency = (defining, Box::<[u8]>::from(*supertype));
            match self.loaded.get(&dependency) {
                Some(Ok(_)) => {}
                Some(Err(error)) => return Err(error.clone()),
                None => {
                    waiting.insert(key.clone());
                    let resolved = self
                        .find_definition(defining, supertype)
                        .map(|(id, ..)| (id, dependency.1.clone()));
                    if resolved.is_some_and(|resolved| waiting.contains(&resolved)) {
                        return Err(LinkError::new(ErrorKind::ClassCircularity, text(name)));
                    }
                    return Ok(Step::Needs(dependency));
                }
            }
        }
        let id = self.link(defining, (dex, index), name, &definition)?;
        self.loaded.insert(key, Ok(id));
        Ok(Step::Done(id))
    }

    fn step_array(&mut self, loader: LoaderId, name: &[u8]) -> Result<Step> {
        let not_found = || LinkError::new(ErrorKind::NoClassDefFound, text(name));
        let dimensions = name.iter().take_while(|byte| **byte == b'[').count();
        let element = &name[1..];
        if dimensions > MAX_DIMENSIONS || element.is_empty() || element == b"V" {
            return Err(not_found());
        }
        let component = (loader, Box::<[u8]>::from(element));
        let component = match self.loaded.get(&component) {
            Some(result) => result.clone()?,
            None => return Ok(Step::Needs(component)),
        };
        // Array didefinisikan oleh loader elemennya.
        let defining = self.class(component).loader;
        let key = (defining, Box::<[u8]>::from(name));
        if let Some(result) = self.loaded.get(&key) {
            return result.clone().map(Step::Done);
        }
        for supertype in [OBJECT].into_iter().chain(ARRAY_INTERFACES) {
            let dependency = (Self::BOOT, Box::<[u8]>::from(supertype));
            match self.loaded.get(&dependency) {
                Some(result) => drop(result.clone()?),
                None => return Ok(Step::Needs(dependency)),
            }
        }
        let boot_class =
            |linker: &Self, name: &[u8]| linker.loaded[&(Self::BOOT, Box::from(name))].clone();
        let object = boot_class(self, OBJECT)?;
        let mut class = empty_class(Box::from(name), defining);
        class.access_flags =
            self.class(component).access_flags & flags::PUBLIC | flags::FINAL | access::ABSTRACT;
        class.superclass = Some(object);
        for interface in ARRAY_INTERFACES {
            class.interfaces.push(boot_class(self, interface)?);
        }
        class.all_interfaces = self.collect_interfaces(class.superclass, &class.interfaces)?;
        class.component = Some(component);
        class.instance_size = self.class(object).instance_size;
        class.reference_offsets = self.class(object).reference_offsets.clone();
        self.link_vtable(&mut class, &[])?;
        let id = self.define(class)?;
        self.loaded.insert(key, Ok(id));
        Ok(Step::Done(id))
    }

    fn define(&mut self, class: Class) -> Result<ClassId> {
        let id = ClassId(next_id(self.classes.len())?);
        self.loaded
            .insert((class.loader, class.name.clone()), Ok(id));
        self.classes.push(class);
        Ok(id)
    }

    /// Supertype sudah dimuat, tinggal diperiksa dan disusun.
    fn link(
        &mut self,
        loader: LoaderId,
        (dex, class_def): (u32, u32),
        name: &[u8],
        definition: &ClassDef,
    ) -> Result<ClassId> {
        let supertype = |linker: &Self, ty: TypeIdx| -> Result<ClassId> {
            let name = linker.type_name(dex, ty)?;
            linker.loaded[&(loader, Box::from(name))].clone()
        };
        let mut class = empty_class(Box::from(name), loader);
        class.access_flags = definition.access_flags;
        class.definition = Some((dex, class_def));
        if let Some(ty) = definition.superclass {
            class.superclass = Some(supertype(self, ty)?);
        }
        for ty in &definition.interfaces {
            class.interfaces.push(supertype(self, *ty)?);
        }
        modifiers::class(class.access_flags).map_err(|reason| invalid(name, reason))?;
        self.check_supertypes(&class)?;
        class.all_interfaces = self.collect_interfaces(class.superclass, &class.interfaces)?;

        let data = self.dex[dex as usize].class_data(definition)?;
        // Nomor kelas dipakai oleh field dan method sebelum kelasnya disimpan. Kalau
        // penyusunan gagal, sisa entrinya tidak dirujuk siapa pun.
        let id = ClassId(next_id(self.classes.len())?);
        self.link_fields(&mut class, id, dex, &data)?;
        let virtuals = self.link_methods(&mut class, id, dex, &data)?;
        self.link_vtable(&mut class, &virtuals)?;
        self.define(class)
    }

    /// Method interface yang diwakili `method`, kalau ia milik kelas proxy.
    pub(crate) fn proxied(&self, method: MethodRef) -> Option<MethodRef> {
        self.proxied.get(&method).copied()
    }

    /// Kelas `java.lang.reflect.Proxy` buatan: konstruktor induknya disalin, dan tiap
    /// method interface menjadi method native yang diteruskan ke `InvocationHandler`.
    /// `methods` boleh berisi tanda tangan ganda; yang pertama dipakai.
    pub(crate) fn define_proxy(
        &mut self,
        loader: LoaderId,
        name: &[u8],
        superclass: ClassId,
        interfaces: Vec<ClassId>,
        constructor: MethodRef,
        methods: &[MethodRef],
    ) -> Result<ClassId> {
        let mut class = empty_class(Box::from(name), loader);
        class.access_flags = flags::PUBLIC | flags::FINAL;
        // Dipakai kode konstruktor untuk membaca konstanta di DEX milik `Proxy`.
        class.definition = self.class(superclass).definition;
        class.superclass = Some(superclass);
        class.all_interfaces = self.collect_interfaces(class.superclass, &interfaces)?;
        class.interfaces = interfaces;
        let id = ClassId(next_id(self.classes.len())?);
        self.link_fields(&mut class, id, 0, &ClassData::default())?;

        let mut virtuals = Vec::new();
        for (is_virtual, &original) in std::iter::once((false, &constructor))
            .chain(methods.iter().map(|method| (true, method)))
        {
            let source = self.method(original);
            let (sig, code) = (source.sig, source.code);
            if class.declared_methods.contains_key(&sig) {
                continue;
            }
            let method = MethodRef(next_id(self.methods.len())?);
            self.methods.push(Method {
                class: id,
                sig,
                access_flags: match is_virtual {
                    true => flags::PUBLIC | flags::FINAL | orata_dex::access::NATIVE,
                    false => source.access_flags & !flags::PROTECTED | flags::PUBLIC,
                },
                code: code.filter(|_| !is_virtual),
                vtable_index: None,
            });
            class.methods.push(method);
            class.declared_methods.insert(sig, method);
            if is_virtual {
                self.proxied.insert(method, original);
                virtuals.push(method);
            }
        }
        self.link_vtable(&mut class, &virtuals)?;
        self.define(class)
    }

    fn check_supertypes(&self, class: &Class) -> Result<()> {
        let fail = |kind, message: &str| {
            Err(LinkError::new(
                kind,
                format!("{}: {message}", text(&class.name)),
            ))
        };
        let Some(superclass) = class.superclass else {
            return if &*class.name == OBJECT && class.interfaces.is_empty() {
                Ok(())
            } else {
                fail(ErrorKind::Linkage, "tidak punya superclass")
            };
        };
        if &*class.name == OBJECT {
            return fail(
                ErrorKind::ClassFormat,
                "Object tidak boleh punya superclass",
            );
        }
        let superclass = self.class(superclass);
        if class.is_interface() && &*superclass.name != OBJECT {
            return fail(ErrorKind::ClassFormat, "superclass interface harus Object");
        }
        if superclass.access_flags & flags::FINAL != 0 {
            return fail(ErrorKind::Verify, "mewarisi kelas final");
        }
        if superclass.is_interface() {
            return fail(
                ErrorKind::IncompatibleClassChange,
                "superclass adalah interface",
            );
        }
        if !self.can_access_class(class, superclass) {
            return fail(ErrorKind::IllegalAccess, "superclass tidak bisa diakses");
        }
        for &interface in &class.interfaces {
            let interface = self.class(interface);
            if !interface.is_interface() {
                return fail(
                    ErrorKind::IncompatibleClassChange,
                    "implements kelas yang bukan interface",
                );
            }
            if !self.can_access_class(class, interface) {
                return fail(ErrorKind::IllegalAccess, "interface tidak bisa diakses");
            }
        }
        Ok(())
    }

    fn collect_interfaces(
        &self,
        superclass: Option<ClassId>,
        direct: &[ClassId],
    ) -> Result<Vec<ClassId>> {
        let mut all = superclass.map_or_else(Vec::new, |id| self.class(id).all_interfaces.clone());
        let mut seen: HashSet<ClassId> = all.iter().copied().collect();
        for &interface in direct {
            let inherited = self.class(interface).all_interfaces.iter().copied();
            for id in inherited.chain([interface]) {
                if seen.insert(id) {
                    all.push(id);
                }
            }
            if all.len() > MAX_TABLE {
                return Err(LinkError::new(
                    ErrorKind::ClassFormat,
                    "terlalu banyak interface",
                ));
            }
        }
        Ok(all)
    }

    fn link_fields(
        &mut self,
        class: &mut Class,
        id: ClassId,
        dex: u32,
        data: &ClassData,
    ) -> Result<()> {
        let (start, references) = match class.superclass {
            Some(id) => {
                let superclass = self.class(id);
                (
                    superclass.instance_size,
                    superclass.reference_offsets.clone(),
                )
            }
            None => (0, Vec::new()),
        };
        class.reference_offsets = references;
        for (is_static, list) in [(false, &data.instance_fields), (true, &data.static_fields)] {
            let mut types = Vec::with_capacity(list.len());
            let first = self.fields.len();
            for encoded in list {
                let file = &self.dex[dex as usize];
                let field = file.field(encoded.field)?;
                let name = file.string(field.name)?.as_bytes();
                let ty = self.type_name(dex, field.ty)?;
                // Flag static ditentukan oleh daftar tempat field berada.
                let access_flags = if is_static {
                    encoded.access_flags | access::STATIC
                } else {
                    encoded.access_flags & !access::STATIC
                };
                modifiers::field(access_flags, class.is_interface())
                    .map_err(|reason| invalid(&class.name, reason))?;
                let sig = self.intern(name, ty)?;
                let field = FieldRef(next_id(self.fields.len())?);
                types.push(FieldType::of(ty));
                class.fields.push(field);
                class.declared_fields.insert(sig, field);
                self.fields.push(Field {
                    class: id,
                    sig,
                    access_flags,
                    offset: 0,
                });
            }
            let layout = lay_out(if is_static { 0 } else { start }, &types)?;
            for (field, offset) in self.fields[first..].iter_mut().zip(layout.offsets) {
                field.offset = offset;
            }
            if is_static {
                class.static_size = layout.end;
                class.static_reference_offsets = layout.reference_offsets;
            } else {
                // Header objek 8 byte selalu ada, walau Object tidak mendeklarasikannya.
                class.instance_size = layout.end.max(8);
                class.reference_offsets.extend(layout.reference_offsets);
            }
        }
        Ok(())
    }

    /// Mengembalikan method virtual yang dideklarasikan kelas ini.
    fn link_methods(
        &mut self,
        class: &mut Class,
        id: ClassId,
        dex: u32,
        data: &ClassData,
    ) -> Result<Vec<MethodRef>> {
        let mut virtuals = Vec::with_capacity(data.virtual_methods.len());
        let direct = data.direct_methods.iter().map(|method| (false, method));
        let declared = data.virtual_methods.iter().map(|method| (true, method));
        for (is_virtual, encoded) in direct.chain(declared) {
            let (name, proto) = self.method_parts(dex, encoded.method)?;
            modifiers::method(encoded.access_flags, name, &proto, class.is_interface())
                .map_err(|reason| invalid(&class.name, reason))?;
            // Badan milik `core-oj` membaca `ifTable`, yang tidak diisi VM ini: pakai native.
            // shortcut: dua method ini saja; isi `ifTable` kalau ada kode lain yang membacanya.
            let replaced = &*class.name == b"Ljava/lang/Class;"
                && (name == b"isInstance" || name == b"isAssignableFrom")
                // shortcut: menu seleksi melayang dan seret-pindah teks butuh window yang
                // menumpuk; keduanya dimatikan sampai itu ada.
                || &*class.name == b"Landroid/widget/Editor;"
                    && (name == b"startSelectionActionModeAsync"
                        || name == b"startInsertionActionMode"
                        || name == b"startDragAndDrop");
            let sig = self.intern(name, &proto)?;
            let method = MethodRef(next_id(self.methods.len())?);
            self.methods.push(Method {
                class: id,
                sig,
                access_flags: match replaced {
                    true => encoded.access_flags | access::NATIVE,
                    false => encoded.access_flags,
                },
                code: encoded
                    .code_off
                    .filter(|_| !replaced)
                    .map(|offset| (dex, offset)),
                vtable_index: None,
            });
            class.methods.push(method);
            class.declared_methods.insert(sig, method);
            if is_virtual {
                virtuals.push(method);
            }
        }
        Ok(virtuals)
    }
}

enum Step {
    Done(ClassId),
    Needs((LoaderId, Box<[u8]>)),
}

fn empty_class(name: Box<[u8]>, loader: LoaderId) -> Class {
    Class {
        name,
        loader,
        access_flags: 0,
        superclass: None,
        interfaces: Vec::new(),
        all_interfaces: Vec::new(),
        component: None,
        is_primitive: false,
        definition: None,
        fields: Vec::new(),
        methods: Vec::new(),
        declared_fields: HashMap::new(),
        declared_methods: HashMap::new(),
        instance_size: 0,
        reference_offsets: Vec::new(),
        static_size: 0,
        static_reference_offsets: Vec::new(),
        vtable: Vec::new(),
        itables: HashMap::new(),
    }
}
