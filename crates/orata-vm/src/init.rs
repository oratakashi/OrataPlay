//! Urutan inisialisasi kelas menurut JLS 12.4.2.
//!
//! Modul ini tidak tahu cara menjalankan bytecode atau mengunci VM. Keduanya disediakan
//! lewat [`InitHost`], sehingga interpreter di P0-06 bisa memakai lock VM (ADR 0003).

use std::task::Poll;

use crate::class::{ClassId, MethodRef};
use crate::linker::Linker;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ThreadId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InitState {
    #[default]
    NotStarted,
    Running(ThreadId),
    Done,
    Failed,
}

#[derive(Debug, Default)]
pub struct InitStates(Vec<InitState>);

impl InitStates {
    pub fn get(&self, class: ClassId) -> InitState {
        self.0.get(class.index()).copied().unwrap_or_default()
    }

    fn set(&mut self, class: ClassId, state: InitState) {
        if class.index() >= self.0.len() {
            self.0.resize(class.index() + 1, InitState::NotStarted);
        }
        self.0[class.index()] = state;
    }
}

pub trait InitHost {
    type Throwable;

    fn linker(&self) -> &Linker<'_>;

    /// Menjalankan `step` sambil memegang lock status. Selama hasilnya `Pending`, thread
    /// ini menunggu perubahan lalu mencoba lagi. Setelah `Ready`, semua penunggu
    /// dibangunkan.
    fn with_states<R>(&mut self, step: impl FnMut(&mut InitStates) -> Poll<R>) -> R;

    fn run_clinit(&mut self, method: MethodRef) -> Result<(), Self::Throwable>;

    /// `NoClassDefFoundError` untuk kelas yang inisialisasinya pernah gagal.
    fn erroneous(&mut self, class: ClassId) -> Self::Throwable;

    /// Membungkus exception dari `<clinit>` yang bukan turunan `Error` menjadi
    /// `ExceptionInInitializerError`.
    fn wrap(&mut self, thrown: Self::Throwable) -> Self::Throwable;
}

enum Entry {
    Skip,
    Run,
    Failed,
}

/// Menginisialisasi `class` beserta superclass dan interface yang punya default method.
/// Memakai stack sendiri, karena rantai pewarisan bisa sangat panjang.
pub fn initialize<H: InitHost>(
    host: &mut H,
    thread: ThreadId,
    class: ClassId,
) -> Result<(), H::Throwable> {
    let settle = |host: &mut H, class: ClassId, state: InitState| {
        host.with_states(|states| {
            states.set(class, state);
            Poll::Ready(())
        });
    };
    let enter = |host: &mut H, class: ClassId| {
        host.with_states(|states| match states.get(class) {
            InitState::Done => Poll::Ready(Entry::Skip),
            // Permintaan rekursif dari thread yang sama langsung kembali.
            InitState::Running(owner) if owner == thread => Poll::Ready(Entry::Skip),
            InitState::Running(_) => Poll::Pending,
            InitState::Failed => Poll::Ready(Entry::Failed),
            InitState::NotStarted => {
                states.set(class, InitState::Running(thread));
                Poll::Ready(Entry::Run)
            }
        })
    };

    // Setiap frame: kelas yang sedang diinisialisasi, dan yang harus selesai dulu dalam
    // urutan terbalik.
    let mut stack: Vec<(ClassId, Vec<ClassId>)> = Vec::new();
    let mut next = Some(class);
    let failure = loop {
        if let Some(class) = next.take() {
            match enter(host, class) {
                Entry::Skip => {}
                Entry::Run => stack.push((class, host.linker().prerequisites(class))),
                Entry::Failed => break host.erroneous(class),
            }
        }
        let Some((current, pending)) = stack.last_mut() else {
            return Ok(());
        };
        let current = *current;
        if let Some(prerequisite) = pending.pop() {
            next = Some(prerequisite);
            continue;
        }
        let initializer = host.linker().class_initializer(current);
        if let Some(method) = initializer
            && let Err(thrown) = host.run_clinit(method)
        {
            break host.wrap(thrown);
        }
        settle(host, current, InitState::Done);
        stack.pop();
    };
    for (class, _) in stack {
        settle(host, class, InitState::Failed);
    }
    Err(failure)
}

impl Linker<'_> {
    /// Urutan terbalik, supaya bisa diambil dari belakang.
    fn prerequisites(&self, class: ClassId) -> Vec<ClassId> {
        let class = self.class(class);
        if class.is_interface() {
            return Vec::new();
        }
        let has_default = |id: &ClassId| {
            self.class(*id).methods.iter().any(|&method| {
                let method = self.method(method);
                !method.is_static() && !method.is_abstract()
            })
        };
        let defaults = class.all_interfaces.iter().copied().filter(has_default);
        let mut order: Vec<_> = class.superclass.into_iter().chain(defaults).collect();
        order.reverse();
        order
    }

    /// `<clinit>` milik kelas, kalau ada.
    pub fn class_initializer(&self, class: ClassId) -> Option<MethodRef> {
        let sig = self.lookup_signature("<clinit>", "()V")?;
        let method = *self.class(class).declared_methods.get(&sig)?;
        self.method(method).is_static().then_some(method)
    }
}
