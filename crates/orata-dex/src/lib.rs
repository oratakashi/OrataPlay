//! Parser dan validator DEX, tanpa akses OS.
//!
//! Semua input dianggap tidak tepercaya: file rusak harus menghasilkan error
//! bertipe, bukan panic. Lint di bawah menegakkan aturan itu di luar tes.

#![forbid(unsafe_code)]
#![cfg_attr(
    not(test),
    deny(
        clippy::arithmetic_side_effects,
        clippy::expect_used,
        clippy::indexing_slicing,
        clippy::panic,
        clippy::unwrap_used
    )
)]

mod class;
mod code;
mod container;
mod debug;
mod disasm;
mod error;
mod file;
mod instruction;
mod mutf8;
mod names;
mod opcode;
mod reader;
mod validate;
mod value;
mod verify;

pub use class::{ClassData, EncodedField, EncodedMethod, access};
pub use code::{CatchHandler, CodeItem, Instructions, TryItem};
pub use container::{DexContainer, Header, Section};
pub use debug::{DebugInfo, LineEntry};
pub use disasm::Disassembly;
pub use error::{DexError, Result};
pub use file::{
    CallSite, ClassDef, DexFile, FieldId, FieldIdx, MethodHandle, MethodHandleKind, MethodId,
    MethodIdx, ProtoId, ProtoIdx, StringIdx, TypeIdx,
};
pub use instruction::{Arguments, Instruction, Ints, Item, Operands, Payload};
pub use mutf8::DexString;
pub use opcode::{Flow, Format, IndexKind, Opcode, OpcodeInfo, Wide};
pub use value::{
    Annotation, AnnotationsDirectory, EncodedAnnotation, EncodedValue, MemberAnnotations,
    Visibility,
};
