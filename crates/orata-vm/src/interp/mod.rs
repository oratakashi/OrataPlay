//! Interpreter: satu loop `match` atas opcode (ADR 0004).
//!
//! Register yang berisi referensi adalah root GC. Referensi mentah tidak pernah dipegang
//! melewati alokasi kecuali sudah ada di register atau di handle.

mod annotations;
mod arith;
mod asset_files;
mod assets;
mod charset;
mod core;
mod files;
mod fonts;
mod framework;
#[cfg(windows)]
mod graphics;
mod handles;
mod input_channel;
mod keyboard;
mod keycodes;
mod lang;
#[cfg(windows)]
mod lines;
mod mapped;
#[cfg(windows)]
mod matrix;
mod monitor;
mod motion;
mod nodes;
mod os;
mod parcel;
mod platform;
mod reflect;
mod regex;
#[cfg(windows)]
mod text;
mod theme;
mod thread;
mod throw;
mod velocity;
mod vsync;
mod xml_block;

use std::collections::HashMap;
use std::sync::Arc;

use orata_dex::{
    CodeItem, FieldIdx, Instruction, Item, MethodIdx, Opcode, Operands, Payload, TypeIdx,
};

use crate::class::{ClassId, FieldRef, MethodRef};
use crate::error::{ErrorKind, LinkError};
use crate::heap::{Heap, ObjRef};
use crate::init::{InitHost, InitState, InitStates, ThreadId, initialize};
use crate::linker::Linker;
use crate::native::NativeRegistry;
use crate::resolve::InvokeKind;
use crate::vm::VmError;

pub use thread::RunError;
use thread::{Cx, ThreadInfo};

/// Batas pemanggilan Java per thread, supaya rekursi tanpa akhir menjadi
/// `StackOverflowError`.
const MAX_FRAMES: usize = 16 << 10;
const MAX_REGISTERS: usize = 1 << 20;
/// Batas pemanggilan yang berekursi di stack host: `<clinit>` di dalam `<clinit>`.
const MAX_NESTING: u32 = 64;

/// Kenapa eksekusi tidak berlanjut ke instruksi berikutnya.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unwind {
    /// Objek exception-nya ada di [`Stack::exception`].
    Thrown,
    /// Proses Java selesai; thread daemon berhenti tanpa menjalankan handler.
    Exit,
}

type Exec<T = ()> = Result<T, Unwind>;

struct MethodCode<'a> {
    item: CodeItem<'a>,
    dex: u32,
}

struct Frame<'a> {
    method: MethodRef,
    code: Arc<MethodCode<'a>>,
    /// Instruksi yang sedang dijalankan. Di pemanggil, instruksi `invoke`-nya.
    pc: u32,
    /// Posisi register pertama di stack.
    base: usize,
    /// Dipanggil dari Rust, bukan dari instruksi `invoke`.
    entry: bool,
}

/// Semua status eksekusi satu thread Java. Semua referensi di sini adalah root.
#[derive(Default)]
struct Stack<'a> {
    frames: Vec<Frame<'a>>,
    values: Vec<u32>,
    refs: Vec<ObjRef>,
    /// Hasil `invoke` atau `filled-new-array` terakhir.
    result: (u64, ObjRef),
    /// Exception yang sedang dilempar.
    exception: ObjRef,
    /// Yang diambil `move-exception`.
    caught: ObjRef,
    /// Objek `java.lang.Thread` milik thread ini.
    thread: ObjRef,
    /// Objek yang monitornya dipegang, satu entri per `monitor-enter`.
    locked: Vec<ObjRef>,
    /// Objek yang dipegang native selama memanggil kode Java.
    held: Vec<ObjRef>,
}

/// Method `native` yang diimplementasikan VM.
#[derive(Debug, Clone, Copy)]
enum Native {
    HashCode,
    GetClass,
    Notify,
    NotifyAll,
    Wait,
    FillInStackTrace,
    Start,
    Join,
    IsAlive,
    Interrupt,
    IsInterrupted,
    Interrupted,
    CurrentThread,
    Status,
    Sleep,
    Park,
    Yield,
    Lookup,
    FindVarHandle,
    FindStaticVarHandle,
    Lang(lang::Lang),
    Core(core::Core),
    Reflect(reflect::Reflect),
    Platform(platform::Platform),
    File(files::Fs),
    Assets(assets::Call),
    Xml(xml_block::Call),
    AssetFile(asset_files::Call),
    Theme(theme::Call),
    Parcel(parcel::Call),
    Framework(framework::Framework),
    /// Method kelas proxy; isinya method interface yang diwakili.
    Proxy(crate::class::MethodRef),
    Memory(mapped::Memory),
    Regex(regex::RegexCall),
    Font(fonts::FontCall),
    Node(nodes::NodeCall),
    Motion(motion::MotionCall),
    Velocity(velocity::VelocityCall),
    Key(keyboard::KeyCall),
    Pipe(input_channel::PipeCall),
    #[cfg(windows)]
    Graphics(graphics::GraphicsCall),
    Os(os::Os),
    Icu(charset::Icu),
}

/// Nama lengkap native method yang sudah dimiliki VM.
pub fn builtin_natives() -> Vec<String> {
    natives().names().map(str::to_owned).collect()
}

fn natives() -> NativeRegistry<Native> {
    let mut registry = NativeRegistry::default();
    for (class, name, native) in [
        ("Object", "hashCode:()I", Native::HashCode),
        ("Object", "getClass:()Ljava/lang/Class;", Native::GetClass),
        ("Object", "notify:()V", Native::Notify),
        ("Object", "notifyAll:()V", Native::NotifyAll),
        ("Object", "wait:(J)V", Native::Wait),
        (
            "Throwable",
            "fillInStackTrace:()Ljava/lang/Throwable;",
            Native::FillInStackTrace,
        ),
        ("Thread", "start:()V", Native::Start),
        ("Thread", "join:(J)V", Native::Join),
        ("Thread", "isAlive:()Z", Native::IsAlive),
        ("Thread", "interrupt:()V", Native::Interrupt),
        ("Thread", "isInterrupted:()Z", Native::IsInterrupted),
        ("Thread", "interrupted:()Z", Native::Interrupted),
        (
            "Thread",
            "currentThread:()Ljava/lang/Thread;",
            Native::CurrentThread,
        ),
        // Belum ada virtual thread, jadi carrier thread selalu thread yang berjalan.
        (
            "Thread",
            "currentCarrierThread:()Ljava/lang/Thread;",
            Native::CurrentThread,
        ),
        ("Thread", "sleep:(J)V", Native::Sleep),
        ("Thread", "yield:()V", Native::Yield),
        // Nama `core-oj`.
        ("Object", "wait:(JI)V", Native::Wait),
        (
            "Thread",
            "nativeCreate:(Ljava/lang/Thread;JZ)V",
            Native::Start,
        ),
        ("Thread", "interrupt0:()V", Native::Interrupt),
        ("Thread", "nativeGetStatus:(Z)I", Native::Status),
        ("Thread", "sleep:(Ljava/lang/Object;JI)V", Native::Sleep),
        ("Thread", "yield0:()V", Native::Yield),
    ] {
        registry.register(format!("Ljava/lang/{class};.{name}"), native);
    }
    registry.register("Ljdk/internal/misc/Unsafe;.park:(ZJ)V", Native::Park);
    let lookup = "Ljava/lang/invoke/MethodHandles";
    let returns = "Ljava/lang/invoke/VarHandle;";
    let find = "(Ljava/lang/Class;Ljava/lang/String;Ljava/lang/Class;)";
    registry.register(
        format!("{lookup};.lookup:(){lookup}$Lookup;"),
        Native::Lookup,
    );
    for (name, native) in [
        ("findVarHandle", Native::FindVarHandle),
        ("findStaticVarHandle", Native::FindStaticVarHandle),
    ] {
        registry.register(format!("{lookup}$Lookup;.{name}:{find}{returns}"), native);
    }
    for (name, native) in lang::NATIVES {
        registry.register(*name, Native::Lang(*native));
    }
    // Nama `core-oj` untuk native yang sama.
    for (name, native) in [
        (
            "Ljava/lang/Object;.identityHashCodeNative:(Ljava/lang/Object;)I",
            lang::Lang::IdentityHash,
        ),
        (
            "Ljava/lang/Class;.getNameNative:()Ljava/lang/String;",
            lang::Lang::ClassName,
        ),
        (
            "Ljava/lang/reflect/Array;.createObjectArray:(Ljava/lang/Class;I)Ljava/lang/Object;",
            lang::Lang::NewArray,
        ),
        (
            "Ljava/lang/Object;.internalClone:()Ljava/lang/Object;",
            lang::Lang::Clone,
        ),
        ("Ljava/lang/Runtime;.nativeExit:(I)V", lang::Lang::Exit),
    ] {
        registry.register(name, Native::Lang(native));
    }
    for (name, native) in [
        core::NATIVES,
        core::CHARACTER,
        core::STRING,
        core::UNSAFE,
        core::ACCESSORS,
    ]
    .concat()
    {
        registry.register(name, Native::Core(native));
    }
    // `sun.misc.Unsafe` punya native yang sama dengan nama lama.
    for (name, native) in [core::UNSAFE, core::ACCESSORS].concat() {
        let sun = name
            .replace("Ljdk/internal/misc/", "Lsun/misc/")
            .replace("compareAndSet", "compareAndSwap")
            .replace("Reference", "Object");
        if sun.contains(";.put") && sun.contains("Volatile:") {
            let ordered = sun
                .replace(";.put", ";.putOrdered")
                .replace("Volatile:", ":");
            registry.register(ordered, Native::Core(native));
        }
        registry.register(sun, Native::Core(native));
    }
    for (name, native) in reflect::NATIVES {
        registry.register(*name, Native::Reflect(*native));
    }
    for (name, native) in [platform::NATIVES, platform::PROPERTIES].concat() {
        registry.register(name, Native::Platform(native));
    }
    for (name, native) in regex::NATIVES {
        registry.register(*name, Native::Regex(*native));
    }
    for (name, native) in fonts::NATIVES {
        registry.register(*name, Native::Font(*native));
    }
    // Skia hanya di-build untuk Windows, satu-satunya host produk.
    #[cfg(windows)]
    for (name, native) in graphics::NATIVES {
        registry.register(*name, Native::Graphics(*native));
    }
    for (name, native) in keyboard::NATIVES {
        registry.register(*name, Native::Key(*native));
    }
    for (name, native) in input_channel::NATIVES {
        registry.register(*name, Native::Pipe(*native));
    }
    for (name, native) in motion::NATIVES {
        registry.register(*name, Native::Motion(*native));
    }
    #[cfg(windows)]
    for (name, native) in motion::MATRIX_NATIVES {
        registry.register(*name, Native::Motion(*native));
    }
    for (name, native) in velocity::NATIVES {
        registry.register(*name, Native::Velocity(*native));
    }
    for (name, native) in nodes::NATIVES {
        registry.register(*name, Native::Node(*native));
    }
    for (name, native) in mapped::NATIVES {
        registry.register(*name, Native::Memory(*native));
    }
    for (name, native) in framework::NATIVES {
        registry.register(*name, Native::Framework(*native));
    }
    for (name, native) in parcel::NATIVES {
        registry.register(*name, Native::Parcel(*native));
    }
    for (name, native) in theme::NATIVES {
        registry.register(*name, Native::Theme(*native));
    }
    for (name, native) in asset_files::NATIVES {
        registry.register(*name, Native::AssetFile(*native));
    }
    for (name, native) in xml_block::NATIVES {
        registry.register(*name, Native::Xml(*native));
    }
    for (name, native) in assets::NATIVES {
        registry.register(*name, Native::Assets(*native));
    }
    for (name, native) in files::NATIVES {
        registry.register(*name, Native::File(*native));
    }
    for (name, native) in os::NATIVES {
        registry.register(*name, Native::Os(*native));
    }
    for (name, native) in charset::NATIVES {
        registry.register(*name, Native::Icu(*native));
    }
    registry
}

/// Status interpreter yang dimiliki [`Vm`], sehingga GC melihat semua stack.
pub(crate) struct Machine<'a> {
    /// Stack thread yang sedang memegang lock VM.
    stack: Stack<'a>,
    parked: HashMap<u32, Stack<'a>>,
    threads: HashMap<u32, ThreadInfo>,
    next_thread: u32,
    pub(crate) monitors: monitor::Monitors,
    init: InitStates,
    /// Hasil method yang dipanggil [`Vm::run`].
    returned: ObjRef,
    code: HashMap<MethodRef, Arc<MethodCode<'a>>>,
    methods: HashMap<(ClassId, u32, InvokeKind), MethodRef>,
    fields: HashMap<(ClassId, u32, bool), FieldRef>,
    types: HashMap<(ClassId, u32), ClassId>,
    bound: HashMap<MethodRef, Native>,
    registry: NativeRegistry<Native>,
    converters: Vec<charset::Converter>,
    properties: platform::Properties,
    pub(crate) files: files::Files,
    pub(crate) mappings: mapped::Mappings,
    pub(crate) fonts: fonts::Fonts,
    pub(crate) nodes: nodes::Nodes,
    #[cfg(windows)]
    pub(crate) graphics: graphics::Graphics,
    #[cfg(windows)]
    pub(crate) texts: text::Texts,
    pub(crate) activity: Option<crate::ActivityListener>,
    pub(crate) host: Option<crate::HostRequests>,
    pub(crate) clipboard: Option<crate::Clipboard>,
    pub(crate) present: Option<crate::Presenter>,
    pub(crate) input: Option<std::sync::mpsc::Receiver<orata_ipc::Input>>,
    /// Sudah ada frame window yang dikirim.
    presented: bool,
    pub(crate) regexes: regex::Regexes,
    queues: Vec<framework::Queue>,
    vsyncs: Vec<vsync::Vsync>,
    motions: Vec<motion::Motion>,
    trackers: Vec<velocity::Tracker>,
    keyboard: keyboard::Keyboard,
    pipes: input_channel::Pipes,
    parcels: Vec<Option<parcel::Parcel>>,
    pub(crate) assets: assets::Assets,
}

impl Machine<'_> {
    pub(crate) fn new() -> Self {
        Self {
            stack: Stack::default(),
            parked: HashMap::new(),
            threads: HashMap::new(),
            next_thread: 0,
            monitors: Default::default(),
            init: InitStates::default(),
            returned: ObjRef::NULL,
            code: HashMap::new(),
            methods: HashMap::new(),
            fields: HashMap::new(),
            types: HashMap::new(),
            bound: HashMap::new(),
            registry: natives(),
            converters: Vec::new(),
            properties: Default::default(),
            files: Default::default(),
            mappings: Default::default(),
            fonts: Default::default(),
            nodes: Default::default(),
            #[cfg(windows)]
            graphics: Default::default(),
            #[cfg(windows)]
            texts: Default::default(),
            activity: None,
            host: None,
            clipboard: None,
            present: None,
            input: None,
            presented: false,
            regexes: Default::default(),
            queues: Vec::new(),
            vsyncs: Vec::new(),
            motions: Vec::new(),
            trackers: Vec::new(),
            keyboard: Default::default(),
            pipes: Default::default(),
            parcels: Vec::new(),
            assets: assets::Assets::default(),
        }
    }

    /// Root dari frame, monitor, dan thread (ADR 0002).
    pub(crate) fn roots(&self) -> impl Iterator<Item = ObjRef> + '_ {
        let stacks = [&self.stack].into_iter().chain(self.parked.values());
        stacks
            .flat_map(|stack| {
                let single = [stack.result.1, stack.exception, stack.caught, stack.thread];
                stack
                    .refs
                    .iter()
                    .chain(&stack.locked)
                    .chain(&stack.held)
                    .copied()
                    .chain(single)
            })
            .chain([self.returned])
            .chain(
                self.parcels
                    .iter()
                    .flatten()
                    .flat_map(parcel::Parcel::objects),
            )
    }
}

/// Operand yang sudah diurai, nol untuk yang tidak dipakai.
#[derive(Default)]
struct Fields {
    a: usize,
    b: usize,
    c: usize,
    index: u32,
    literal: i64,
    offset: i32,
}

impl Fields {
    fn of(operands: Operands) -> Self {
        let mut fields = Self::default();
        let mut registers = |a: u16, b: u16, c: u16| {
            (fields.a, fields.b, fields.c) = (a.into(), b.into(), c.into());
        };
        match operands {
            Operands::None | Operands::Arguments { .. } | Operands::Polymorphic { .. } => {}
            Operands::A { a } => registers(a, 0, 0),
            Operands::AB { a, b } => registers(a, b, 0),
            Operands::ABC { a, b, c } => registers(a, b, c),
            Operands::Literal { a, value } => {
                registers(a, 0, 0);
                fields.literal = value;
            }
            Operands::BinaryLiteral { a, b, value } => {
                registers(a, b, 0);
                fields.literal = value.into();
            }
            Operands::Branch { offset } => fields.offset = offset,
            Operands::BranchA { a, offset } | Operands::Payload { a, offset } => {
                registers(a, 0, 0);
                fields.offset = offset;
            }
            Operands::BranchAB { a, b, offset } => {
                registers(a, b, 0);
                fields.offset = offset;
            }
            Operands::IndexA { a, index } => {
                registers(a, 0, 0);
                fields.index = index;
            }
            Operands::IndexAB { a, b, index } => {
                registers(a, b, 0);
                fields.index = index;
            }
        }
        if let Operands::Arguments { index, .. } = operands {
            fields.index = index;
        }
        fields
    }
}

/// Urutan varian `aget`, `iget`, dan kawan-kawan cocok dengan tipe di baris yang sama.
fn variant_matches(variant: u8, ty: u8) -> bool {
    let accepted: &[u8] = match variant {
        0 => b"IF",
        1 => b"JD",
        2 => b"L[",
        3 => b"Z",
        4 => b"B",
        5 => b"C",
        _ => b"S",
    };
    accepted.contains(&ty)
}

/// Jumlah register untuk parameter di descriptor seperti `(IJ)V`.
fn parameter_words(proto: &[u8]) -> usize {
    let mut words = 0;
    let mut index = 1;
    while let Some(&byte) = proto.get(index) {
        if byte == b')' {
            break;
        }
        words += if matches!(byte, b'J' | b'D') { 2 } else { 1 };
        while proto.get(index) == Some(&b'[') {
            index += 1;
        }
        if proto.get(index) == Some(&b'L') {
            while proto.get(index).is_some_and(|&byte| byte != b';') {
                index += 1;
            }
        }
        index += 1;
    }
    words
}

/// Dotted, untuk pesan exception: `java.lang.String`.
fn dotted(linker: &Linker<'_>, class: ClassId) -> String {
    let descriptor = linker.descriptor(class);
    let name = descriptor
        .strip_prefix('L')
        .and_then(|name| name.strip_suffix(';'));
    name.unwrap_or(&descriptor).replace('/', ".")
}

impl<'a> Cx<'_, '_, '_, 'a> {
    // Register frame teratas. Verifier menjamin semuanya ada di dalam frame.

    fn stack(&mut self) -> &mut Stack<'a> {
        &mut self.vm().machine.stack
    }

    fn base(&mut self) -> usize {
        self.stack().frames.last().map_or(0, |frame| frame.base)
    }

    fn get(&mut self, register: usize) -> u32 {
        let index = self.base() + register;
        self.stack().values[index]
    }

    fn object(&mut self, register: usize) -> ObjRef {
        let index = self.base() + register;
        self.stack().refs[index]
    }

    fn set_slot(&mut self, register: usize, value: u32, reference: ObjRef) {
        let index = self.base() + register;
        let stack = self.stack();
        stack.values[index] = value;
        stack.refs[index] = reference;
    }

    fn set(&mut self, register: usize, value: u32) {
        self.set_slot(register, value, ObjRef::NULL);
    }

    fn set_object(&mut self, register: usize, object: ObjRef) {
        self.set_slot(register, object.0, object);
    }

    fn read(&mut self, register: usize, wide: bool) -> u64 {
        let low = u64::from(self.get(register));
        if wide {
            low | u64::from(self.get(register + 1)) << 32
        } else {
            low
        }
    }

    fn write(&mut self, register: usize, wide: bool, bits: u64) {
        self.set(register, bits as u32);
        if wide {
            self.set(register + 1, (bits >> 32) as u32);
        }
    }

    fn non_null(&mut self, register: usize) -> Exec<ObjRef> {
        let object = self.object(register);
        if object.is_null() {
            Err(self.raise(VmError::NullPointer))
        } else {
            Ok(object)
        }
    }

    /// Mengubah kegagalan VM menjadi exception Java.
    fn check<T, E: Into<VmError>>(&mut self, result: Result<T, E>) -> Exec<T> {
        result.map_err(|error| self.raise(error.into()))
    }

    fn verify_error<T>(&mut self, message: &str) -> Exec<T> {
        let error = LinkError::new(ErrorKind::Verify, message);
        Err(self.raise(error.into()))
    }

    // Kelas.

    fn current_class(&mut self) -> ClassId {
        let method = self.stack().frames.last().map(|frame| frame.method);
        let vm = self.vm();
        method.map_or(vm.known.object, |method| vm.linker.method(method).class)
    }

    fn class_of(&mut self, object: ObjRef) -> ClassId {
        let vm = self.vm();
        ClassId(vm.types.class_of(&vm.heap, object) as u32)
    }

    fn resolve_type(&mut self, index: u32) -> Exec<ClassId> {
        let from = self.current_class();
        if let Some(&class) = self.vm().machine.types.get(&(from, index)) {
            return Ok(class);
        }
        let dex = self.stack().frames.last().map_or(0, |frame| frame.code.dex);
        let result = self.vm().linker.resolve_type(from, dex, TypeIdx(index));
        let class = self.check(result)?;
        self.vm().machine.types.insert((from, index), class);
        Ok(class)
    }

    fn resolve_field(&mut self, index: u32, is_static: bool) -> Exec<FieldRef> {
        let from = self.current_class();
        let key = (from, index, is_static);
        if let Some(&field) = self.vm().machine.fields.get(&key) {
            return Ok(field);
        }
        let linker = &mut self.vm().linker;
        let result = linker.resolve_field(from, FieldIdx(index), is_static);
        let field = self.check(result)?;
        self.vm().machine.fields.insert(key, field);
        Ok(field)
    }

    fn resolve_method(&mut self, index: u32, kind: InvokeKind) -> Exec<MethodRef> {
        let from = self.current_class();
        let key = (from, index, kind);
        if let Some(&method) = self.vm().machine.methods.get(&key) {
            return Ok(method);
        }
        let linker = &mut self.vm().linker;
        let result = linker.resolve_method(from, MethodIdx(index), kind);
        let method = self.check(result)?;
        self.vm().machine.methods.insert(key, method);
        Ok(method)
    }

    fn ensure_initialized(&mut self, class: ClassId) -> Exec {
        if self.vm().machine.init.get(class) == InitState::Done {
            return Ok(());
        }
        let thread = ThreadId(self.tid);
        initialize(self, thread, class)
    }

    // Pemanggilan.

    /// Menjalankan `method` sampai kembali. Hasilnya di [`Stack::result`].
    fn call(&mut self, method: MethodRef, arguments: &[(u32, ObjRef)]) -> Exec {
        if self.nesting >= MAX_NESTING {
            return Err(self.throw("Ljava/lang/StackOverflowError;", None));
        }
        let floor = self.stack().frames.len();
        self.invoke(method, arguments, true)?;
        self.nesting += 1;
        let result = self.execute(floor);
        self.nesting -= 1;
        result
    }

    fn execute(&mut self, floor: usize) -> Exec {
        while self.stack().frames.len() > floor {
            let mut outcome = self.step();
            if outcome == Err(Unwind::Thrown) {
                self.handle(floor)?;
                // Loop yang hanya berputar lewat exception juga harus bisa berpindah.
                outcome = self.safepoint();
            }
            if outcome.is_err() {
                while self.stack().frames.len() > floor {
                    self.pop();
                }
                return outcome;
            }
        }
        Ok(())
    }

    fn code(&mut self, method: MethodRef) -> Exec<Arc<MethodCode<'a>>> {
        if let Some(code) = self.vm().machine.code.get(&method) {
            return Ok(code.clone());
        }
        let linker = &self.vm().linker;
        let declared = linker.method(method);
        let Some((dex, offset)) = declared.code() else {
            let name = linker.method_name(method);
            let error = LinkError::new(ErrorKind::AbstractMethod, name);
            return Err(self.raise(error.into()));
        };
        let expected = parameter_words(linker.proto(method)) + usize::from(!declared.is_static());
        let file = &linker.dex[dex as usize];
        let loaded = file.code(offset).and_then(|item| {
            file.verify_code(&item)?;
            Ok(item)
        });
        let item = match loaded {
            Ok(item) if usize::from(item.ins_size) == expected => item,
            Ok(_) => return self.verify_error("ins_size tidak cocok dengan prototipe"),
            Err(error) => return self.verify_error(&error.to_string()),
        };
        let code = Arc::new(MethodCode { item, dex });
        self.vm().machine.code.insert(method, code.clone());
        Ok(code)
    }

    /// Method native langsung selesai; yang lain mendapat frame baru.
    fn invoke(&mut self, method: MethodRef, arguments: &[(u32, ObjRef)], entry: bool) -> Exec {
        if self.vm().trace {
            let name = self.vm().linker.method_name(method);
            eprintln!(
                "{:width$}{name}",
                "",
                width = self.stack().frames.len().min(40)
            );
        }
        if self.vm().linker.method(method).is_native() {
            self.native(method, arguments)?;
            if !entry {
                self.advance(3);
            }
            return Ok(());
        }
        let code = self.code(method)?;
        let registers = usize::from(code.item.registers_size);
        if usize::from(code.item.ins_size) != arguments.len() {
            return self.verify_error("jumlah argumen invoke salah");
        }
        let stack = self.stack();
        let base = stack.values.len();
        if stack.frames.len() >= MAX_FRAMES || base + registers > MAX_REGISTERS {
            return Err(self.throw("Ljava/lang/StackOverflowError;", None));
        }
        let locals = base + registers - arguments.len();
        stack.values.resize(locals, 0);
        stack.refs.resize(locals, ObjRef::NULL);
        stack
            .values
            .extend(arguments.iter().map(|(value, _)| value));
        stack
            .refs
            .extend(arguments.iter().map(|(_, object)| object));
        stack.frames.push(Frame {
            method,
            code,
            pc: 0,
            base,
            entry,
        });
        Ok(())
    }

    fn advance(&mut self, units: u32) {
        if let Some(frame) = self.stack().frames.last_mut() {
            frame.pc += units;
        }
    }

    fn pop(&mut self) -> bool {
        let stack = self.stack();
        let Some(frame) = stack.frames.pop() else {
            return true;
        };
        stack.values.truncate(frame.base);
        stack.refs.truncate(frame.base);
        frame.entry
    }

    /// Mencari handler untuk exception yang tertunda, frame demi frame sampai `floor`.
    fn handle(&mut self, floor: usize) -> Exec {
        let exception = self.stack().exception;
        let thrown = self.class_of(exception);
        while self.stack().frames.len() > floor {
            let Some((code, pc)) = self
                .stack()
                .frames
                .last()
                .map(|frame| (frame.code.clone(), frame.pc))
            else {
                break;
            };
            if let Some(handler) = code
                .item
                .handler_index(pc)
                .and_then(|index| code.item.handlers.get(index))
            {
                let from = self.current_class();
                let linker = &mut self.vm().linker;
                let typed = handler.typed.iter().find(|(ty, _)| {
                    // Tipe yang tidak bisa dimuat tidak menangkap apa pun.
                    linker
                        .resolve_type(from, code.dex, *ty)
                        .is_ok_and(|class| linker.is_assignable(thrown, class))
                });
                let target = typed.map(|(_, address)| *address).or(handler.catch_all);
                if let Some(target) = target {
                    let stack = self.stack();
                    stack.caught = stack.exception;
                    stack.exception = ObjRef::NULL;
                    if let Some(frame) = stack.frames.last_mut() {
                        frame.pc = target;
                    }
                    return Ok(());
                }
            }
            self.pop();
        }
        Err(Unwind::Thrown)
    }

    fn invoke_instruction(&mut self, instruction: Instruction) -> Exec {
        let Operands::Arguments { arguments, index } = instruction.operands else {
            return self.verify_error("invoke tidak didukung");
        };
        let kind = match instruction.opcode {
            Opcode::InvokeVirtual | Opcode::InvokeVirtualRange => InvokeKind::Virtual,
            Opcode::InvokeSuper | Opcode::InvokeSuperRange => InvokeKind::Super,
            Opcode::InvokeDirect | Opcode::InvokeDirectRange => InvokeKind::Direct,
            Opcode::InvokeStatic | Opcode::InvokeStaticRange => InvokeKind::Static,
            _ => InvokeKind::Interface,
        };
        let resolved = self.resolve_method(index, kind)?;
        // shortcut: satu alokasi per invoke; tulis langsung ke stack kalau pengukuran
        // di P5-01 menunjukkan ini mahal.
        let values: Vec<(u32, ObjRef)> = arguments
            .iter()
            .map(|register| {
                let register = register as usize;
                (self.get(register), self.object(register))
            })
            .collect();
        let caller = self.current_class();
        let receiver = if kind == InvokeKind::Static {
            caller
        } else {
            let object = values.first().map_or(ObjRef::NULL, |&(_, object)| object);
            if object.is_null() {
                return Err(self.raise(VmError::NullPointer));
            }
            let class = self.class_of(object);
            let linker = &self.vm().linker;
            // Interface yang tidak diimplementasikan ditangani `select_method`.
            let owner = linker.method(resolved).class;
            if !linker.class(owner).is_interface() && !linker.is_assignable(class, owner) {
                return self.verify_error("objek penerima bukan turunan pemilik method");
            }
            match kind {
                InvokeKind::Virtual | InvokeKind::Interface => class,
                _ => caller,
            }
        };
        let result = self.vm().linker.select_method(receiver, resolved, kind);
        let target = self.check(result)?;
        if kind == InvokeKind::Direct && self.is_string_constructor(target) {
            return self.construct_string(target, &values);
        }
        if kind == InvokeKind::Static {
            let class = self.vm().linker.method(target).class;
            self.ensure_initialized(class)?;
        }
        self.invoke(target, &values, false)?;
        self.safepoint()
    }

    fn is_string_constructor(&mut self, method: MethodRef) -> bool {
        let vm = self.vm();
        vm.linker.method(method).class == vm.known.string
            && vm.linker.method_name(method).contains(".<init>")
    }

    /// `String.<init>` dijalankan sebagai factory berparameter sama (`String.create` di core
    /// library mini, `StringFactory` di `core-oj`), lalu semua register yang memegang
    /// placeholder diganti hasilnya.
    fn construct_string(&mut self, init: MethodRef, values: &[(u32, ObjRef)]) -> Exec {
        let vm = self.vm();
        let proto = String::from_utf8_lossy(vm.linker.proto(init)).into_owned();
        let create = proto.replace(")V", ")Ljava/lang/String;");
        let string = vm.known.string;
        let found = vm
            .linker
            .lookup_signature("create", &create)
            .and_then(|sig| vm.linker.class(string).declared_methods.get(&sig).copied());
        let create = match found {
            Some(create) => create,
            None => self.string_factory(init, &create)?,
        };
        let placeholder = values.first().map_or(ObjRef::NULL, |&(_, object)| object);
        self.call(create, values.get(1..).unwrap_or_default())?;
        let created = self.stack().result.1;
        let base = self.base();
        let stack = self.stack();
        for index in base..stack.refs.len() {
            if stack.refs[index] == placeholder {
                stack.refs[index] = created;
                stack.values[index] = created.0;
            }
        }
        self.advance(3);
        self.safepoint()
    }

    /// Method `StringFactory` yang menggantikan konstruktor `String`, dipilih dari tipe
    /// parameter pertamanya seperti di ART.
    fn string_factory(&mut self, init: MethodRef, proto: &str) -> Exec<MethodRef> {
        let name = match proto.strip_prefix('(').unwrap_or_default() {
            rest if rest.starts_with(')') => "newEmptyString",
            rest if rest.starts_with("[B") => "newStringFromBytes",
            rest if rest.starts_with("[C") || rest.starts_with("II[C") => "newStringFromChars",
            rest if rest.starts_with("[I") => "newStringFromCodePoints",
            rest if rest.starts_with("Ljava/lang/StringBuffer;") => "newStringFromStringBuffer",
            rest if rest.starts_with("Ljava/lang/StringBuilder;") => "newStringFromStringBuilder",
            _ => "newStringFromString",
        };
        let factory = self.boot_class("Ljava/lang/StringFactory;")?;
        self.ensure_initialized(factory)?;
        let linker = &self.vm().linker;
        let found = linker
            .lookup_signature(name, proto)
            .and_then(|sig| linker.class(factory).declared_methods.get(&sig).copied());
        let missing = || LinkError::new(ErrorKind::NoSuchMethod, linker.method_name(init));
        found
            .ok_or_else(missing)
            .map_err(|error| self.raise(error.into()))
    }

    // Field dan array.

    fn instance_field(&mut self, fields: &Fields, variant: u8) -> Exec<(ObjRef, u32, u8)> {
        let field = self.resolve_field(fields.index, false)?;
        let object = self.non_null(fields.b)?;
        let result = self.vm().field_address(object, field);
        let (offset, ty) = self.check(result)?;
        if !variant_matches(variant, ty) {
            return self.verify_error("jenis iget atau iput tidak cocok dengan field");
        }
        Ok((object, offset, ty))
    }

    fn static_field(&mut self, fields: &Fields, variant: u8) -> Exec<(ObjRef, u32, u8)> {
        let field = self.resolve_field(fields.index, true)?;
        let class = self.vm().linker.field(field).class;
        self.ensure_initialized(class)?;
        let result = self.vm().static_field(field);
        let (object, offset, ty) = self.check(result)?;
        if !variant_matches(variant, ty) {
            return self.verify_error("jenis sget atau sput tidak cocok dengan field");
        }
        Ok((object, offset, ty))
    }

    fn element(&mut self, fields: &Fields, variant: u8) -> Exec<(ObjRef, u32, u8)> {
        let object = self.non_null(fields.b)?;
        let index = self.get(fields.c) as i32;
        let result = self.vm().element(object, index);
        let (offset, ty) = self.check(result)?;
        if !variant_matches(variant, ty) {
            return self.verify_error("jenis aget atau aput tidak cocok dengan array");
        }
        Ok((object, offset, ty))
    }

    /// `iget`, `sget`, dan `aget`: dari memori ke register `a`.
    fn load(&mut self, a: usize, (object, offset, ty): (ObjRef, u32, u8)) {
        let bits = self.vm().read_raw(object, offset, ty);
        match ty {
            b'L' | b'[' => self.set_object(a, ObjRef(bits as u32)),
            _ => self.write(a, matches!(ty, b'J' | b'D'), bits),
        }
    }

    fn store(&mut self, a: usize, (object, offset, ty): (ObjRef, u32, u8)) {
        let bits = match ty {
            // Hanya referensi dari `refs` yang boleh masuk slot referensi.
            b'L' | b'[' => self.object(a).0.into(),
            _ => self.read(a, matches!(ty, b'J' | b'D')),
        };
        self.vm().write_raw(object, offset, ty, bits);
    }

    /// `true` kalau `value` boleh disimpan di array dengan tipe elemen `component`.
    fn check_store(&mut self, array: ObjRef, value: ObjRef) -> Exec {
        if value.is_null() {
            return Ok(());
        }
        let (array, value) = (self.class_of(array), self.class_of(value));
        let linker = &self.vm().linker;
        match linker.class(array).component {
            Some(component) if linker.is_assignable(value, component) => Ok(()),
            _ => {
                let message = dotted(linker, value);
                Err(self.throw("Ljava/lang/ArrayStoreException;", Some(message)))
            }
        }
    }

    fn new_array(&mut self, class: ClassId, length: i32) -> Exec<ObjRef> {
        let result = self.vm().scope(|vm| {
            let array = vm.new_array(class, length)?;
            Ok::<_, VmError>(vm.deref(array))
        });
        self.check(result)
    }

    fn filled_new_array(&mut self, instruction: Instruction) -> Exec {
        let Operands::Arguments { arguments, index } = instruction.operands else {
            return self.verify_error("filled-new-array rusak");
        };
        let class = self.resolve_type(index)?;
        let linker = &self.vm().linker;
        let ty = linker
            .class(class)
            .component
            .and_then(|component| linker.descriptor(component).bytes().next());
        let Some(ty) = ty.filter(|ty| !matches!(ty, b'J' | b'D')) else {
            return self.verify_error("filled-new-array untuk tipe ini");
        };
        let array = self.new_array(class, arguments.len() as i32)?;
        // Disimpan di hasil lebih dulu supaya menjadi root.
        self.stack().result = (array.0.into(), array);
        for (position, register) in arguments.iter().enumerate() {
            let register = register as usize;
            let bits = if matches!(ty, b'L' | b'[') {
                let value = self.object(register);
                self.check_store(array, value)?;
                value.0.into()
            } else {
                u64::from(self.get(register))
            };
            let result = self.vm().element(array, position as i32);
            let (offset, _) = self.check(result)?;
            self.vm().write_raw(array, offset, ty, bits);
        }
        Ok(())
    }

    fn fill_array(&mut self, a: usize, width: u16, count: u32, data: &[u8]) -> Exec {
        let array = self.non_null(a)?;
        let class = self.class_of(array);
        let linker = &self.vm().linker;
        let size = linker.class(class).component.and_then(|component| {
            match linker.descriptor(component).bytes().next()? {
                b'Z' | b'B' => Some(1),
                b'C' | b'S' => Some(2),
                b'I' | b'F' => Some(4),
                b'J' | b'D' => Some(8),
                // Referensi tidak boleh diisi dari byte mentah.
                _ => None,
            }
        });
        if size != Some(width) {
            return self.verify_error("fill-array-data tidak cocok dengan array");
        }
        let length = self.vm().array_length_of(array);
        if count > length {
            let (index, length) = (length as i32, length as i32);
            return Err(self.raise(VmError::ArrayIndexOutOfBounds { index, length }));
        }
        let start = crate::gc::array_data(width.into());
        let heap: &mut Heap = &mut self.vm().heap;
        for (offset, &byte) in (start..).zip(data) {
            heap.write(array, offset, [byte]);
        }
        Ok(())
    }

    // Instruksi.

    fn step(&mut self) -> Exec {
        let Some((code, pc)) = self
            .stack()
            .frames
            .last()
            .map(|frame| (frame.code.clone(), frame.pc))
        else {
            return Ok(());
        };
        let Ok((Item::Instruction(instruction), units)) = code.item.instructions.decode(pc) else {
            return self.verify_error("instruksi tidak bisa dibaca");
        };
        let opcode = instruction.opcode;
        let byte = opcode as u8;
        let wide = opcode.info().wide;
        let f = Fields::of(instruction.operands);
        let mut next = pc + units;
        let payload = || {
            let address = pc.wrapping_add_signed(f.offset);
            match code.item.instructions.decode(address) {
                Ok((Item::Payload(payload), _)) => Some(payload),
                _ => None,
            }
        };

        use Opcode::*;
        match opcode {
            Nop => {}
            Move | MoveFrom16 | Move16 | MoveObject | MoveObjectFrom16 | MoveObject16 => {
                let (value, object) = (self.get(f.b), self.object(f.b));
                self.set_slot(f.a, value, object);
            }
            MoveWide | MoveWideFrom16 | MoveWide16 => {
                let value = self.read(f.b, true);
                self.write(f.a, true, value);
            }
            MoveResult | MoveResultWide => {
                let bits = self.stack().result.0;
                self.write(f.a, wide.a, bits);
            }
            MoveResultObject => {
                let object = self.stack().result.1;
                self.set_object(f.a, object);
            }
            MoveException => {
                let object = std::mem::take(&mut self.stack().caught);
                self.set_object(f.a, object);
            }
            ReturnVoid | Return | ReturnWide | ReturnObject => {
                let result = match opcode {
                    ReturnVoid => (0, ObjRef::NULL),
                    ReturnObject => (self.get(f.a).into(), self.object(f.a)),
                    _ => (self.read(f.a, wide.a), ObjRef::NULL),
                };
                let entry = self.pop();
                self.stack().result = result;
                if !entry {
                    self.advance(3);
                }
                return Ok(());
            }
            Const4 | Const16 | Const | ConstHigh16 => self.set(f.a, f.literal as u32),
            ConstWide16 | ConstWide32 | ConstWide | ConstWideHigh16 => {
                self.write(f.a, true, f.literal as u64);
            }
            ConstString | ConstStringJumbo => {
                let class = self.current_class();
                let index = orata_dex::StringIdx(f.index);
                let result = self.vm().linker.string_constant(class, index);
                let units = self.check(result)?;
                let result = self.vm().scope(|vm| {
                    let string = vm.intern_units(&units)?;
                    Ok::<_, VmError>(vm.deref(string))
                });
                let string = self.check(result)?;
                self.set_object(f.a, string);
            }
            ConstClass => {
                let class = self.resolve_type(f.index)?;
                let result = self.vm().prepare(class);
                let object = self.check(result)?;
                self.set_object(f.a, object);
            }
            MonitorEnter => {
                let object = self.non_null(f.a)?;
                self.monitor_enter(object)?;
                self.stack().locked.push(object);
            }
            MonitorExit => {
                let object = self.non_null(f.a)?;
                // `monitor-exit` yang melempar sudah dianggap selesai oleh handler-nya.
                self.monitor_exit(object)?;
                let locked = &mut self.stack().locked;
                if let Some(position) = locked.iter().rposition(|&held| held == object) {
                    locked.swap_remove(position);
                }
            }
            CheckCast | InstanceOf => {
                let register = if opcode == CheckCast { f.a } else { f.b };
                let class = self.resolve_type(f.index)?;
                let object = self.object(register);
                let actual = (!object.is_null()).then(|| self.class_of(object));
                let linker = &self.vm().linker;
                let is = actual.map(|actual| linker.is_assignable(actual, class));
                if opcode == InstanceOf {
                    self.set(f.a, u32::from(is == Some(true)));
                } else if is == Some(false) {
                    let actual = actual.map_or_else(String::new, |id| dotted(linker, id));
                    let message = format!("{actual} cannot be cast to {}", dotted(linker, class));
                    return Err(self.throw("Ljava/lang/ClassCastException;", Some(message)));
                }
            }
            ArrayLength => {
                let array = self.non_null(f.b)?;
                let class = self.class_of(array);
                if self.vm().linker.class(class).component.is_none() {
                    return self.verify_error("array-length untuk bukan array");
                }
                let length = self.vm().array_length_of(array);
                self.set(f.a, length);
            }
            NewInstance => {
                let class = self.resolve_type(f.index)?;
                self.ensure_initialized(class)?;
                let string = class == self.vm().known.string;
                let result = self.vm().scope(|vm| {
                    // `String` belum punya isi: tempatnya dipegang string kosong yang
                    // diganti saat `<init>` (seperti StringFactory di ART).
                    let object = if string {
                        vm.new_string(&[])?
                    } else {
                        vm.new_object(class)?
                    };
                    Ok::<_, VmError>(vm.deref(object))
                });
                let object = self.check(result)?;
                self.set_object(f.a, object);
            }
            NewArray => {
                let class = self.resolve_type(f.index)?;
                let length = self.get(f.b) as i32;
                let array = self.new_array(class, length)?;
                self.set_object(f.a, array);
            }
            FilledNewArray | FilledNewArrayRange => self.filled_new_array(instruction)?,
            FillArrayData => {
                let Some(Payload::ArrayData { width, count, data }) = payload() else {
                    return self.verify_error("payload fill-array-data rusak");
                };
                self.fill_array(f.a, width, count, data)?;
            }
            Throw => {
                let exception = self.non_null(f.a)?;
                let class = self.class_of(exception);
                let vm = self.vm();
                if !vm.linker.is_assignable(class, vm.known.throwable) {
                    return self.verify_error("throw untuk bukan Throwable");
                }
                self.stack().exception = exception;
                return Err(Unwind::Thrown);
            }
            Goto | Goto16 | Goto32 => next = pc.wrapping_add_signed(f.offset),
            PackedSwitch | SparseSwitch => {
                let value = self.get(f.a) as i32;
                let target = match payload() {
                    Some(Payload::PackedSwitch { first_key, targets }) => value
                        .checked_sub(first_key)
                        .and_then(|index| targets.get(usize::try_from(index).ok()?)),
                    Some(Payload::SparseSwitch { keys, targets }) => {
                        // Verifier menjamin kuncinya terurut.
                        let (mut low, mut high) = (0, keys.len());
                        while low < high {
                            let middle = low + (high - low) / 2;
                            if keys.get(middle) < Some(value) {
                                low = middle + 1;
                            } else {
                                high = middle;
                            }
                        }
                        (keys.get(low) == Some(value))
                            .then(|| targets.get(low))
                            .flatten()
                    }
                    _ => return self.verify_error("payload switch rusak"),
                };
                if let Some(offset) = target {
                    next = pc.wrapping_add_signed(offset);
                }
            }
            CmplFloat | CmpgFloat | CmplDouble | CmpgDouble | CmpLong => {
                let (x, y) = (self.read(f.b, wide.b), self.read(f.c, wide.c));
                self.set(f.a, arith::compare(byte, x, y) as u32);
            }
            IfEq | IfNe | IfLt | IfGe | IfGt | IfLe | IfEqz | IfNez | IfLtz | IfGez | IfGtz
            | IfLez => {
                let zero = byte >= IfEqz as u8;
                let x = self.get(f.a) as i32;
                let y = if zero { 0 } else { self.get(f.b) as i32 };
                let base = if zero { IfEqz } else { IfEq } as u8;
                let taken = match byte - base {
                    0 => x == y,
                    1 => x != y,
                    2 => x < y,
                    3 => x >= y,
                    4 => x > y,
                    _ => x <= y,
                };
                if taken {
                    next = pc.wrapping_add_signed(f.offset);
                }
            }
            Aget | AgetWide | AgetObject | AgetBoolean | AgetByte | AgetChar | AgetShort => {
                let from = self.element(&f, byte - Aget as u8)?;
                self.load(f.a, from);
            }
            Aput | AputWide | AputObject | AputBoolean | AputByte | AputChar | AputShort => {
                let to = self.element(&f, byte - Aput as u8)?;
                if opcode == AputObject {
                    let value = self.object(f.a);
                    self.check_store(to.0, value)?;
                }
                self.store(f.a, to);
            }
            Iget | IgetWide | IgetObject | IgetBoolean | IgetByte | IgetChar | IgetShort => {
                // Field `volatile` tidak butuh perlakuan khusus: perpindahan lock VM
                // sudah memberi urutan yang lebih kuat (ADR 0003).
                let from = self.instance_field(&f, byte - Iget as u8)?;
                self.load(f.a, from);
            }
            Iput | IputWide | IputObject | IputBoolean | IputByte | IputChar | IputShort => {
                let to = self.instance_field(&f, byte - Iput as u8)?;
                self.store(f.a, to);
            }
            Sget | SgetWide | SgetObject | SgetBoolean | SgetByte | SgetChar | SgetShort => {
                let from = self.static_field(&f, byte - Sget as u8)?;
                self.load(f.a, from);
            }
            Sput | SputWide | SputObject | SputBoolean | SputByte | SputChar | SputShort => {
                let to = self.static_field(&f, byte - Sput as u8)?;
                self.store(f.a, to);
            }
            InvokeVirtual | InvokeSuper | InvokeDirect | InvokeStatic | InvokeInterface
            | InvokeVirtualRange | InvokeSuperRange | InvokeDirectRange | InvokeStaticRange
            | InvokeInterfaceRange => return self.invoke_instruction(instruction),
            NegInt | NotInt | NegLong | NotLong | NegFloat | NegDouble | IntToLong | IntToFloat
            | IntToDouble | LongToInt | LongToFloat | LongToDouble | FloatToInt | FloatToLong
            | FloatToDouble | DoubleToInt | DoubleToLong | DoubleToFloat | IntToByte
            | IntToChar | IntToShort => {
                let value = self.read(f.b, wide.b);
                self.write(f.a, wide.a, arith::unary(byte, value));
            }
            InvokePolymorphic | InvokePolymorphicRange => self.invoke_polymorphic(instruction)?,
            InvokeCustom | InvokeCustomRange | ConstMethodHandle | ConstMethodType => {
                let message = format!("{} belum didukung (ADR 0007)", opcode.info().mnemonic);
                eprintln!("orata-vm: {message}");
                return self.verify_error(&message);
            }
            // Sisanya operasi biner: `add-int` (0x90) sampai `ushr-int/lit8` (0xe2).
            _ => {
                let (op, x, y) = match byte {
                    0x90..=0xaf => (byte - 0x90, self.read(f.b, wide.b), self.read(f.c, wide.c)),
                    0xb0..=0xcf => (byte - 0xb0, self.read(f.a, wide.a), self.read(f.b, wide.b)),
                    _ => {
                        // `lit16` mulai di 0xd0, `lit8` di 0xd8; urutannya sama dengan
                        // operasi int, kecuali posisi kedua yang menjadi `rsub`.
                        let op = if byte < 0xd8 {
                            byte - 0xd0
                        } else {
                            byte - 0xd8
                        };
                        let literal = u64::from(f.literal as u32);
                        let register = self.read(f.b, false);
                        if op == 1 {
                            (1, literal, register)
                        } else {
                            (op, register, literal)
                        }
                    }
                };
                let Some(value) = arith::binary(op, x, y) else {
                    let message = Some("divide by zero".to_owned());
                    return Err(self.throw("Ljava/lang/ArithmeticException;", message));
                };
                // Untuk `/2addr`, lebar tujuan sama dengan operand pertama.
                self.write(f.a, wide.a, value);
            }
        }
        if let Some(frame) = self.stack().frames.last_mut() {
            frame.pc = next;
        }
        if next <= pc {
            self.safepoint()?;
        }
        Ok(())
    }
}

impl<'a> InitHost for Cx<'_, '_, '_, 'a> {
    type Throwable = Unwind;

    fn linker(&self) -> &Linker<'_> {
        &self.vm_ref().linker
    }

    fn with_states<R>(&mut self, mut step: impl FnMut(&mut InitStates) -> std::task::Poll<R>) -> R {
        loop {
            if let std::task::Poll::Ready(result) = step(&mut self.vm().machine.init) {
                self.wake();
                return result;
            }
            // Saat proses selesai, pemilik inisialisasi menandai kelasnya gagal.
            let _ = self.block(None);
        }
    }

    fn run_clinit(&mut self, method: MethodRef) -> Exec {
        self.call(method, &[])
    }

    fn erroneous(&mut self, class: ClassId) -> Unwind {
        let name = dotted(&self.vm_ref().linker, class);
        let message = format!("Could not initialize class {name}");
        self.throw("Ljava/lang/NoClassDefFoundError;", Some(message))
    }

    fn wrap(&mut self, thrown: Unwind) -> Unwind {
        if thrown == Unwind::Exit {
            return thrown;
        }
        self.initializer_error()
    }
}
