//! Vsync untuk `DisplayEventReceiver`, dikirim dari dalam `nativePollOnce` seperti callback
//! file descriptor di Android.
//!
//! shortcut: jam 60 Hz sendiri, tidak mengikuti monitor (P4-01).

use std::time::{Duration, Instant};

use orata_ipc::Input;

use crate::InvokeKind;

use super::thread::Cx;
use super::{Exec, framework::uptime};
use crate::heap::ObjRef;
use crate::vm::Global;

const PERIOD: Duration = Duration::from_micros(16_667);

pub(crate) struct Vsync {
    receiver: Global,
    /// Handle `MessageQueue` native tempat vsync dikirim.
    queue: usize,
    due: Option<Instant>,
    frame: u32,
}

impl Cx<'_, '_, '_, '_> {
    /// Apakah `queue` antrean thread utama yang menerima input: pemilik vsync pertama.
    pub(super) fn takes_input(&mut self, queue: usize) -> bool {
        let machine = &self.vm().machine;
        machine.presented
            && machine.input.is_some()
            && machine
                .vsyncs
                .first()
                .is_some_and(|first| first.queue == queue)
    }

    /// Meneruskan satu kejadian input ke `orata.Input`. `false` kalau tidak ada.
    pub(super) fn input_deliver(&mut self) -> Exec<bool> {
        let received = self
            .vm()
            .machine
            .input
            .as_ref()
            .map(|input| input.try_recv());
        let Some(Ok(input)) = received else {
            return Ok(false);
        };
        let class = self.boot_class("Lorata/Input;")?;
        self.ensure_initialized(class)?;
        let int = |value: i32| value as u32;
        // Teks menjadi `String` Java, yang harus tetap hidup selama pemanggilan.
        if let Input::Compose(text) | Input::Commit(text) = &input {
            let name = if matches!(input, Input::Compose(_)) {
                "compose"
            } else {
                "commit"
            };
            let units: Vec<u16> = text.encode_utf16().collect();
            let (_, string) = self.string_result(&units)?;
            let found = self.vm().linker.find_method(
                class,
                class,
                name,
                "(Ljava/lang/String;)V",
                InvokeKind::Static,
            );
            let method = self.check(found)?;
            self.stack().held.push(string);
            let called = self.call(method, &[(string.0, string)]);
            self.stack().held.pop();
            return called.map(|()| true);
        }
        let (name, proto, values) = match input {
            Input::Pointer {
                action,
                x,
                y,
                button,
                buttons,
                meta,
            } => {
                let values = [action as i32, x, y, button, buttons, meta].map(int);
                ("pointer", "(IIIIII)V", values.to_vec())
            }
            Input::Key {
                down,
                code,
                meta,
                scan,
                repeat,
                typed,
            } => {
                if down {
                    self.vm().machine.keyboard.learn(code, meta, typed);
                }
                let values = [
                    down.into(),
                    int(code),
                    int(meta),
                    scan.into(),
                    repeat.into(),
                ];
                ("key", "(ZIIIZ)V", values.to_vec())
            }
            Input::Text(typed) => ("text", "(I)V", vec![typed.into()]),
            Input::Scroll {
                x,
                y,
                delta,
                horizontal,
                meta,
            } => {
                let values = [int(x), int(y), int(delta), horizontal.into(), int(meta)];
                ("scroll", "(IIIZI)V", values.to_vec())
            }
            Input::Focus(focused) => ("focus", "(Z)V", vec![focused.into()]),
            Input::Compose(_) | Input::Commit(_) => unreachable!("sudah ditangani di atas"),
            Input::Resize { width, height } => ("resize", "(II)V", vec![width, height]),
        };
        let found = self
            .vm()
            .linker
            .find_method(class, class, name, proto, InvokeKind::Static);
        let method = self.check(found)?;
        let words: Vec<_> = values
            .into_iter()
            .map(|value| (value, ObjRef::NULL))
            .collect();
        self.call(method, &words)?;
        Ok(true)
    }

    /// `nativeInit`: argumennya `WeakReference` receiver dan `MessageQueue`.
    pub(super) fn vsync_init(&mut self, weak: ObjRef, queue: ObjRef) -> Exec<u64> {
        let referent = self.boot_field(
            "Ljava/lang/ref/Reference;",
            "referent",
            "Ljava/lang/Object;",
        )?;
        let pointer = self.boot_field("Landroid/os/MessageQueue;", "mPtr", "J")?;
        let vm = self.vm();
        let receiver = ObjRef(vm.read_raw(weak, referent, b'L') as u32);
        let queue = vm.read_raw(queue, pointer, b'J') as usize;
        // Receiver dipegang kuat: `Choreographer` memang hidup selama thread-nya.
        let receiver = vm.scope(|vm| {
            let handle = vm.local(receiver);
            vm.global(handle)
        });
        vm.machine.vsyncs.push(Vsync {
            receiver,
            queue,
            due: None,
            frame: 0,
        });
        Ok(vm.machine.vsyncs.len() as u64)
    }

    pub(super) fn vsync_schedule(&mut self, handle: u64) {
        let at = (handle as usize).wrapping_sub(1);
        if let Some(vsync) = self.vm().machine.vsyncs.get_mut(at) {
            vsync.due.get_or_insert_with(|| Instant::now() + PERIOD);
            self.wake();
        }
    }

    /// Kapan vsync berikutnya untuk `queue` jatuh tempo.
    pub(super) fn vsync_due(&mut self, queue: usize) -> Option<(usize, Instant)> {
        let all = self.vm().machine.vsyncs.iter().enumerate();
        all.filter(|(_, vsync)| vsync.queue == queue)
            .filter_map(|(at, vsync)| Some((at, vsync.due?)))
            .min_by_key(|&(_, due)| due)
    }

    /// Memanggil `DisplayEventReceiver.dispatchVsync`.
    pub(super) fn vsync_deliver(&mut self, at: usize) -> Exec {
        let class = self.boot_class("Landroid/view/DisplayEventReceiver;")?;
        let found = self.vm().linker.find_method(
            class,
            class,
            "dispatchVsync",
            "(JJI)V",
            InvokeKind::Direct,
        );
        let method = self.check(found)?;
        let vm = self.vm();
        let vsync = &mut vm.machine.vsyncs[at];
        vsync.due = None;
        vsync.frame += 1;
        let frame = vsync.frame;
        let receiver = vm.scope(|vm| {
            // Dipinjam sebentar: `get_global` butuh `vm` utuh.
            let receiver = vm.machine.vsyncs.swap_remove(at);
            let handle = vm.get_global(&receiver.receiver);
            let object = vm.deref(handle);
            vm.machine.vsyncs.push(receiver);
            let last = vm.machine.vsyncs.len() - 1;
            vm.machine.vsyncs.swap(at, last);
            object
        });
        let now = uptime().as_nanos() as u64;
        let word = |value: u32| (value, ObjRef::NULL);
        // Layar satu-satunya ber-id 0.
        let words = [
            (receiver.0, receiver),
            word(now as u32),
            word((now >> 32) as u32),
            word(0),
            word(0),
            word(frame),
        ];
        self.stack().held.push(receiver);
        let called = self.call(method, &words);
        self.stack().held.pop();
        called
    }
}
