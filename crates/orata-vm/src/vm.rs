//! Objek di heap milik satu proses VM: kelas, array, string, field, dan GC.
//!
//! Kode di luar crate hanya memegang [`Handle`]. Objek yang ditunjuk handle adalah root,
//! jadi GC tidak bisa membebaskannya selama scope handle itu masih hidup.

use std::collections::HashMap;
use std::fmt;

use orata_dex::EncodedValue;

use crate::class::{ClassId, FieldRef};
use crate::error::{ErrorKind, LinkError};
use crate::gc::{self, ARRAY_LENGTH, ReferenceKind, Shape, Statics, Types, array_data};
use crate::heap::{Heap, ObjRef};
use crate::interp::Machine;
use crate::layout::FieldType;
use crate::linker::Linker;

const STRING_COUNT: u32 = 8;
const STRING_CHARS: u32 = 16;

#[derive(Debug, Clone, Copy)]
pub struct HeapConfig {
    /// Batas halaman yang di-commit, dalam byte. Harus di bawah 4 GiB.
    pub limit: usize,
    /// GC di setiap alokasi, dan memori bekas diisi pola.
    pub stress: bool,
}

impl Default for HeapConfig {
    fn default() -> Self {
        Self {
            limit: 256 << 20,
            stress: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeapStats {
    pub objects: usize,
    pub used: usize,
    pub committed: usize,
    pub collections: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VmError {
    /// Objek exception-nya sudah ada: [`Vm::out_of_memory_error`].
    OutOfMemory,
    Link(LinkError),
    NullPointer,
    NegativeArraySize(i32),
    ArrayIndexOutOfBounds {
        index: i32,
        length: i32,
    },
    /// Operasi yang tidak cocok dengan tipe objeknya.
    Invalid(&'static str),
}

impl fmt::Display for VmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfMemory => f.write_str("java.lang.OutOfMemoryError"),
            Self::Link(error) => error.fmt(f),
            Self::NullPointer => f.write_str("java.lang.NullPointerException"),
            Self::NegativeArraySize(length) => {
                write!(f, "java.lang.NegativeArraySizeException: {length}")
            }
            Self::ArrayIndexOutOfBounds { index, length } => write!(
                f,
                "java.lang.ArrayIndexOutOfBoundsException: length={length}; index={index}"
            ),
            Self::Invalid(reason) => f.write_str(reason),
        }
    }
}

impl std::error::Error for VmError {}

impl From<LinkError> for VmError {
    fn from(error: LinkError) -> Self {
        Self::Link(error)
    }
}

impl From<orata_dex::DexError> for VmError {
    fn from(error: orata_dex::DexError) -> Self {
        Self::Link(error.into())
    }
}

pub type Result<T> = std::result::Result<T, VmError>;

/// Referensi yang terdaftar sebagai root sampai scope-nya berakhir. `==` membandingkan
/// handle-nya; untuk objeknya pakai [`Vm::is_same`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Handle {
    index: u32,
    serial: u64,
}

impl Handle {
    pub const NULL: Self = Self {
        index: u32::MAX,
        serial: 0,
    };
}

/// Referensi yang hidup sampai [`Vm::release`].
#[derive(Debug, PartialEq, Eq)]
pub struct Global {
    index: usize,
    serial: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Value {
    Boolean(bool),
    Byte(i8),
    Char(u16),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    Reference(Handle),
}

/// Kelas yang dikenal VM, dan offset field yang dicari berdasarkan nama saat boot.
pub(crate) struct Known {
    pub object: ClassId,
    pub throwable: ClassId,
    pub thread: ClassId,
    pub detail_message: FieldRef,
    pub cause: FieldRef,
    pub backtrace: FieldRef,
    pub thread_id: u32,
    pub thread_daemon: u32,
    /// Monitor yang ditunggu `Thread.join`; hanya ada di `core-oj`.
    pub thread_lock: Option<u32>,
    class: ClassId,
    pub(crate) string: ClassId,
    soft: ClassId,
    weak: ClassId,
    phantom: ClassId,
    access_flags: u32,
    component_type: u32,
    primitive_type: u32,
    super_class: u32,
    pending_next: u32,
}

pub struct Vm<'a> {
    pub(crate) linker: Linker<'a>,
    pub(crate) heap: Heap,
    pub(crate) types: Types,
    pub(crate) known: Known,
    pub(crate) machine: Machine<'a>,
    stress: bool,
    /// Tulis setiap method yang dipanggil ke stderr.
    pub(crate) trace: bool,
    limit: usize,

    /// Objek `Class` per nomor kelas; null kalau belum dibuat.
    class_objects: Vec<ObjRef>,
    /// Kelas yang nilai awal static-nya belum diisi.
    pending_values: Vec<ClassId>,
    failed_values: HashMap<ClassId, VmError>,

    locals: Vec<(ObjRef, u64)>,
    globals: Vec<Option<(ObjRef, u64)>>,
    serial: u64,
    /// Weak: entri hilang kalau string-nya tidak dipakai lagi.
    interned: HashMap<Box<[u16]>, ObjRef>,
    finalizable: Vec<ObjRef>,
    pending_finalize: Vec<ObjRef>,
    /// Daftar melingkar lewat `pendingNext`.
    cleared: ObjRef,
    pub(crate) oom: ObjRef,

    /// Byte hidup sesudah GC terakhir.
    live: usize,
    allocated_since_gc: usize,
    collections: u64,
}

fn align8(value: u32) -> u32 {
    value.next_multiple_of(8)
}

impl<'a> Vm<'a> {
    /// `linker` harus sudah berisi core library di loader boot.
    pub fn new(mut linker: Linker<'a>, config: HeapConfig) -> Result<Self> {
        let heap =
            Heap::new(config.limit).ok_or(VmError::Invalid("ukuran heap tidak bisa dipakai"))?;
        let mut load = |name: &str| linker.load_class(Linker::BOOT, name);
        let object = load("Ljava/lang/Object;")?;
        let class = load("Ljava/lang/Class;")?;
        let string = load("Ljava/lang/String;")?;
        let reference = load("Ljava/lang/ref/Reference;")?;
        let soft = load("Ljava/lang/ref/SoftReference;")?;
        let weak = load("Ljava/lang/ref/WeakReference;")?;
        let phantom = load("Ljava/lang/ref/PhantomReference;")?;
        let oom_class = load("Ljava/lang/OutOfMemoryError;")?;
        let throwable = load("Ljava/lang/Throwable;")?;
        let thread = load("Ljava/lang/Thread;")?;

        let field = |class, name, ty| -> Result<FieldRef> {
            Ok(linker.find_field(class, class, name, ty, false)?)
        };
        let detail_message = field(throwable, "detailMessage", "Ljava/lang/String;")?;
        let cause = field(throwable, "cause", "Ljava/lang/Throwable;")?;
        let backtrace = field(throwable, "backtrace", "Ljava/lang/Object;")?;

        let offset = |class, name, ty| -> Result<u32> {
            let field = linker.find_field(class, class, name, ty, false)?;
            Ok(linker.field(field).offset)
        };
        let known = Known {
            object,
            throwable,
            thread,
            detail_message,
            cause,
            backtrace,
            // `core-oj` menyimpan peer native di `nativePeer`; core library mini di `vmId`.
            thread_id: offset(thread, "nativePeer", "J")
                .or_else(|_| offset(thread, "vmId", "I"))?,
            thread_daemon: offset(thread, "daemon", "Z")?,
            thread_lock: offset(thread, "lock", "Ljava/lang/Object;").ok(),
            class,
            string,
            soft,
            weak,
            phantom,
            access_flags: offset(class, "accessFlags", "I")?,
            component_type: offset(class, "componentType", "Ljava/lang/Class;")?,
            primitive_type: offset(class, "primitiveType", "I")?,
            super_class: offset(class, "superClass", "Ljava/lang/Class;")?,
            pending_next: offset(reference, "pendingNext", "Ljava/lang/ref/Reference;")?,
        };
        let types = Types {
            shapes: Vec::new(),
            class_index: linker.class(class).instance_size,
            referent: offset(reference, "referent", "Ljava/lang/Object;")?,
            queue: offset(reference, "queue", "Ljava/lang/ref/ReferenceQueue;")?,
        };

        let mut vm = Self {
            linker,
            heap,
            types,
            known,
            machine: Machine::new(),
            stress: config.stress,
            trace: false,
            limit: config.limit,
            class_objects: Vec::new(),
            pending_values: Vec::new(),
            failed_values: HashMap::new(),
            locals: Vec::new(),
            globals: Vec::new(),
            serial: 0,
            interned: HashMap::new(),
            finalizable: Vec::new(),
            pending_finalize: Vec::new(),
            cleared: ObjRef::NULL,
            oom: ObjRef::NULL,
            live: 0,
            allocated_since_gc: 0,
            collections: 0,
        };
        // `Class` dibuat lebih dulu karena ia kelas dari semua objek `Class`, termasuk
        // dirinya. Superclass-nya baru bisa diisi sesudah `Object` ada.
        let class_object = vm.create_class_object(class)?;
        let object_object = vm.create_class_object(object)?;
        vm.heap
            .write_u32(class_object, vm.known.super_class, object_object.0);
        vm.settle_values();
        vm.oom = vm.scope(|vm| {
            let handle = vm.new_object(oom_class)?;
            Ok::<_, VmError>(vm.deref(handle))
        })?;
        Ok(vm)
    }

    pub fn linker(&self) -> &Linker<'a> {
        &self.linker
    }

    pub fn linker_mut(&mut self) -> &mut Linker<'a> {
        &mut self.linker
    }

    // Handle.

    fn next_serial(&mut self) -> u64 {
        self.serial += 1;
        self.serial
    }

    pub(crate) fn local(&mut self, object: ObjRef) -> Handle {
        if object.is_null() {
            return Handle::NULL;
        }
        let serial = self.next_serial();
        // Jumlah handle dibatasi memori host, jauh di bawah u32::MAX dalam praktik.
        let index = self.locals.len() as u32;
        self.locals.push((object, serial));
        Handle { index, serial }
    }

    /// # Panics
    ///
    /// Kalau handle dipakai sesudah scope-nya berakhir. Itu bug di kode native.
    pub(crate) fn deref(&self, handle: Handle) -> ObjRef {
        if handle.index == u32::MAX {
            return ObjRef::NULL;
        }
        match self.locals.get(handle.index as usize) {
            Some(&(object, serial)) if serial == handle.serial => object,
            _ => panic!("handle dipakai sesudah scope-nya berakhir"),
        }
    }

    fn non_null(&self, handle: Handle) -> Result<ObjRef> {
        let object = self.deref(handle);
        if object.is_null() {
            Err(VmError::NullPointer)
        } else {
            Ok(object)
        }
    }

    /// Menjalankan `body`, lalu melepas semua handle yang dibuat di dalamnya.
    pub fn scope<R>(&mut self, body: impl FnOnce(&mut Self) -> R) -> R {
        let depth = self.locals.len();
        let result = body(self);
        self.locals.truncate(depth);
        result
    }

    /// Seperti [`Vm::scope`], tetapi satu objek hasil dipindahkan ke scope luar.
    pub fn scope_keeping(
        &mut self,
        body: impl FnOnce(&mut Self) -> Result<Handle>,
    ) -> Result<Handle> {
        let object = self.scope(|vm| body(vm).map(|handle| vm.deref(handle)))?;
        Ok(self.local(object))
    }

    pub fn is_null(&self, handle: Handle) -> bool {
        self.deref(handle).is_null()
    }

    /// `true` kalau keduanya menunjuk objek yang sama.
    pub fn is_same(&self, a: Handle, b: Handle) -> bool {
        self.deref(a) == self.deref(b)
    }

    pub fn global(&mut self, handle: Handle) -> Global {
        let object = self.deref(handle);
        let serial = self.next_serial();
        let index = self.globals.iter().position(Option::is_none);
        let index = index.unwrap_or_else(|| {
            self.globals.push(None);
            self.globals.len() - 1
        });
        self.globals[index] = Some((object, serial));
        Global { index, serial }
    }

    pub fn get_global(&mut self, global: &Global) -> Handle {
        match self.globals[global.index] {
            Some((object, serial)) if serial == global.serial => self.local(object),
            _ => Handle::NULL,
        }
    }

    pub fn release(&mut self, global: Global) {
        if let Some((_, serial)) = self.globals[global.index]
            && serial == global.serial
        {
            self.globals[global.index] = None;
        }
    }

    // Alokasi dan GC.

    fn allocate(&mut self, size: usize) -> Result<ObjRef> {
        // GC berikutnya sesudah alokasi sebanyak data hidup, minimal 8 MB.
        let threshold = self.live.max((self.limit / 4).min(8 << 20));
        if self.stress || self.allocated_since_gc >= threshold {
            self.collect_keeping_soft(true);
        }
        // Dua kesempatan lagi: GC biasa, lalu GC yang juga melepas soft reference.
        for preserve_soft in [None, Some(true), Some(false)] {
            if let Some(preserve_soft) = preserve_soft {
                self.collect_keeping_soft(preserve_soft);
            }
            if let Some(object) = self.heap.allocate(size) {
                self.allocated_since_gc += size;
                return Ok(object);
            }
        }
        Err(VmError::OutOfMemory)
    }

    /// GC penuh. Soft reference dipertahankan.
    pub fn collect(&mut self) {
        self.collect_keeping_soft(true);
    }

    fn collect_keeping_soft(&mut self, preserve_soft: bool) {
        let roots = (self.locals.iter().map(|(object, _)| *object))
            .chain(self.globals.iter().flatten().map(|(object, _)| *object))
            .chain(self.class_objects.iter().copied())
            .chain(self.pending_finalize.iter().copied())
            .chain([self.cleared, self.oom])
            .chain(self.machine.roots());
        let marked = gc::mark(
            &mut self.heap,
            &self.types,
            roots,
            preserve_soft,
            &mut self.finalizable,
        );
        self.pending_finalize.extend(marked.finalize);
        let heap = &self.heap;
        self.interned.retain(|_, object| heap.is_marked(*object));
        self.machine.monitors.sweep(heap);
        self.heap.sweep(self.stress);

        let next = self.known.pending_next;
        for reference in marked.cleared {
            if self.cleared.is_null() {
                self.heap.write_u32(reference, next, reference.0);
                self.cleared = reference;
            } else {
                let after = self.heap.read_u32(self.cleared, next);
                self.heap.write_u32(reference, next, after);
                self.heap.write_u32(self.cleared, next, reference.0);
            }
        }
        self.live = self.heap.used;
        self.allocated_since_gc = 0;
        self.collections += 1;
    }

    pub(crate) fn heap_limit(&self) -> usize {
        self.limit
    }

    pub fn stats(&self) -> HeapStats {
        HeapStats {
            objects: self.heap.objects,
            used: self.heap.used,
            committed: self.heap.committed(),
            collections: self.collections,
        }
    }

    /// `OutOfMemoryError` yang dibuat saat boot, supaya bisa dilempar saat heap penuh.
    pub fn out_of_memory_error(&mut self) -> Handle {
        self.local(self.oom)
    }

    /// `Reference` yang dikosongkan sejak panggilan terakhir, dirangkai melingkar lewat
    /// `pendingNext` untuk `ReferenceQueue.add`. Null kalau tidak ada.
    pub fn take_cleared_references(&mut self) -> Handle {
        let head = std::mem::take(&mut self.cleared);
        self.local(head)
    }

    /// Objek berikutnya yang `finalize()`-nya harus dijalankan.
    pub fn take_finalizable(&mut self) -> Option<Handle> {
        let object = self.pending_finalize.pop()?;
        Some(self.local(object))
    }

    // Kelas.

    fn existing_class_object(&self, class: ClassId) -> ObjRef {
        self.class_objects
            .get(class.index())
            .copied()
            .unwrap_or_default()
    }

    /// Membuat objek `Class` beserta milik superclass dan tipe elemennya, tanpa rekursi.
    fn ensure_class_object(&mut self, class: ClassId) -> Result<ObjRef> {
        let mut stack = vec![class];
        while let Some(&current) = stack.last() {
            if !self.existing_class_object(current).is_null() {
                stack.pop();
                continue;
            }
            let linked = self.linker.class(current);
            let missing = [linked.superclass, linked.component]
                .into_iter()
                .flatten()
                .find(|&id| self.existing_class_object(id).is_null());
            match missing {
                Some(id) => stack.push(id),
                None => {
                    self.create_class_object(current)?;
                }
            }
        }
        Ok(self.existing_class_object(class))
    }

    fn shape_of(&self, id: ClassId) -> (Shape, Statics) {
        let class = self.linker.class(id);
        let refs: Box<[u32]> = class.reference_offsets.as_slice().into();
        let shape = if let Some(component) = class.component {
            let element = FieldType::of(&self.linker.class(component).name);
            Shape::Array {
                element: element.size,
                references: element.is_reference,
            }
        } else if id == self.known.string {
            Shape::String
        } else if id == self.known.class {
            Shape::Class { refs }
        } else {
            Shape::Instance {
                size: class.instance_size,
                refs,
                reference: self.reference_kind(id),
                finalizable: self.linker.has_finalizer(id, self.known.object),
            }
        };
        let statics = Statics {
            base: align8(self.types.class_index + 4),
            refs: class.static_reference_offsets.as_slice().into(),
        };
        (shape, statics)
    }

    fn reference_kind(&self, mut id: ClassId) -> Option<ReferenceKind> {
        loop {
            if id == self.known.soft {
                return Some(ReferenceKind::Soft);
            }
            if id == self.known.weak {
                return Some(ReferenceKind::Weak);
            }
            if id == self.known.phantom {
                return Some(ReferenceKind::Phantom);
            }
            id = self.linker.class(id).superclass?;
        }
    }

    /// Objek `Class` superclass dan tipe elemennya harus sudah ada, kecuali saat boot.
    fn create_class_object(&mut self, id: ClassId) -> Result<ObjRef> {
        if id.index() >= self.class_objects.len() {
            self.class_objects.resize(id.index() + 1, ObjRef::NULL);
            self.types.shapes.resize_with(id.index() + 1, || None);
        }
        let (shape, statics) = self.shape_of(id);
        let size = statics.base as usize + self.linker.class(id).static_size as usize;
        self.types.shapes[id.index()] = Some((shape, statics));
        let object = self.allocate(size)?;

        let class_class = self.existing_class_object(self.known.class);
        let class_class = if id == self.known.class {
            object
        } else {
            class_class
        };
        let class = self.linker.class(id);
        let superclass = class.superclass.map(|id| self.existing_class_object(id));
        let component = class.component.map(|id| self.existing_class_object(id));
        let writes = [
            (0, class_class.0),
            (self.types.class_index, id.0),
            (self.known.access_flags, class.access_flags),
            (self.known.primitive_type, primitive_type(class)),
            (self.known.super_class, superclass.unwrap_or_default().0),
            (self.known.component_type, component.unwrap_or_default().0),
        ];
        for (offset, value) in writes {
            self.heap.write_u32(object, offset, value);
        }
        self.class_objects[id.index()] = object;
        self.pending_values.push(id);
        Ok(object)
    }

    /// Mengisi nilai awal static. Dilakukan di sini, bukan saat objek `Class` dibuat,
    /// supaya konstanta bertipe `Class` tidak menimbulkan rekursi.
    ///
    /// Kegagalan dicatat untuk kelasnya sendiri, dan dilaporkan saat kelas itu diminta.
    fn settle_values(&mut self) {
        while let Some(id) = self.pending_values.pop() {
            if let Err(error) = self.apply_values(id) {
                self.failed_values.insert(id, error);
            }
        }
    }

    fn apply_values(&mut self, id: ClassId) -> Result<()> {
        let values = self.linker.static_values(id)?;
        let fields: Vec<FieldRef> = self
            .linker
            .class(id)
            .fields
            .iter()
            .copied()
            .filter(|&field| self.linker.field(field).is_static())
            .collect();
        let object = self.existing_class_object(id);
        for (field, value) in fields.into_iter().zip(values) {
            let offset = self.static_offset(field)?;
            let ty = self.linker.field_type(field).first().copied();
            let (bytes, size): (u64, usize) = match (ty, value) {
                (Some(b'Z'), EncodedValue::Boolean(v)) => (v.into(), 1),
                (Some(b'B'), EncodedValue::Byte(v)) => (v as u64, 1),
                (Some(b'S'), EncodedValue::Short(v)) => (v as u64, 2),
                (Some(b'C'), EncodedValue::Char(v)) => (v.into(), 2),
                (Some(b'I'), EncodedValue::Int(v)) => (v as u64, 4),
                (Some(b'J'), EncodedValue::Long(v)) => (v as u64, 8),
                (Some(b'F'), EncodedValue::Float(v)) => (v.to_bits().into(), 4),
                (Some(b'D'), EncodedValue::Double(v)) => (v.to_bits(), 8),
                (Some(b'L' | b'['), EncodedValue::Null) => (0, 4),
                (Some(b'L'), EncodedValue::String(index)) => {
                    let units = self.linker.string_constant(id, index)?;
                    let string = self.intern_ref(&units)?;
                    (string.0.into(), 4)
                }
                (Some(b'L'), EncodedValue::Type(index)) => {
                    let class = self.linker.type_constant(id, index)?;
                    (self.ensure_class_object(class)?.0.into(), 4)
                }
                _ => {
                    return Err(VmError::Link(LinkError::new(
                        ErrorKind::ClassFormat,
                        format!(
                            "{}: nilai awal static tidak cocok dengan tipe field",
                            self.linker.descriptor(id)
                        ),
                    )));
                }
            };
            let bytes = bytes.to_le_bytes();
            match size {
                1 => self.heap.write(object, offset, [bytes[0]]),
                2 => self.heap.write(object, offset, [bytes[0], bytes[1]]),
                4 => self
                    .heap
                    .write(object, offset, [bytes[0], bytes[1], bytes[2], bytes[3]]),
                _ => self.heap.write(object, offset, bytes),
            }
        }
        Ok(())
    }

    /// Folder host yang menjadi folder data aplikasi. Tanpa ini semua akses file ditolak.
    pub fn set_data_dir(&mut self, folder: std::path::PathBuf) {
        self.machine.files.root = Some(folder);
    }

    /// Folder image berisi `system/` dan `product/`, tempat resource framework dibaca.
    /// APK aplikasi, yang terlihat sebagai `/data/app/base.apk`.
    pub fn set_apk(&mut self, file: std::path::PathBuf) {
        self.machine.assets.app = Some(file);
    }

    /// Tanpa ini laporan state activity diabaikan.
    pub fn set_activity_listener(&mut self, listener: crate::ActivityListener) {
        self.machine.activity = Some(listener);
    }

    /// Tanpa ini gambar window dibuang.
    /// Tanpa ini permintaan window dari aplikasi diabaikan.
    pub fn set_host_requests(&mut self, host: crate::HostRequests) {
        self.machine.host = Some(host);
    }

    /// Tanpa ini clipboard hanya di dalam aplikasi.
    pub fn set_clipboard(&mut self, clipboard: crate::Clipboard) {
        self.machine.clipboard = Some(clipboard);
    }

    pub fn set_presenter(&mut self, presenter: crate::Presenter) {
        self.machine.present = Some(presenter);
    }

    pub fn set_input(&mut self, input: std::sync::mpsc::Receiver<orata_ipc::Input>) {
        self.machine.input = Some(input);
    }

    pub fn set_system_dir(&mut self, folder: std::path::PathBuf) {
        self.machine.files.image = Some(folder.clone());
        self.machine.assets.system = Some(folder);
    }

    /// Menulis setiap method yang dipanggil ke stderr.
    pub fn set_trace(&mut self, trace: bool) {
        self.trace = trace;
    }

    /// Kelas yang diwakili sebuah objek `Class`.
    pub(crate) fn class_id_of(&self, object: ObjRef) -> Option<ClassId> {
        // shortcut: pencarian linear, hanya dipakai saat membuat dan memakai VarHandle.
        // Simpan nomornya di objek `Class` kalau pengukuran P5-01 menunjukkan ini mahal.
        let found = self.class_objects.iter().position(|&known| known == object);
        found
            .filter(|_| !object.is_null())
            .map(|index| ClassId(index as u32))
    }

    pub(crate) fn prepare(&mut self, class: ClassId) -> Result<ObjRef> {
        let object = self.ensure_class_object(class)?;
        self.settle_values();
        match self.failed_values.get(&class) {
            Some(error) => Err(error.clone()),
            None => Ok(object),
        }
    }

    pub fn class_object(&mut self, class: ClassId) -> Result<Handle> {
        let object = self.prepare(class)?;
        Ok(self.local(object))
    }

    pub fn class_of(&self, handle: Handle) -> Result<ClassId> {
        let object = self.non_null(handle)?;
        Ok(ClassId(self.types.class_of(&self.heap, object) as u32))
    }

    // Objek, array, dan field.

    pub fn new_object(&mut self, class: ClassId) -> Result<Handle> {
        let linked = self.linker.class(class);
        if linked.is_abstract() || linked.is_interface() || linked.component.is_some() {
            return Err(VmError::Invalid("kelas ini tidak bisa diinstansiasi"));
        }
        self.prepare(class)?;
        let Some((
            Shape::Instance {
                size, finalizable, ..
            },
            _,
        )) = self.types.shape(class.index())
        else {
            return Err(VmError::Invalid("String dan Class dibuat dengan cara lain"));
        };
        let (size, finalizable) = (*size as usize, *finalizable);
        let object = self.allocate(size)?;
        let class_object = self.existing_class_object(class);
        self.heap.write_u32(object, 0, class_object.0);
        if finalizable {
            self.finalizable.push(object);
        }
        Ok(self.local(object))
    }

    pub fn new_array(&mut self, class: ClassId, length: i32) -> Result<Handle> {
        self.prepare(class)?;
        let Some((Shape::Array { element, .. }, _)) = self.types.shape(class.index()) else {
            return Err(VmError::Invalid("bukan kelas array"));
        };
        let element = *element;
        let count = u64::try_from(length).map_err(|_| VmError::NegativeArraySize(length))?;
        let size = u64::from(array_data(element)) + count * u64::from(element);
        let size = usize::try_from(size)
            .ok()
            .filter(|&size| size <= self.limit)
            .ok_or(VmError::OutOfMemory)?;
        let object = self.allocate(size)?;
        let class_object = self.existing_class_object(class);
        self.heap.write_u32(object, 0, class_object.0);
        self.heap.write_u32(object, ARRAY_LENGTH, length as u32);
        Ok(self.local(object))
    }

    /// Apakah `width` byte mulai `offset` berada di isi `object`, di luar headernya.
    pub(crate) fn in_bounds(&self, object: ObjRef, offset: u64, width: u64) -> bool {
        let class = self.types.class_of(&self.heap, object);
        let Some((shape, _)) = self.types.shape(class) else {
            return false;
        };
        let length = || u64::from(self.array_length_of(object));
        let (start, end) = match shape {
            Shape::Instance { size, .. } => (8, u64::from(*size)),
            Shape::Array { element, .. } => {
                let data = u64::from(array_data(*element));
                (data, data + length() * u64::from(*element))
            }
            // Batas atas: isi String bisa satu byte per karakter.
            Shape::String => {
                let chars = u64::from(STRING_CHARS);
                (chars, chars + length() * 2)
            }
            Shape::Class { .. } => {
                let represented = self.heap.read_u32(object, self.types.class_index) as usize;
                let size = self.types.shape(represented).map_or(0, |(_, statics)| {
                    let id = ClassId(represented as u32);
                    u64::from(statics.base + self.linker.class(id).static_size)
                });
                (8, size)
            }
        };
        offset >= start && offset.checked_add(width).is_some_and(|last| last <= end)
    }

    /// Ukuran elemen, huruf pertama tipenya, dan panjangnya.
    fn array(&self, object: ObjRef) -> Result<(u32, u8, i32)> {
        let class = self.types.class_of(&self.heap, object);
        let Some((Shape::Array { element, .. }, _)) = self.types.shape(class) else {
            return Err(VmError::Invalid("bukan array"));
        };
        let component = self
            .linker
            .class(ClassId(class as u32))
            .component
            .ok_or(VmError::Invalid("bukan array"))?;
        let ty = self.linker.class(component).name.first().copied();
        let length = self.array_length_of(object) as i32;
        Ok((*element, ty.unwrap_or_default(), length))
    }

    /// `object` harus sudah dipastikan array.
    pub(crate) fn array_length_of(&self, object: ObjRef) -> u32 {
        self.heap.read_u32(object, ARRAY_LENGTH)
    }

    pub fn array_length(&self, handle: Handle) -> Result<i32> {
        let object = self.non_null(handle)?;
        self.array(object).map(|(.., length)| length)
    }

    /// Offset dan tipe elemen ke-`index`.
    pub(crate) fn element(&self, object: ObjRef, index: i32) -> Result<(u32, u8)> {
        let (element, ty, length) = self.array(object)?;
        if index < 0 || index >= length {
            return Err(VmError::ArrayIndexOutOfBounds { index, length });
        }
        Ok((array_data(element) + index as u32 * element, ty))
    }

    pub fn array_get(&mut self, handle: Handle, index: i32) -> Result<Value> {
        let object = self.non_null(handle)?;
        let (offset, ty) = self.element(object, index)?;
        Ok(self.load(object, offset, ty))
    }

    /// Tipe referensinya tidak diperiksa terhadap tipe elemen; itu tugas pemanggil
    /// (`ArrayStoreException`).
    pub fn array_set(&mut self, handle: Handle, index: i32, value: Value) -> Result<()> {
        let object = self.non_null(handle)?;
        let (offset, ty) = self.element(object, index)?;
        self.store(object, offset, ty, value)
    }

    fn load(&mut self, object: ObjRef, offset: u32, ty: u8) -> Value {
        let heap = &self.heap;
        match ty {
            b'Z' => Value::Boolean(heap.read::<1>(object, offset)[0] != 0),
            b'B' => Value::Byte(i8::from_le_bytes(heap.read(object, offset))),
            b'C' => Value::Char(u16::from_le_bytes(heap.read(object, offset))),
            b'S' => Value::Short(i16::from_le_bytes(heap.read(object, offset))),
            b'I' => Value::Int(i32::from_le_bytes(heap.read(object, offset))),
            b'J' => Value::Long(i64::from_le_bytes(heap.read(object, offset))),
            b'F' => Value::Float(f32::from_le_bytes(heap.read(object, offset))),
            b'D' => Value::Double(f64::from_le_bytes(heap.read(object, offset))),
            _ => {
                let target = heap.read_ref(object, offset);
                Value::Reference(self.local(target))
            }
        }
    }

    /// Jenis nilai harus cocok: GC mengandalkan slot referensi hanya berisi referensi.
    fn store(&mut self, object: ObjRef, offset: u32, ty: u8, value: Value) -> Result<()> {
        let mismatch = Err(VmError::Invalid("jenis nilai tidak cocok dengan tipenya"));
        match (ty, value) {
            (b'Z', Value::Boolean(v)) => self.heap.write(object, offset, [u8::from(v)]),
            (b'B', Value::Byte(v)) => self.heap.write(object, offset, v.to_le_bytes()),
            (b'C', Value::Char(v)) => self.heap.write(object, offset, v.to_le_bytes()),
            (b'S', Value::Short(v)) => self.heap.write(object, offset, v.to_le_bytes()),
            (b'I', Value::Int(v)) => self.heap.write(object, offset, v.to_le_bytes()),
            (b'J', Value::Long(v)) => self.heap.write(object, offset, v.to_le_bytes()),
            (b'F', Value::Float(v)) => self.heap.write(object, offset, v.to_le_bytes()),
            (b'D', Value::Double(v)) => self.heap.write(object, offset, v.to_le_bytes()),
            (b'L' | b'[', Value::Reference(handle)) => {
                let target = self.deref(handle);
                self.heap.write_u32(object, offset, target.0);
            }
            _ => return mismatch,
        }
        Ok(())
    }

    /// Offset dan tipe field instance, kalau `object` memang memilikinya.
    pub(crate) fn field_address(&self, object: ObjRef, field: FieldRef) -> Result<(u32, u8)> {
        let declared = self.linker.field(field);
        let mut class = Some(ClassId(self.types.class_of(&self.heap, object) as u32));
        while class.is_some_and(|id| id != declared.class) {
            class = class.and_then(|id| self.linker.class(id).superclass);
        }
        if class.is_none() || declared.is_static() {
            return Err(VmError::Invalid("objek tidak punya field ini"));
        }
        let ty = self.linker.field_type(field).first().copied();
        Ok((declared.offset, ty.unwrap_or_default()))
    }

    /// Isi slot sebagai bit register: yang sempit diperluas seperti `iget`.
    pub(crate) fn read_raw(&self, object: ObjRef, offset: u32, ty: u8) -> u64 {
        let heap = &self.heap;
        match ty {
            b'Z' => heap.read::<1>(object, offset)[0].into(),
            b'B' => u64::from(i32::from(i8::from_le_bytes(heap.read(object, offset))) as u32),
            b'C' => u16::from_le_bytes(heap.read(object, offset)).into(),
            b'S' => u64::from(i32::from(i16::from_le_bytes(heap.read(object, offset))) as u32),
            b'J' | b'D' => u64::from_le_bytes(heap.read(object, offset)),
            _ => u32::from_le_bytes(heap.read(object, offset)).into(),
        }
    }

    /// Untuk slot referensi, `bits` harus referensi yang sah atau 0.
    pub(crate) fn write_raw(&mut self, object: ObjRef, offset: u32, ty: u8, bits: u64) {
        let bytes = bits.to_le_bytes();
        let heap = &mut self.heap;
        match ty {
            b'Z' | b'B' => heap.write(object, offset, [bytes[0]]),
            b'C' | b'S' => heap.write(object, offset, [bytes[0], bytes[1]]),
            b'J' | b'D' => heap.write(object, offset, bytes),
            _ => heap.write(object, offset, [bytes[0], bytes[1], bytes[2], bytes[3]]),
        }
    }

    pub fn get_field(&mut self, handle: Handle, field: FieldRef) -> Result<Value> {
        let object = self.non_null(handle)?;
        let (offset, ty) = self.field_address(object, field)?;
        Ok(self.load(object, offset, ty))
    }

    pub fn set_field(&mut self, handle: Handle, field: FieldRef, value: Value) -> Result<()> {
        let object = self.non_null(handle)?;
        let (offset, ty) = self.field_address(object, field)?;
        self.store(object, offset, ty, value)
    }

    fn static_offset(&self, field: FieldRef) -> Result<u32> {
        let declared = self.linker.field(field);
        match self.types.shape(declared.class.index()) {
            Some((_, statics)) if declared.is_static() => Ok(statics.base + declared.offset),
            _ => Err(VmError::Invalid("bukan field static")),
        }
    }

    pub(crate) fn static_field(&mut self, field: FieldRef) -> Result<(ObjRef, u32, u8)> {
        let object = self.prepare(self.linker.field(field).class)?;
        let offset = self.static_offset(field)?;
        let ty = self.linker.field_type(field).first().copied();
        Ok((object, offset, ty.unwrap_or_default()))
    }

    /// Tidak menjalankan `<clinit>`; itu tugas pemanggil lewat [`crate::initialize`].
    pub fn get_static(&mut self, field: FieldRef) -> Result<Value> {
        let (object, offset, ty) = self.static_field(field)?;
        Ok(self.load(object, offset, ty))
    }

    pub fn set_static(&mut self, field: FieldRef, value: Value) -> Result<()> {
        let (object, offset, ty) = self.static_field(field)?;
        self.store(object, offset, ty, value)
    }

    // String.

    fn new_string_ref(&mut self, units: &[u16]) -> Result<ObjRef> {
        let length = u32::try_from(units.len())
            .ok()
            .filter(|&length| length <= i32::MAX as u32 >> 1)
            .ok_or(VmError::OutOfMemory)?;
        // Satu byte per karakter kalau semuanya ada di rentang 1 sampai 127.
        let wide = units.iter().any(|&unit| unit == 0 || unit > 127);
        let size = STRING_CHARS as usize + units.len() * if wide { 2 } else { 1 };
        self.prepare(self.known.string)?;
        let object = self.allocate(size)?;
        let class_object = self.existing_class_object(self.known.string);
        self.heap.write_u32(object, 0, class_object.0);
        self.heap
            .write_u32(object, STRING_COUNT, length << 1 | u32::from(wide));
        for (offset, &unit) in (0..).zip(units) {
            if wide {
                self.heap
                    .write(object, STRING_CHARS + offset * 2, unit.to_le_bytes());
            } else {
                self.heap.write(object, STRING_CHARS + offset, [unit as u8]);
            }
        }
        Ok(object)
    }

    pub fn new_string(&mut self, units: &[u16]) -> Result<Handle> {
        let object = self.new_string_ref(units)?;
        Ok(self.local(object))
    }

    /// Isi string sebagai UTF-16.
    pub fn string(&self, handle: Handle) -> Result<Vec<u16>> {
        let object = self.non_null(handle)?;
        let length = self.string_length(object)?;
        Ok((0..length)
            .map(|index| self.string_unit(object, index))
            .collect())
    }

    pub(crate) fn string_length(&self, object: ObjRef) -> Result<u32> {
        if self.types.class_of(&self.heap, object) != self.known.string.index() {
            return Err(VmError::Invalid("bukan String"));
        }
        Ok(self.heap.read_u32(object, STRING_COUNT) >> 1)
    }

    /// `object` harus `String` dan `index` di bawah panjangnya.
    pub(crate) fn string_unit(&self, object: ObjRef, index: u32) -> u16 {
        if self.heap.read_u32(object, STRING_COUNT) & 1 == 0 {
            self.heap.read::<1>(object, STRING_CHARS + index)[0].into()
        } else {
            u16::from_le_bytes(self.heap.read(object, STRING_CHARS + index * 2))
        }
    }

    fn intern_ref(&mut self, units: &[u16]) -> Result<ObjRef> {
        if let Some(&object) = self.interned.get(units) {
            return Ok(object);
        }
        let object = self.new_string_ref(units)?;
        self.interned.insert(units.into(), object);
        Ok(object)
    }

    /// `String` yang sama untuk isi yang sama, dipakai `const-string`.
    pub fn intern_units(&mut self, units: &[u16]) -> Result<Handle> {
        let object = self.intern_ref(units)?;
        Ok(self.local(object))
    }

    /// `String.intern()`.
    pub fn intern(&mut self, handle: Handle) -> Result<Handle> {
        let units = self.string(handle)?;
        let object = self.deref(handle);
        let interned = *self.interned.entry(units.into()).or_insert(object);
        Ok(self.local(interned))
    }
}

/// `primitiveType` seperti di ART: jenis di 16 bit bawah, log2 ukuran elemen di atasnya.
fn primitive_type(class: &crate::class::Class) -> u32 {
    let (kind, shift) = match (class.is_primitive, class.name.first()) {
        (true, Some(b'Z')) => (1, 0),
        (true, Some(b'B')) => (2, 0),
        (true, Some(b'C')) => (3, 1),
        (true, Some(b'S')) => (4, 1),
        (true, Some(b'I')) => (5, 2),
        (true, Some(b'J')) => (6, 3),
        (true, Some(b'F')) => (7, 2),
        (true, Some(b'D')) => (8, 3),
        (true, _) => (9, 0),
        (false, _) => (0, 2),
    };
    kind | shift << 16
}
