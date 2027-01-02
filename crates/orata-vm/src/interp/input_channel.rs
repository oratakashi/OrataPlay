//! Pipa event Android (IN-3): `InputChannel`, `InputEventSender`, `InputEventReceiver`, dan
//! `InputQueue`. Semuanya di dalam proses: sepasang channel adalah dua antrean di VM, dan isinya
//! dikirim dari `nativePollOnce` milik `Looper` penerima, seperti vsync.
//!
//! Jalur window tidak lewat sini: `orata.Input` memanggil `ViewRootImpl.enqueueInputEvent`.
//!
//! shortcut: tanpa batching, tiap event dikirim langsung. Perlu `nativeAddBatch` kalau ada
//! aplikasi yang bergantung pada riwayat `MotionEvent`.
//!
//! shortcut: slot channel dan ujungnya tidak dipakai ulang, dan finalizer `InputChannel` tidak
//! melakukan apa-apa; channel yang tidak di-`dispose` tetap terbuka.

use std::collections::VecDeque;
use std::sync::Arc;

use crate::InvokeKind;
use crate::heap::ObjRef;
use crate::vm::Global;

use super::Exec;
use super::parcel::Parcel;
use super::thread::Cx;

#[derive(Debug, Clone, Copy)]
pub(super) enum PipeCall {
    Open,
    Finalizer,
    Close,
    Dup,
    Name,
    ChannelToken,
    IsValid,
    ReadParcel,
    WriteParcel,
    Init(Kind),
    Dispose,
    Token,
    Finish,
    HasInput,
    Consume,
    FrameMetrics,
    Dump,
    Send(&'static str),
    Enqueue,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Kind {
    Receiver,
    Sender,
    Queue,
}

macro_rules! pipes {
    ($($method:literal => $call:expr,)+) => {
        &[$((concat!("Landroid/view/", $method), $call),)+]
    };
}

use PipeCall::*;

const KEY: &str = "Landroid/view/KeyEvent;";
const MOTION: &str = "Landroid/view/MotionEvent;";

pub(super) const NATIVES: &[(&str, PipeCall)] = pipes! {
    "InputChannel;.nativeOpenInputChannelPair:(Ljava/lang/String;)[J" => Open,
    "InputChannel;.nativeGetFinalizer:()J" => Finalizer,
    "InputChannel;.nativeDispose:(J)V" => Close,
    "InputChannel;.nativeDup:(J)J" => Dup,
    "InputChannel;.nativeGetName:(J)Ljava/lang/String;" => Name,
    "InputChannel;.nativeGetToken:(J)Landroid/os/IBinder;" => ChannelToken,
    "InputChannel;.nativeIsValid:(J)Z" => IsValid,
    "InputChannel;.nativeReadFromParcel:(Landroid/os/Parcel;)J" => ReadParcel,
    "InputChannel;.nativeWriteToParcel:(Landroid/os/Parcel;J)V" => WriteParcel,
    "InputEventReceiver;.nativeInit:(Ljava/lang/ref/WeakReference;Landroid/view/InputChannel;Landroid/os/MessageQueue;)J" => Init(Kind::Receiver),
    "InputEventReceiver;.nativeDispose:(J)V" => Dispose,
    "InputEventReceiver;.nativeFinishInputEvent:(JIZ)V" => Finish,
    "InputEventReceiver;.nativeProbablyHasInput:(J)Z" => HasInput,
    "InputEventReceiver;.nativeConsumeBatchedInputEvents:(JJ)Z" => Consume,
    "InputEventReceiver;.nativeGetToken:(J)Landroid/os/IBinder;" => Token,
    "InputEventReceiver;.nativeGetFrameMetricsObserver:(J)J" => FrameMetrics,
    "InputEventReceiver;.nativeDump:(JLjava/lang/String;)Ljava/lang/String;" => Dump,
    "InputEventSender;.nativeInit:(Ljava/lang/ref/WeakReference;Landroid/view/InputChannel;Landroid/os/MessageQueue;)J" => Init(Kind::Sender),
    "InputEventSender;.nativeDispose:(J)V" => Dispose,
    "InputEventSender;.nativeSendKeyEvent:(JILandroid/view/KeyEvent;)Z" => Send(KEY),
    "InputEventSender;.nativeSendMotionEvent:(JILandroid/view/MotionEvent;)Z" => Send(MOTION),
    "InputEventSender;.nativeGetToken:(J)Landroid/os/IBinder;" => Token,
    "InputQueue;.nativeInit:(Ljava/lang/ref/WeakReference;Landroid/os/MessageQueue;)J" => Init(Kind::Queue),
    "InputQueue;.nativeDispose:(J)V" => Dispose,
    "InputQueue;.nativeSendKeyEvent:(JLandroid/view/KeyEvent;Z)J" => Enqueue,
    "InputQueue;.nativeSendMotionEvent:(JLandroid/view/MotionEvent;)J" => Enqueue,
};

/// Satu pasang channel. Sisi 0 "server", sisi 1 "client".
struct Connection {
    name: String,
    token: Arc<Global>,
    /// Yang memegang tiap sisi: channel, receiver, dan sender yang belum di-`dispose`.
    open: [u32; 2],
    /// Event (seq, salinannya) menuju tiap sisi.
    events: [VecDeque<(u32, Global)>; 2],
    /// Laporan selesai (seq, handled) menuju tiap sisi.
    finished: [VecDeque<(u32, bool)>; 2],
}

#[derive(Debug, Clone, Copy)]
struct Channel {
    connection: usize,
    side: usize,
    open: bool,
}

/// Satu `InputEventReceiver`, `InputEventSender`, atau `InputQueue`.
struct End {
    kind: Kind,
    /// `WeakReference` ke objek Java-nya.
    weak: Global,
    /// Handle `MessageQueue` native tempat callback dipanggil.
    queue: usize,
    /// Kosong untuk `InputQueue` dan receiver tanpa channel.
    link: Option<(usize, usize)>,
    /// `InputQueue`: id yang menunggu `finishInputEvent`.
    done: VecDeque<u64>,
}

#[derive(Default)]
pub(crate) struct Pipes {
    connections: Vec<Connection>,
    /// Handle channel adalah indeks + 1.
    channels: Vec<Channel>,
    /// Handle ujung adalah indeks + 1; kosong sesudah `dispose`.
    ends: Vec<Option<End>>,
    next_id: u64,
}

/// Yang harus dipanggil di satu ujung.
enum Delivery {
    Event(u32, Global),
    Finished(u32, bool),
    Queued(u64),
}

impl Pipes {
    fn channel(&self, handle: u64) -> Option<Channel> {
        let at = (handle as usize).checked_sub(1)?;
        self.channels.get(at).copied()
    }

    fn live(&self, handle: u64) -> Option<Channel> {
        self.channel(handle).filter(|channel| channel.open)
    }

    fn end(&mut self, handle: u64) -> Option<&mut End> {
        let at = (handle as usize).checked_sub(1)?;
        self.ends.get_mut(at)?.as_mut()
    }

    /// Handle channel baru ke sisi yang sama.
    fn attach(&mut self, connection: usize, side: usize) -> u64 {
        self.connections[connection].open[side] += 1;
        self.channels.push(Channel {
            connection,
            side,
            open: true,
        });
        self.channels.len() as u64
    }

    /// Melepas satu pemegang. Mengembalikan event yang tidak akan pernah sampai.
    fn detach(&mut self, connection: usize, side: usize) -> Vec<Global> {
        let connection = &mut self.connections[connection];
        connection.open[side] = connection.open[side].saturating_sub(1);
        if connection.open[side] > 0 {
            return Vec::new();
        }
        connection.finished[side].clear();
        connection.events[side]
            .drain(..)
            .map(|(_, event)| event)
            .collect()
    }

    /// Satu pekerjaan yang menunggu di `queue`: ujungnya dan apa yang harus dipanggil.
    fn take(&mut self, queue: usize) -> Option<(usize, Delivery)> {
        let connections = &mut self.connections;
        self.ends.iter_mut().enumerate().find_map(|(at, end)| {
            let end = end.as_mut().filter(|end| end.queue == queue)?;
            let delivery = match (end.kind, end.link) {
                (Kind::Queue, _) => Delivery::Queued(end.done.pop_front()?),
                (Kind::Receiver, Some((connection, side))) => {
                    let (seq, event) = connections[connection].events[side].pop_front()?;
                    Delivery::Event(seq, event)
                }
                (Kind::Sender, Some((connection, side))) => {
                    let (seq, handled) = connections[connection].finished[side].pop_front()?;
                    Delivery::Finished(seq, handled)
                }
                _ => return None,
            };
            Some((at, delivery))
        })
    }
}

impl Cx<'_, '_, '_, '_> {
    pub(super) fn pipe_native(
        &mut self,
        call: PipeCall,
        arguments: &[(u32, ObjRef)],
    ) -> Exec<(u64, ObjRef)> {
        let word = |at: usize| arguments.get(at).map_or(0, |a| a.0);
        let long = |at: usize| u64::from(word(at)) | u64::from(word(at + 1)) << 32;
        let object = |at: usize| arguments.get(at).map_or(ObjRef::NULL, |a| a.1);
        let number = |value: u64| Ok((value, ObjRef::NULL));
        // Method `InputChannel` selain `Open` dan `Finalizer` tidak static: `this` di depan.
        match call {
            Open => {
                let name = String::from_utf16_lossy(&self.units(object(0))?);
                let token = self.construct("Landroid/os/Binder;", "()V", &[])?;
                let token = self.hold(token);
                let class = self.boot_class("[J")?;
                let array = self.new_array(class, 2)?;
                let pipes = &mut self.vm().machine.pipes;
                let connection = pipes.connections.len();
                pipes.connections.push(Connection {
                    name,
                    token: Arc::new(token),
                    open: [0; 2],
                    events: Default::default(),
                    finished: Default::default(),
                });
                for side in 0..2 {
                    let handle = self.vm().machine.pipes.attach(connection, side);
                    let element = self.vm().element(array, side as i32);
                    let (offset, ty) = self.check(element)?;
                    self.vm().write_raw(array, offset, ty, handle);
                }
                Ok((array.0.into(), array))
            }
            // Bukan nol: `NativeAllocationRegistry` hanya memanggil `applyFreeFunction`.
            Finalizer => number(1),
            Close => {
                let handle = long(1);
                let pipes = &mut self.vm().machine.pipes;
                if let Some(channel) = pipes.live(handle) {
                    pipes.channels[handle as usize - 1].open = false;
                    let dropped = pipes.detach(channel.connection, channel.side);
                    self.release_events(dropped);
                }
                number(0)
            }
            Dup => {
                let pipes = &mut self.vm().machine.pipes;
                match pipes.live(long(1)) {
                    Some(channel) => number(pipes.attach(channel.connection, channel.side)),
                    None => Err(self.throw(
                        "Ljava/lang/RuntimeException;",
                        Some("InputChannel has no valid NativeInputChannel".into()),
                    )),
                }
            }
            Name => {
                let pipes = &self.vm().machine.pipes;
                let Some(channel) = pipes.live(long(1)) else {
                    return number(0);
                };
                let side = ["server", "client"][channel.side];
                let name = format!("{} ({side})", pipes.connections[channel.connection].name);
                let units: Vec<u16> = name.encode_utf16().collect();
                self.string_result(&units)
            }
            ChannelToken => {
                let connection = self.vm().machine.pipes.live(long(1)).map(|c| c.connection);
                Ok(self.token(connection))
            }
            IsValid => number(self.vm().machine.pipes.live(long(1)).is_some().into()),
            // Isi parcel: penanda, lalu handle. Parcel tidak menambah pemegang; yang
            // membacanya mendapat handle sendiri.
            WriteParcel => {
                let handle = long(2);
                let valid = self.vm().machine.pipes.live(handle).is_some();
                let parcel = self.parcel_of(object(1))?;
                parcel.write_i32(valid.into());
                if valid {
                    parcel.write_i32(handle as i32);
                }
                number(0)
            }
            ReadParcel => {
                let parcel = self.parcel_of(object(1))?;
                if parcel.read_i32() == 0 {
                    return number(0);
                }
                let handle = parcel.read_i32() as u64;
                let pipes = &mut self.vm().machine.pipes;
                let found = pipes.channel(handle);
                number(found.map_or(0, |c| pipes.attach(c.connection, c.side)))
            }
            // `(WeakReference, [InputChannel,] MessageQueue)`.
            Init(kind) => {
                let queue = object(arguments.len().saturating_sub(1));
                let pointer = self.boot_field("Landroid/os/MessageQueue;", "mPtr", "J")?;
                let queue = self.vm().read_raw(queue, pointer, b'J') as usize;
                let channel = if kind == Kind::Queue {
                    0
                } else {
                    let field = self.boot_field("Landroid/view/InputChannel;", "mPtr", "J")?;
                    self.vm().read_raw(object(1), field, b'J')
                };
                // Proxy window session tidak mengisi channel milik `ViewRootImpl`, jadi
                // receiver tanpa channel harus diterima; ia tidak pernah mendapat event.
                let link = self.vm().machine.pipes.live(channel);
                let link = link.map(|c| (c.connection, c.side));
                let weak = self.hold(object(0));
                let pipes = &mut self.vm().machine.pipes;
                if let Some((connection, side)) = link {
                    pipes.connections[connection].open[side] += 1;
                }
                pipes.ends.push(Some(End {
                    kind,
                    weak,
                    queue,
                    link,
                    done: VecDeque::new(),
                }));
                let handle = pipes.ends.len() as u64;
                // Mungkin sudah ada event yang menunggu.
                self.wake();
                number(handle)
            }
            Dispose => {
                let pipes = &mut self.vm().machine.pipes;
                let slot = (long(0) as usize).checked_sub(1);
                let end = slot.and_then(|at| pipes.ends.get_mut(at)?.take());
                if let Some(end) = end {
                    let dropped = end
                        .link
                        .map(|(connection, side)| pipes.detach(connection, side));
                    self.vm().release(end.weak);
                    self.release_events(dropped.unwrap_or_default());
                }
                number(0)
            }
            Token => {
                let end = self.vm().machine.pipes.end(long(0));
                let connection = end.and_then(|end| end.link).map(|link| link.0);
                Ok(self.token(connection))
            }
            Finish => {
                let (seq, handled) = (word(2), word(3) != 0);
                let pipes = &mut self.vm().machine.pipes;
                if let Some((connection, side)) = pipes.end(long(0)).and_then(|end| end.link) {
                    let connection = &mut pipes.connections[connection];
                    if connection.open[1 - side] > 0 {
                        connection.finished[1 - side].push_back((seq, handled));
                        self.wake();
                    }
                }
                number(0)
            }
            HasInput => {
                let pipes = &mut self.vm().machine.pipes;
                let link = pipes.end(long(0)).and_then(|end| end.link);
                let waiting = link.is_some_and(|(connection, side)| {
                    !pipes.connections[connection].events[side].is_empty()
                });
                number(waiting.into())
            }
            // Tidak ada yang di-batch, dan tidak ada observer metrik frame.
            Consume | FrameMetrics => number(0),
            Dump => self.string_result(&[]),
            // `(ptr, seq, event)`.
            Send(class) => {
                let (handle, seq) = (long(0), word(2));
                let pipes = &mut self.vm().machine.pipes;
                let Some((connection, side)) = pipes.end(handle).and_then(|end| end.link) else {
                    return number(0);
                };
                // Seperti `InputPublisher`: seq 0 ditolak, dan penerima yang sudah tutup gagal.
                if seq == 0 || pipes.connections[connection].open[1 - side] == 0 {
                    return number(0);
                }
                let copy = self.copy_event(class, object(3))?;
                let pipes = &mut self.vm().machine.pipes;
                pipes.connections[connection].events[1 - side].push_back((seq, copy));
                self.wake();
                number(1)
            }
            // Pemakainya `AInputQueue` di NDK, yang belum ada: event langsung dilaporkan
            // selesai tanpa ditangani, supaya pengirimnya tidak menunggu selamanya.
            Enqueue => {
                let pipes = &mut self.vm().machine.pipes;
                pipes.next_id += 1;
                let id = pipes.next_id;
                let Some(end) = pipes.end(long(0)) else {
                    return number(0);
                };
                end.done.push_back(id);
                self.wake();
                number(id)
            }
        }
    }

    /// Dipanggil dari `nativePollOnce`: satu callback untuk `queue`. `false` kalau tidak ada.
    pub(super) fn pipe_deliver(&mut self, queue: usize) -> Exec<bool> {
        let Some((at, delivery)) = self.vm().machine.pipes.take(queue) else {
            return Ok(false);
        };
        let referent = self.boot_field(
            "Ljava/lang/ref/Reference;",
            "referent",
            "Ljava/lang/Object;",
        )?;
        let vm = self.vm();
        // Dipinjam sebentar: `get_global` butuh `vm` utuh.
        let Some(end) = vm.machine.pipes.ends[at].take() else {
            return Ok(false);
        };
        let weak = vm.scope(|vm| {
            let handle = vm.get_global(&end.weak);
            vm.deref(handle)
        });
        vm.machine.pipes.ends[at] = Some(end);
        let target = ObjRef(vm.read_raw(weak, referent, b'L') as u32);

        let word = |value: u32| (value, ObjRef::NULL);
        let mut event = ObjRef::NULL;
        let (class, name, proto, values) = match delivery {
            Delivery::Event(seq, copy) => {
                event = self.vm().scope(|vm| {
                    let handle = vm.get_global(&copy);
                    vm.deref(handle)
                });
                self.stack().held.push(event);
                self.vm().release(copy);
                (
                    "Landroid/view/InputEventReceiver;",
                    "dispatchInputEvent",
                    "(ILandroid/view/InputEvent;)V",
                    vec![word(seq), (event.0, event)],
                )
            }
            Delivery::Finished(seq, handled) => (
                "Landroid/view/InputEventSender;",
                "dispatchInputEventFinished",
                "(IZ)V",
                vec![word(seq), word(handled.into())],
            ),
            Delivery::Queued(id) => (
                "Landroid/view/InputQueue;",
                "finishInputEvent",
                "(JZ)V",
                vec![word(id as u32), word((id >> 32) as u32), word(0)],
            ),
        };
        // Objek yang sudah dikumpulkan GC tidak dipanggil.
        let called = if target.is_null() {
            Ok(())
        } else {
            self.stack().held.push(target);
            let called = self.call_pipe(class, name, proto, target, values);
            self.stack().held.pop();
            called
        };
        if !event.is_null() {
            self.stack().held.pop();
        }
        called.map(|()| true)
    }

    fn call_pipe(
        &mut self,
        class: &str,
        name: &str,
        proto: &str,
        target: ObjRef,
        values: Vec<(u32, ObjRef)>,
    ) -> Exec {
        let class = self.boot_class(class)?;
        let found = self
            .vm()
            .linker
            .find_method(class, class, name, proto, InvokeKind::Direct);
        let method = self.check(found)?;
        let mut words = vec![(target.0, target)];
        words.extend(values);
        self.call(method, &words)
    }

    /// Salinan event lewat `obtain` miliknya, supaya pengirim boleh mendaur ulang aslinya.
    fn copy_event(&mut self, class: &str, event: ObjRef) -> Exec<Global> {
        if event.is_null() {
            return Err(self.raise(crate::vm::VmError::NullPointer));
        }
        let id = self.boot_class(class)?;
        self.ensure_initialized(id)?;
        let proto = format!("({class}){class}");
        let found = self
            .vm()
            .linker
            .find_method(id, id, "obtain", &proto, InvokeKind::Static);
        let method = self.check(found)?;
        self.call(method, &[(event.0, event)])?;
        let copy = self.stack().result.1;
        Ok(self.hold(copy))
    }

    /// Isi native dari `android.os.Parcel`.
    fn parcel_of(&mut self, parcel: ObjRef) -> Exec<&mut Parcel> {
        let field = self.boot_field("Landroid/os/Parcel;", "mNativePtr", "J")?;
        let handle = self.vm().read_raw(parcel, field, b'J') as usize;
        self.parcel(handle)
    }

    fn hold(&mut self, object: ObjRef) -> Global {
        let vm = self.vm();
        vm.scope(|vm| {
            let handle = vm.local(object);
            vm.global(handle)
        })
    }

    fn release_events(&mut self, events: Vec<Global>) {
        for event in events {
            self.vm().release(event);
        }
    }

    /// `IBinder` milik koneksi, atau null.
    fn token(&mut self, connection: Option<usize>) -> (u64, ObjRef) {
        let Some(connection) = connection else {
            return (0, ObjRef::NULL);
        };
        let vm = self.vm();
        let global = vm.machine.pipes.connections[connection].token.clone();
        let token = vm.scope(|vm| {
            let handle = vm.get_global(&global);
            vm.deref(handle)
        });
        (token.0.into(), token)
    }
}
