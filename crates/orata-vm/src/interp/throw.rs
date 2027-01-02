//! Membuat objek exception, mengisi stack trace, dan menuliskannya.

use orata_dex::StringIdx;

use super::thread::Cx;
use super::{Exec, Unwind, dotted};
use crate::class::{ClassId, MethodRef};
use crate::error::ErrorKind;
use crate::heap::ObjRef;
use crate::linker::Linker;
use crate::vm::{Value, Vm, VmError};

/// Frame yang disimpan di satu stack trace.
const MAX_TRACE: usize = 1024;
/// Rantai `cause` yang ditulis, supaya yang melingkar tetap berakhir.
const MAX_CAUSES: usize = 16;

impl Cx<'_, '_, '_, '_> {
    /// Membuat exception, menjadikannya yang tertunda, dan mengembalikan `Thrown`.
    /// Kalau objeknya tidak bisa dibuat, yang dilempar `OutOfMemoryError`.
    pub(super) fn throw(&mut self, descriptor: &str, message: Option<String>) -> Unwind {
        let result = self.vm().scope(|vm| {
            let class = vm.linker.load_class(Linker::BOOT, descriptor)?;
            let exception = vm.new_object(class)?;
            if let Some(message) = message {
                let units: Vec<u16> = message.encode_utf16().collect();
                let string = vm.new_string(&units)?;
                vm.set_field(exception, vm.known.detail_message, Value::Reference(string))?;
            }
            Ok::<_, VmError>(vm.deref(exception))
        });
        let exception = match result {
            Ok(object) => {
                self.stack().exception = object;
                // Tanpa stack trace kalau memorinya tidak cukup.
                let _ = self.fill_in_stack_trace(object);
                object
            }
            Err(_) => self.vm().oom,
        };
        self.stack().exception = exception;
        Unwind::Thrown
    }

    pub(super) fn raise(&mut self, error: VmError) -> Unwind {
        match error {
            VmError::OutOfMemory => {
                let oom = self.vm().oom;
                self.stack().exception = oom;
                Unwind::Thrown
            }
            VmError::Link(error) => self.throw(error.kind.descriptor(), Some(error.message)),
            VmError::NullPointer => self.throw("Ljava/lang/NullPointerException;", None),
            VmError::NegativeArraySize(length) => self.throw(
                "Ljava/lang/NegativeArraySizeException;",
                Some(length.to_string()),
            ),
            VmError::ArrayIndexOutOfBounds { index, length } => self.throw(
                "Ljava/lang/ArrayIndexOutOfBoundsException;",
                Some(format!("Index {index} out of bounds for length {length}")),
            ),
            VmError::Invalid(reason) => {
                self.throw(ErrorKind::Verify.descriptor(), Some(reason.to_owned()))
            }
        }
    }

    /// `exception` harus sudah menjadi root.
    pub(super) fn fill_in_stack_trace(&mut self, exception: ObjRef) -> Result<(), VmError> {
        let array = self.backtrace()?;
        let vm = self.vm();
        let field = vm.known.backtrace;
        vm.scope(|vm| {
            let array = vm.local(array);
            let object = vm.local(exception);
            vm.set_field(object, field, Value::Reference(array))
        })
    }

    /// `int[]` berisi pasangan method dan posisi instruksi. Belum menjadi root.
    pub(super) fn backtrace(&mut self) -> Result<ObjRef, VmError> {
        let mut trace = Vec::new();
        let frames: Vec<(MethodRef, u32)> = self
            .stack()
            .frames
            .iter()
            .rev()
            .map(|frame| (frame.method, frame.pc))
            .collect();
        let vm = self.vm();
        let linker = &vm.linker;
        // Konstruktor dan `fillInStackTrace` milik exception itu sendiri tidak ikut.
        let own = frames.iter().take_while(|(method, _)| {
            let class = linker.method(*method).class;
            (linker.is_constructor(*method) || linker.simple_name(*method) == "fillInStackTrace")
                && linker.is_assignable(class, vm.known.throwable)
        });
        for &(method, pc) in frames.iter().skip(own.count()).take(MAX_TRACE) {
            trace.extend([method.index() as i32, pc as i32]);
        }
        vm.scope(|vm| {
            let ints = vm.linker.load_class(Linker::BOOT, "[I")?;
            let array = vm.new_array(ints, trace.len() as i32)?;
            for (index, &value) in (0..).zip(&trace) {
                vm.array_set(array, index, Value::Int(value))?;
            }
            Ok(vm.deref(array))
        })
    }

    /// `Throwable.nativeGetStackTrace`: `backtrace` menjadi `StackTraceElement[]`.
    pub(super) fn stack_trace_elements(&mut self, backtrace: ObjRef) -> Exec<ObjRef> {
        const ELEMENT: &str = "Ljava/lang/StackTraceElement;";
        const STRING: &str = "Ljava/lang/String;";
        let element = self.boot_class(ELEMENT)?;
        self.ensure_initialized(element)?;
        let array_class = self.boot_class("[Ljava/lang/StackTraceElement;")?;
        let declaring = self.boot_field(ELEMENT, "declaringClass", STRING)?;
        let name = self.boot_field(ELEMENT, "methodName", STRING)?;
        let file = self.boot_field(ELEMENT, "fileName", STRING)?;
        let line = self.boot_field(ELEMENT, "lineNumber", "I")?;
        let created = self.vm().scope(|vm| {
            if backtrace.is_null() {
                return Ok(ObjRef::NULL);
            }
            let trace = vm.local(backtrace);
            let count = vm.array_length(trace)? / 2;
            let array = vm.new_array(array_class, count)?;
            for index in 0..count {
                let (Value::Int(method), Value::Int(pc)) = (
                    vm.array_get(trace, index * 2)?,
                    vm.array_get(trace, index * 2 + 1)?,
                ) else {
                    return Err(VmError::Invalid("backtrace rusak"));
                };
                let method = MethodRef(method as u32);
                let class = vm.linker.method(method).class;
                let (source, number) = location(&vm.linker, class, method, pc as u32);
                let texts = [
                    (declaring, Some(dotted(&vm.linker, class))),
                    (name, Some(vm.linker.simple_name(method))),
                    (file, source),
                ];
                vm.scope(|vm| {
                    let object = vm.new_object(element)?;
                    for (offset, text) in texts {
                        let Some(text) = text else { continue };
                        let units: Vec<u16> = text.encode_utf16().collect();
                        let string = vm.new_string(&units)?;
                        let (object, string) = (vm.deref(object), vm.deref(string));
                        vm.write_raw(object, offset, b'L', string.0.into());
                    }
                    let target = vm.deref(object);
                    let number = number.map_or(-1, |number| number as i32);
                    vm.write_raw(target, line, b'I', number as u32 as u64);
                    vm.array_set(array, index, Value::Reference(object))?;
                    Ok::<_, VmError>(())
                })?;
            }
            Ok::<_, VmError>(vm.deref(array))
        });
        self.check(created)
    }

    /// `<clinit>` gagal: yang bukan `Error` dibungkus `ExceptionInInitializerError`.
    pub(super) fn initializer_error(&mut self) -> Unwind {
        let thrown = self.stack().exception;
        let class = self.class_of(thrown);
        let result = self
            .vm()
            .linker
            .load_class(Linker::BOOT, "Ljava/lang/Error;");
        match result {
            Ok(error) if self.vm().linker.is_assignable(class, error) => Unwind::Thrown,
            _ => {
                // Dijaga di `caught` selama pembungkusnya dialokasikan.
                self.stack().caught = thrown;
                self.throw("Ljava/lang/ExceptionInInitializerError;", None);
                let wrapper = self.stack().exception;
                let cause = std::mem::take(&mut self.stack().caught);
                let vm = self.vm();
                let field = vm.known.cause;
                // Gagal hanya kalau pembungkusnya `OutOfMemoryError`.
                let _ = vm.scope(|vm| {
                    let wrapper = vm.local(wrapper);
                    let cause = vm.local(cause);
                    vm.set_field(wrapper, field, Value::Reference(cause))
                });
                Unwind::Thrown
            }
        }
    }
}

/// `java.lang.RuntimeException: pesan`, lalu stack trace dan penyebabnya.
pub(super) fn describe(vm: &mut Vm<'_>, exception: ObjRef) -> String {
    vm.scope(|vm| {
        let mut text = String::new();
        let mut current = vm.local(exception);
        for depth in 0..MAX_CAUSES {
            let Ok(class) = vm.class_of(current) else {
                break;
            };
            if depth > 0 {
                text.push_str("\nCaused by: ");
            }
            text.push_str(&dotted(&vm.linker, class));
            if let Ok(Value::Reference(message)) = vm.get_field(current, vm.known.detail_message)
                && let Ok(units) = vm.string(message)
            {
                text.push_str(": ");
                text.push_str(&String::from_utf16_lossy(&units));
            }
            if let Ok(Value::Reference(trace)) = vm.get_field(current, vm.known.backtrace)
                && let Ok(length) = vm.array_length(trace)
            {
                for index in (0..length - 1).step_by(2) {
                    let (Ok(Value::Int(method)), Ok(Value::Int(pc))) =
                        (vm.array_get(trace, index), vm.array_get(trace, index + 1))
                    else {
                        break;
                    };
                    let method = MethodRef(method as u32);
                    let class = vm.linker.method(method).class;
                    let source = match location(&vm.linker, class, method, pc as u32) {
                        (Some(file), Some(line)) => format!("{file}:{line}"),
                        (Some(file), None) => file,
                        (None, _) => "Unknown Source".to_owned(),
                    };
                    text.push_str(&format!(
                        "\n\tat {}.{}({source})",
                        dotted(&vm.linker, class),
                        vm.linker.simple_name(method),
                    ));
                }
            }
            match vm.get_field(current, vm.known.cause) {
                // `core-oj` menandai "belum ada cause" dengan menunjuk dirinya sendiri.
                Ok(Value::Reference(cause))
                    if !vm.is_null(cause) && !vm.is_same(cause, current) =>
                {
                    current = cause
                }
                _ => break,
            }
        }
        text
    })
}

/// Berkas sumber dan nomor baris, sejauh info debugnya ada.
fn location(
    linker: &Linker<'_>,
    class: ClassId,
    method: MethodRef,
    pc: u32,
) -> (Option<String>, Option<u32>) {
    let find = || {
        let (dex, index) = linker.class(class).definition?;
        let file = &linker.dex[dex as usize];
        let source: StringIdx = file.class_def(index).ok()?.source_file?;
        let source = file.string(source).ok()?.to_string();
        let (_, offset) = linker.method(method).code()?;
        let code = file.code(offset).ok()?;
        let line = file
            .debug_info(&code)
            .ok()
            .flatten()
            .and_then(|debug| debug.line_at(pc));
        Some((source, line))
    };
    match find() {
        Some((source, line)) => (Some(source), line),
        None => (None, None),
    }
}
