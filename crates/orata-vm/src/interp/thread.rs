//! Satu thread OS per thread Java dengan satu lock VM (ADR 0003).
//!
//! Lock VM adalah antrean: thread di depan antrean yang berjalan, dan penyerahannya
//! selalu ke penunggu paling lama. Thread yang menunggu perubahan (monitor, `wait`,
//! `join`, inisialisasi kelas) keluar dari antrean sampai ada `wake`.
//!
//! shortcut: satu condvar untuk semua `wake` (ADR 0006); antrean per monitor kalau
//! perebutan monitor terlihat di pengukuran.

use std::collections::VecDeque;
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::Scope;
use std::time::{Duration, Instant};

use super::{Exec, Native, Stack, Unwind, throw};
use crate::class::{ClassId, MethodRef};
use crate::error::LinkError;
use crate::heap::ObjRef;
use crate::resolve::InvokeKind;
use crate::vm::{Value, Vm, VmError};

/// Lama sebuah thread berjalan sebelum menyerahkan lock ke yang menunggu.
const QUANTUM: Duration = Duration::from_millis(5);
const HOST_STACK: usize = 8 << 20;

/// Kenapa [`Vm::run`] tidak menghasilkan nilai.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunError {
    /// Exception yang tidak tertangkap di thread utama, beserta stack trace-nya.
    Uncaught(String),
    /// `System.exit` dipanggil.
    Exit(i32),
    /// Method awalnya tidak bisa dipakai.
    Link(LinkError),
    Host(String),
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Uncaught(trace) => write!(f, "Exception in thread \"main\" {trace}"),
            Self::Exit(code) => write!(f, "System.exit({code})"),
            Self::Link(error) => error.fmt(f),
            Self::Host(reason) => f.write_str(reason),
        }
    }
}

impl std::error::Error for RunError {}

pub(super) struct ThreadInfo {
    daemon: bool,
    interrupted: bool,
    /// Dibangunkan `notify`.
    notified: bool,
}

impl ThreadInfo {
    fn new(daemon: bool) -> Self {
        Self {
            daemon,
            interrupted: false,
            notified: false,
        }
    }
}

#[derive(Default)]
struct Queue {
    /// Yang paling depan memegang lock VM.
    order: VecDeque<u32>,
    /// Naik setiap `wake`.
    epoch: u64,
}

struct Shared<'v, 'a> {
    vm: Mutex<&'v mut Vm<'a>>,
    queue: Mutex<Queue>,
    turn: Condvar,
    changed: Condvar,
    /// Thread yang mengantre lock, dan yang menunggu `wake`.
    waiting: AtomicUsize,
    sleeping: AtomicUsize,
    exit: AtomicBool,
    /// Diisi `System.exit`.
    status: Mutex<Option<i32>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // Thread yang panic sudah menghentikan proses lewat `Drop for Cx`.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shared<'_, '_> {
    fn wake(&self) {
        lock(&self.queue).epoch += 1;
        self.changed.notify_all();
    }
}

/// Konteks satu thread Java.
pub(super) struct Cx<'s, 'e, 'v, 'a> {
    shared: &'e Shared<'v, 'a>,
    scope: &'s Scope<'s, 'e>,
    guard: Option<MutexGuard<'e, &'v mut Vm<'a>>>,
    pub(super) tid: u32,
    /// Kedalaman pemanggilan Rust ke Java.
    pub(super) nesting: u32,
    since: Instant,
}

impl Drop for Cx<'_, '_, '_, '_> {
    fn drop(&mut self) {
        // Hanya terjadi saat panic: lepaskan lock supaya thread lain tidak menggantung.
        if self.guard.is_some() {
            self.shared.exit.store(true, Ordering::SeqCst);
            self.release();
            self.shared.wake();
        }
    }
}

impl<'s, 'e, 'v, 'a> Cx<'s, 'e, 'v, 'a> {
    fn enter(shared: &'e Shared<'v, 'a>, scope: &'s Scope<'s, 'e>, tid: u32) -> Self {
        let mut cx = Self {
            shared,
            scope,
            guard: None,
            tid,
            nesting: 0,
            since: Instant::now(),
        };
        cx.acquire();
        cx
    }

    pub(super) fn vm(&mut self) -> &mut Vm<'a> {
        self.guard.as_mut().expect("lock VM dipegang")
    }

    pub(super) fn vm_ref(&self) -> &Vm<'a> {
        self.guard.as_ref().expect("lock VM dipegang")
    }

    fn acquire(&mut self) {
        let mut queue = lock(&self.shared.queue);
        queue.order.push_back(self.tid);
        self.shared.waiting.fetch_add(1, Ordering::SeqCst);
        while queue.order.front() != Some(&self.tid) {
            queue = self
                .shared
                .turn
                .wait(queue)
                .unwrap_or_else(PoisonError::into_inner);
        }
        self.shared.waiting.fetch_sub(1, Ordering::SeqCst);
        drop(queue);
        self.guard = Some(lock(&self.shared.vm));
        self.since = Instant::now();
        let tid = self.tid;
        let machine = &mut self.vm().machine;
        machine.stack = machine.parked.remove(&tid).unwrap_or_default();
    }

    fn release(&mut self) {
        let tid = self.tid;
        let machine = &mut self.vm().machine;
        let stack = std::mem::take(&mut machine.stack);
        machine.parked.insert(tid, stack);
        self.give_up_turn();
    }

    fn give_up_turn(&mut self) {
        self.guard = None;
        lock(&self.shared.queue).order.pop_front();
        self.shared.turn.notify_all();
    }

    /// Titik di lompatan mundur dan `invoke` tempat lock VM boleh berpindah.
    pub(super) fn safepoint(&mut self) -> Exec {
        if self.shared.exit.load(Ordering::Relaxed) {
            return Err(Unwind::Exit);
        }
        if self.shared.waiting.load(Ordering::Relaxed) > 0 && self.since.elapsed() >= QUANTUM {
            self.release();
            self.acquire();
        }
        Ok(())
    }

    /// Melepas lock VM sampai ada `wake` atau `deadline` lewat.
    pub(super) fn block(&mut self, deadline: Option<Instant>) -> Exec {
        let shared = self.shared;
        if !shared.exit.load(Ordering::SeqCst) {
            // Dibaca sambil memegang lock VM, jadi `wake` sesudah ini tidak terlewat.
            let epoch = lock(&shared.queue).epoch;
            shared.sleeping.fetch_add(1, Ordering::SeqCst);
            self.release();
            let mut queue = lock(&shared.queue);
            while queue.epoch == epoch && !shared.exit.load(Ordering::SeqCst) {
                queue = match deadline {
                    None => shared
                        .changed
                        .wait(queue)
                        .unwrap_or_else(PoisonError::into_inner),
                    Some(deadline) => {
                        let left = deadline.saturating_duration_since(Instant::now());
                        if left.is_zero() {
                            break;
                        }
                        let waited = shared.changed.wait_timeout(queue, left);
                        waited.unwrap_or_else(PoisonError::into_inner).0
                    }
                };
            }
            drop(queue);
            shared.sleeping.fetch_sub(1, Ordering::SeqCst);
        } else {
            self.release();
        }
        self.acquire();
        if shared.exit.load(Ordering::SeqCst) {
            Err(Unwind::Exit)
        } else {
            Ok(())
        }
    }

    /// `System.exit`: semua thread berhenti di safepoint atau titik tunggu berikutnya.
    pub(super) fn exit(&mut self, status: i32) -> Unwind {
        lock(&self.shared.status).get_or_insert(status);
        self.shared.exit.store(true, Ordering::SeqCst);
        self.shared.wake();
        Unwind::Exit
    }

    pub(super) fn wake(&mut self) {
        // Yang akan tidur menaikkan `sleeping` sambil memegang lock VM.
        if self.shared.sleeping.load(Ordering::SeqCst) > 0 {
            self.shared.wake();
        }
    }

    pub(super) fn monitor_enter(&mut self, object: ObjRef) -> Exec {
        let tid = self.tid;
        loop {
            let vm = self.vm();
            if vm.machine.monitors.try_lock(&mut vm.heap, object, tid) {
                return Ok(());
            }
            self.block(None)?;
        }
    }

    pub(super) fn monitor_exit(&mut self, object: ObjRef) -> Exec {
        let tid = self.tid;
        let vm = self.vm();
        match vm.machine.monitors.unlock(&mut vm.heap, object, tid) {
            Some(true) => self.wake(),
            Some(false) => {}
            None => return Err(self.illegal_monitor()),
        }
        Ok(())
    }

    fn illegal_monitor(&mut self) -> Unwind {
        self.throw("Ljava/lang/IllegalMonitorStateException;", None)
    }

    fn info(&mut self, thread: u32) -> Option<&mut ThreadInfo> {
        self.vm().machine.threads.get_mut(&thread)
    }

    /// Membaca lalu menghapus status interupsi thread ini.
    fn take_interrupt(&mut self) -> bool {
        let tid = self.tid;
        self.info(tid)
            .is_some_and(|info| std::mem::take(&mut info.interrupted))
    }

    fn interrupted_exception(&mut self) -> Unwind {
        self.throw("Ljava/lang/InterruptedException;", None)
    }

    fn deadline(&mut self, millis: i64) -> Exec<Option<Instant>> {
        let Ok(millis) = u64::try_from(millis) else {
            let message = Some("timeout value is negative".to_owned());
            return Err(self.throw("Ljava/lang/IllegalArgumentException;", message));
        };
        // 0 berarti tanpa batas waktu; yang terlalu besar juga.
        Ok((millis > 0)
            .then(|| Instant::now().checked_add(Duration::from_millis(millis)))
            .flatten())
    }

    fn wait(&mut self, object: ObjRef, millis: i64) -> Exec {
        let tid = self.tid;
        let deadline = self.deadline(millis)?;
        let vm = self.vm();
        let Some(index) = vm.machine.monitors.owned(&mut vm.heap, object, tid) else {
            return Err(self.illegal_monitor());
        };
        if self.take_interrupt() {
            return Err(self.interrupted_exception());
        }
        let monitor = self.vm().machine.monitors.get(index);
        let count = monitor.count;
        monitor.owner = 0;
        monitor.count = 0;
        monitor.waiters.push(tid);
        if let Some(info) = self.info(tid) {
            info.notified = false;
        }
        self.wake();
        loop {
            let woken = self
                .info(tid)
                .is_some_and(|info| info.notified || info.interrupted);
            if woken || deadline.is_some_and(|deadline| Instant::now() >= deadline) {
                break;
            }
            self.block(deadline)?;
        }
        self.vm()
            .machine
            .monitors
            .get(index)
            .waiters
            .retain(|&waiter| waiter != tid);
        self.monitor_enter(object)?;
        // `monitor_enter` menambah satu; kembalikan ke hitungan semula.
        let vm = self.vm();
        let index = vm.machine.monitors.inflate(&mut vm.heap, object);
        vm.machine.monitors.get(index).count = count;
        if self.take_interrupt() {
            return Err(self.interrupted_exception());
        }
        Ok(())
    }

    fn notify(&mut self, object: ObjRef, all: bool) -> Exec {
        let tid = self.tid;
        let vm = self.vm();
        let Some(index) = vm.machine.monitors.owned(&mut vm.heap, object, tid) else {
            return Err(self.illegal_monitor());
        };
        let waiters = &mut vm.machine.monitors.get(index).waiters;
        let count = if all {
            waiters.len()
        } else {
            waiters.len().min(1)
        };
        for waiter in waiters.drain(..count).collect::<Vec<_>>() {
            if let Some(info) = vm.machine.threads.get_mut(&waiter) {
                info.notified = true;
            }
        }
        self.wake();
        Ok(())
    }

    /// Nomor thread di objek `java.lang.Thread`; 0 kalau belum dijalankan.
    fn thread_id(&mut self, object: ObjRef) -> u32 {
        let vm = self.vm();
        vm.heap.read_u32(object, vm.known.thread_id)
    }

    fn start(&mut self, object: ObjRef) -> Exec {
        if self.thread_id(object) != 0 {
            return Err(self.throw("Ljava/lang/IllegalThreadStateException;", None));
        }
        let vm = self.vm();
        vm.machine.next_thread += 1;
        let tid = vm.machine.next_thread;
        vm.heap.write_u32(object, vm.known.thread_id, tid);
        let daemon = vm.heap.read::<1>(object, vm.known.thread_daemon)[0] != 0;
        vm.machine.threads.insert(tid, ThreadInfo::new(daemon));
        let stack = Stack {
            thread: object,
            ..Stack::default()
        };
        vm.machine.parked.insert(tid, stack);
        let (shared, scope) = (self.shared, self.scope);
        let spawned = std::thread::Builder::new()
            .stack_size(HOST_STACK)
            .spawn_scoped(scope, move || Cx::enter(shared, scope, tid).run_thread());
        if spawned.is_err() {
            let vm = self.vm();
            vm.machine.threads.remove(&tid);
            vm.machine.parked.remove(&tid);
            return Err(self.raise(VmError::OutOfMemory));
        }
        Ok(())
    }

    fn run_thread(mut self) {
        let object = self.stack().thread;
        let class = self.class_of(object);
        let vm = self.vm();
        let thread = vm.known.thread;
        let target = vm
            .linker
            .find_method(thread, thread, "run", "()V", InvokeKind::Virtual)
            .and_then(|run| vm.linker.select_method(class, run, InvokeKind::Virtual));
        let outcome = match self.check(target) {
            Ok(run) => self.call(run, &[(object.0, object)]),
            Err(unwind) => Err(unwind),
        };
        if outcome == Err(Unwind::Thrown) {
            let trace = self.take_uncaught();
            eprintln!("Exception in thread \"Thread-{}\" {trace}", self.tid);
        }
        self.exit_java();
        self.finish();
    }

    /// Yang dilakukan ART saat thread selesai: `nativePeer` jadi 0, lalu yang `join` bangun.
    fn exit_java(&mut self) {
        let object = self.stack().thread;
        let vm = self.vm();
        let Some(offset) = vm.known.thread_lock else {
            return;
        };
        let lock = ObjRef(vm.heap.read_u32(object, offset));
        vm.heap.write_u32(object, vm.known.thread_id, 0);
        // Gagal hanya kalau VM sedang berhenti.
        if !lock.is_null() && self.monitor_enter(lock).is_ok() {
            let _ = self.notify(lock, true);
            let _ = self.monitor_exit(lock);
        }
    }

    /// Objek `Thread` main dibentuk lewat konstruktor yang sama dengan yang dipakai ART.
    fn construct_main_thread(&mut self, object: ObjRef) -> Exec {
        if self.vm().known.thread_lock.is_none() {
            return Ok(());
        }
        let thread = self.vm().known.thread;
        self.ensure_initialized(thread)?;
        let group = self.boot_class("Ljava/lang/ThreadGroup;")?;
        self.ensure_initialized(group)?;
        let linker = &self.vm().linker;
        let field = linker.find_field(
            group,
            group,
            "mainThreadGroup",
            "Ljava/lang/ThreadGroup;",
            true,
        );
        let field = self.check(field)?;
        let found = self.vm().static_field(field);
        let (holder, offset, _) = self.check(found)?;
        let found = self.vm().linker.find_method(
            thread,
            thread,
            "<init>",
            "(Ljava/lang/ThreadGroup;Ljava/lang/String;IZ)V",
            InvokeKind::Direct,
        );
        let constructor = self.check(found)?;
        let (_, name) = self.string_result(&(*b"main").map(u16::from))?;
        let group = ObjRef(self.vm().heap.read_u32(holder, offset));
        let arguments = [
            (object.0, object),
            (group.0, group),
            (name.0, name),
            (5, ObjRef::NULL),
            (0, ObjRef::NULL),
        ];
        self.call(constructor, &arguments)?;
        // ART menginisialisasi `System` sebelum kode aplikasi; kalau dipicu belakangan dari
        // `<clinit>` yang dipakainya sendiri, ia melihat kelas yang setengah jadi.
        let system = self.boot_class("Ljava/lang/System;")?;
        self.ensure_initialized(system)
    }

    fn take_uncaught(&mut self) -> String {
        let exception = std::mem::take(&mut self.stack().exception);
        // Dijaga di `caught` selama dituliskan.
        self.stack().caught = exception;
        throw::describe(self.vm(), exception)
    }

    /// Melepas monitor yang masih dipegang dan menghapus thread dari daftar.
    fn finish(&mut self) {
        let tid = self.tid;
        for object in std::mem::take(&mut self.stack().locked) {
            let vm = self.vm();
            vm.machine.monitors.unlock(&mut vm.heap, object, tid);
        }
        self.vm().machine.threads.remove(&tid);
        self.exit_queue();
    }

    /// Keluar dari antrean untuk selamanya; stack-nya tidak disimpan.
    fn exit_queue(&mut self) {
        self.vm().machine.stack = Stack::default();
        self.give_up_turn();
        self.shared.wake();
    }

    pub(super) fn native(&mut self, method: MethodRef, arguments: &[(u32, ObjRef)]) -> Exec {
        let native = match self.vm().machine.bound.get(&method) {
            Some(&native) => native,
            None => {
                let vm = self.vm();
                let found = match vm.linker.proxied(method) {
                    Some(original) => Ok(Native::Proxy(original)),
                    None => vm.machine.registry.lookup(&vm.linker, method).copied(),
                };
                let native = self.check(found)?;
                self.vm().machine.bound.insert(method, native);
                native
            }
        };
        let this = arguments
            .first()
            .map_or(ObjRef::NULL, |&(_, object)| object);
        // Argumen `long` di posisi `at` dan `at + 1`.
        let long = |at: usize| {
            let word = |at: usize| arguments.get(at).map_or(0, |&(value, _)| u64::from(value));
            (word(at) | word(at + 1) << 32) as i64
        };
        let mut result = (0, ObjRef::NULL);
        let object = |object: ObjRef| (u64::from(object.0), object);
        match native {
            Native::HashCode => {
                let vm = self.vm();
                result.0 = vm.machine.monitors.identity_hash(&mut vm.heap, this).into();
            }
            Native::GetClass => {
                let class = self.class_of(this);
                let prepared = self.vm().prepare(class);
                result = object(self.check(prepared)?);
            }
            Native::Notify => self.notify(this, false)?,
            Native::NotifyAll => self.notify(this, true)?,
            Native::Wait => self.wait(this, long(1))?,
            Native::FillInStackTrace => {
                let filled = self.fill_in_stack_trace(this);
                self.check(filled)?;
                result = object(this);
            }
            Native::Start => self.start(this)?,
            Native::Join => {
                let target = self.thread_id(this);
                let deadline = self.deadline(long(1))?;
                loop {
                    if self.take_interrupt() {
                        return Err(self.interrupted_exception());
                    }
                    let expired = deadline.is_some_and(|deadline| Instant::now() >= deadline);
                    if expired || self.info(target).is_none() {
                        break;
                    }
                    self.block(deadline)?;
                }
            }
            Native::IsAlive => {
                let target = self.thread_id(this);
                result.0 = self.info(target).is_some().into();
            }
            Native::Interrupt => {
                let target = self.thread_id(this);
                if let Some(info) = self.info(target) {
                    info.interrupted = true;
                    self.wake();
                }
            }
            Native::IsInterrupted => {
                let target = self.thread_id(this);
                result.0 = self
                    .info(target)
                    .is_some_and(|info| info.interrupted)
                    .into();
            }
            Native::Interrupted => result.0 = self.take_interrupt().into(),
            Native::CurrentThread => result = object(self.stack().thread),
            // Urutan `Thread.State`: NEW, RUNNABLE, ..., TERMINATED.
            // shortcut: thread yang menunggu atau terblokir juga dilaporkan RUNNABLE.
            Native::Status => {
                let target = self.thread_id(this);
                let started = arguments.get(1).is_some_and(|a| a.0 != 0);
                result.0 = match self.info(target) {
                    Some(_) => 1,
                    None if started => 5,
                    None => 0,
                };
            }
            // shortcut: bangun sendiri tiap 1 ms (spurious wakeup yang sah); antrean park
            // sungguhan kalau thread yang menunggu terlihat memakan CPU.
            Native::Park => self.block(Some(Instant::now() + Duration::from_millis(1)))?,
            Native::Sleep => {
                // `sleep(long)` di core library mini, `sleep(Object, long, int)` di `core-oj`.
                let millis = long(usize::from(arguments.len() > 2));
                let deadline = self.deadline(millis)?;
                loop {
                    if self.take_interrupt() {
                        return Err(self.interrupted_exception());
                    }
                    match deadline {
                        Some(deadline) if Instant::now() < deadline => {
                            self.block(Some(deadline))?;
                        }
                        _ => break,
                    }
                }
            }
            Native::Lang(native) => result = self.lang_native(native, arguments)?,
            Native::Core(native) => result = self.core_native(native, arguments)?,
            Native::Reflect(native) => result = self.reflect_native(native, arguments)?,
            Native::Proxy(original) => result = self.proxy_invoke(original, arguments)?,
            Native::Memory(call) => result = self.memory_native(call, arguments)?,
            Native::Regex(call) => result = self.regex_native(call, arguments)?,
            Native::Font(call) => result = self.font_native(call, arguments)?,
            Native::Motion(call) => result = self.motion_native(call, arguments)?,
            Native::Velocity(call) => result = self.velocity_native(call, arguments)?,
            Native::Key(call) => result = self.key_native(call, arguments)?,
            Native::Pipe(call) => result = self.pipe_native(call, arguments)?,
            Native::Node(call) => result = self.node_native(call, arguments)?,
            #[cfg(windows)]
            Native::Graphics(call) => result = self.graphics_native(call, arguments)?,
            Native::Os(native) => result = self.os_native(native, arguments)?,
            Native::File(native) => result = self.file_native(native, arguments)?,
            Native::Framework(native) => result = self.framework_native(native, arguments)?,
            Native::Theme(call) => result = self.theme_native(call, arguments)?,
            Native::AssetFile(call) => result = self.asset_file_native(call, arguments)?,
            Native::Xml(call) => result = self.xml_native(call, arguments)?,
            Native::Assets(call) => result = self.assets_native(call, arguments)?,
            Native::Parcel(call) => result = self.parcel_native(call, arguments)?,
            Native::Platform(native) => result = self.platform_native(native, arguments)?,
            Native::Icu(native) => result = self.icu_native(native, arguments)?,
            Native::Lookup => result = object(self.new_lookup()?),
            Native::FindVarHandle => result = object(self.find_var_handle(arguments, false)?),
            Native::FindStaticVarHandle => result = object(self.find_var_handle(arguments, true)?),
            Native::Yield => {
                if self.shared.waiting.load(Ordering::SeqCst) > 0 {
                    self.release();
                    self.acquire();
                }
            }
        }
        self.stack().result = result;
        Ok(())
    }

    /// Thread utama: menjalankan `method`, lalu menunggu semua thread non-daemon.
    fn run_main(
        mut self,
        method: MethodRef,
        arguments: &[(u32, ObjRef)],
    ) -> Result<u64, Option<String>> {
        let tid = self.tid;
        let vm = self.vm();
        vm.machine.threads.insert(tid, ThreadInfo::new(false));
        let class: ClassId = vm.linker.method(method).class;
        let thread = vm.known.thread;
        let created = vm.scope(|vm| {
            let object = vm.new_object(thread)?;
            Ok::<_, VmError>(vm.deref(object))
        });
        let outcome = self.check(created).and_then(|object| {
            let vm = self.vm();
            vm.heap.write_u32(object, vm.known.thread_id, tid);
            self.stack().thread = object;
            self.construct_main_thread(object)?;
            self.ensure_initialized(class)?;
            self.call(method, arguments)
        });
        let outcome = match outcome {
            Ok(()) => {
                let (bits, object) = self.stack().result;
                self.vm().machine.returned = object;
                Ok(bits)
            }
            Err(Unwind::Thrown) => Err(Some(self.take_uncaught())),
            Err(Unwind::Exit) => Err(None),
        };
        self.exit_java();
        self.vm().machine.threads.remove(&tid);
        self.shared.wake();
        // Semua monitor milik thread utama lepas saat ia selesai.
        for object in std::mem::take(&mut self.stack().locked) {
            let vm = self.vm();
            vm.machine.monitors.unlock(&mut vm.heap, object, tid);
        }
        self.wake();
        while self.vm().machine.threads.values().any(|info| !info.daemon) {
            let _ = self.block(None);
        }
        self.shared.exit.store(true, Ordering::SeqCst);
        self.exit_queue();
        outcome
    }
}

impl<'a> Vm<'a> {
    /// Menjalankan method static sampai ia kembali dan semua thread non-daemon selesai.
    /// Hasil referensi menjadi handle di scope pemanggil.
    pub fn run(
        &mut self,
        class: ClassId,
        name: &str,
        descriptor: &str,
        arguments: &[Value],
    ) -> Result<Option<Value>, RunError> {
        let method = self
            .linker
            .find_method(class, class, name, descriptor, InvokeKind::Static)
            .map_err(RunError::Link)?;
        // Argumen referensi di-root oleh handle pemanggil selama `run`.
        let mut words = Vec::new();
        for &argument in arguments {
            let (bits, wide) = match argument {
                Value::Boolean(v) => (v.into(), false),
                Value::Byte(v) => (v as u64, false),
                Value::Char(v) => (v.into(), false),
                Value::Short(v) => (v as u64, false),
                Value::Int(v) => (v as u64, false),
                Value::Long(v) => (v as u64, true),
                Value::Float(v) => (v.to_bits().into(), false),
                Value::Double(v) => (v.to_bits(), true),
                Value::Reference(handle) => {
                    let object = self.deref(handle);
                    words.push((object.0, object));
                    continue;
                }
            };
            words.push((bits as u32, ObjRef::NULL));
            if wide {
                words.push(((bits >> 32) as u32, ObjRef::NULL));
            }
        }
        self.machine.returned = ObjRef::NULL;
        self.machine.next_thread += 1;
        let tid = self.machine.next_thread;
        let shared = Shared {
            vm: Mutex::new(self),
            queue: Mutex::default(),
            turn: Condvar::new(),
            changed: Condvar::new(),
            waiting: AtomicUsize::new(0),
            sleeping: AtomicUsize::new(0),
            exit: AtomicBool::new(false),
            status: Mutex::default(),
        };
        let outcome = std::thread::scope(|scope| {
            let shared = &shared;
            let main = std::thread::Builder::new()
                .stack_size(HOST_STACK * 2)
                .spawn_scoped(scope, move || {
                    Cx::enter(shared, scope, tid).run_main(method, &words)
                })
                .map_err(|error| RunError::Host(error.to_string()))?;
            match main.join() {
                // `System.exit` menang atas apa pun yang terjadi di thread utama.
                Ok(outcome) => match (*lock(&shared.status), outcome) {
                    (Some(status), _) => Err(RunError::Exit(status)),
                    (None, outcome) => outcome.map_err(|trace| {
                        RunError::Uncaught(trace.unwrap_or_else(|| "thread berhenti".to_owned()))
                    }),
                },
                Err(panic) => std::panic::resume_unwind(panic),
            }
        });
        drop(shared);
        let bits = outcome?;
        let returned = std::mem::take(&mut self.machine.returned);
        let ty = descriptor.split_once(')').map_or("V", |(_, ty)| ty);
        Ok(match ty.bytes().next() {
            Some(b'Z') => Some(Value::Boolean(bits != 0)),
            Some(b'B') => Some(Value::Byte(bits as i8)),
            Some(b'C') => Some(Value::Char(bits as u16)),
            Some(b'S') => Some(Value::Short(bits as i16)),
            Some(b'I') => Some(Value::Int(bits as i32)),
            Some(b'J') => Some(Value::Long(bits as i64)),
            Some(b'F') => Some(Value::Float(f32::from_bits(bits as u32))),
            Some(b'D') => Some(Value::Double(f64::from_bits(bits))),
            Some(b'L' | b'[') => Some(Value::Reference(self.local(returned))),
            _ => None,
        })
    }
}
