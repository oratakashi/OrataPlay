//! Class linker, heap, GC, dan interpreter.
//!
//! Rancangannya ada di `docs/adr/0001` sampai `0005`. Yang sudah ada: class linker,
//! urutan inisialisasi kelas, heap dan GC, interpreter, dan thread.

// `unsafe` hanya ada di `region`, satu-satunya modul yang meminta memori ke OS.
#![deny(unsafe_code)]

mod class;
mod error;
mod gc;
mod heap;
mod init;
mod interp;
mod launch;
mod layout;
mod linker;
mod modifiers;
mod native;
#[allow(unsafe_code)]
mod region;
mod resolve;
mod vm;
mod vtable;

pub use class::{Class, ClassId, Field, FieldRef, LoaderId, Method, MethodRef, Slot, Target};
pub use error::{ErrorKind, LinkError, Result};
pub use init::{InitHost, InitState, InitStates, ThreadId, initialize};
pub use interp::{RunError, builtin_natives};
pub use launch::{
    ActivityListener, Clipboard, ClipboardCall, HostRequests, Options, Presenter, run,
};
pub use linker::Linker;
pub use native::NativeRegistry;
pub use resolve::InvokeKind;
pub use vm::{Global, Handle, HeapConfig, HeapStats, Value, Vm, VmError};
