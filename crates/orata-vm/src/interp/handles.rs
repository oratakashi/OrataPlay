//! `VarHandle`: `invoke-polymorphic` dan pembuatannya lewat `Lookup` (ADR 0007).
//!
//! Semua access mode dijalankan di bawah lock VM tanpa safepoint di tengahnya, jadi
//! atomik dan berurutan lebih kuat daripada yang diminta mode mana pun (ADR 0003).

use orata_dex::{Instruction, MethodIdx, Operands, ProtoIdx, TypeIdx};

use super::thread::Cx;
use super::{Exec, arith, dotted};
use crate::class::{ClassId, FieldRef, flags};
use crate::error::{ErrorKind, LinkError};
use crate::heap::ObjRef;
use crate::linker::Linker;
use crate::vm::VmError;

const VAR_HANDLE: &str = "Ljava/lang/invoke/VarHandle;";
const FIELD_HANDLE: &str = "Ljava/lang/invoke/FieldVarHandle;";
const LOOKUP: &str = "Ljava/lang/invoke/MethodHandles$Lookup;";

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Get,
    Set,
    CompareAndSet,
    CompareAndExchange,
    GetAndSet,
    Add,
    /// Nomor operasi di `arith::binary`, relatif terhadap awal tipenya.
    Bitwise(u8),
}

impl Mode {
    fn of(name: &[u8]) -> Option<Self> {
        Some(match name {
            b"get" | b"getVolatile" | b"getAcquire" | b"getOpaque" => Self::Get,
            b"set" | b"setVolatile" | b"setRelease" | b"setOpaque" => Self::Set,
            b"compareAndSet"
            | b"weakCompareAndSetPlain"
            | b"weakCompareAndSet"
            | b"weakCompareAndSetAcquire"
            | b"weakCompareAndSetRelease" => Self::CompareAndSet,
            b"compareAndExchange" | b"compareAndExchangeAcquire" | b"compareAndExchangeRelease" => {
                Self::CompareAndExchange
            }
            b"getAndSet" | b"getAndSetAcquire" | b"getAndSetRelease" => Self::GetAndSet,
            b"getAndAdd" | b"getAndAddAcquire" | b"getAndAddRelease" => Self::Add,
            b"getAndBitwiseAnd" | b"getAndBitwiseAndAcquire" | b"getAndBitwiseAndRelease" => {
                Self::Bitwise(5)
            }
            b"getAndBitwiseOr" | b"getAndBitwiseOrAcquire" | b"getAndBitwiseOrRelease" => {
                Self::Bitwise(6)
            }
            b"getAndBitwiseXor" | b"getAndBitwiseXorAcquire" | b"getAndBitwiseXorRelease" => {
                Self::Bitwise(7)
            }
            _ => return None,
        })
    }

    /// Jumlah argumen nilai sesudah koordinat.
    fn values(self) -> usize {
        match self {
            Self::Get => 0,
            Self::CompareAndSet | Self::CompareAndExchange => 2,
            _ => 1,
        }
    }

    fn allows(self, ty: u8) -> bool {
        match self {
            Self::Add => b"BCSIJFD".contains(&ty),
            Self::Bitwise(_) => b"ZBCSIJ".contains(&ty),
            _ => true,
        }
    }
}

fn is_reference(ty: u8) -> bool {
    matches!(ty, b'L' | b'[')
}

/// Pelebaran primitif yang diizinkan Java. Boxing tidak termasuk.
pub(super) fn widen(from: u8, to: u8, bits: u64) -> Option<u64> {
    let opcode = match (from, to) {
        _ if from == to => return Some(bits),
        (b'B', b'S' | b'I') | (b'C' | b'S', b'I') => return Some(bits),
        (b'B' | b'C' | b'S' | b'I', b'J') => 0x81,
        (b'B' | b'C' | b'S' | b'I', b'F') => 0x82,
        (b'B' | b'C' | b'S' | b'I', b'D') => 0x83,
        (b'J', b'F') => 0x85,
        (b'J', b'D') => 0x86,
        (b'F', b'D') => 0x89,
        _ => return None,
    };
    Some(arith::unary(opcode, bits))
}

impl Cx<'_, '_, '_, '_> {
    fn wrong_type(&mut self, why: &str) -> super::Unwind {
        self.throw(
            "Ljava/lang/invoke/WrongMethodTypeException;",
            Some(why.to_owned()),
        )
    }

    /// Argumen atau hasil yang tidak bisa dikonversi. Boxing sah di Java tetapi belum ada,
    /// jadi dicatat dengan nama lengkapnya.
    fn no_conversion(&mut self, name: &[u8], from: u8, to: u8) -> super::Unwind {
        let name = String::from_utf8_lossy(name);
        if from != b'V' && to != b'V' && is_reference(from) != is_reference(to) {
            let message = format!("boxing di VarHandle.{name} belum didukung (ADR 0007)");
            eprintln!("orata-vm: {message}");
            return self.wrong_type(&message);
        }
        self.wrong_type(&format!("tipe VarHandle.{name} tidak cocok"))
    }

    fn unsupported_access(&mut self) -> super::Unwind {
        self.throw("Ljava/lang/UnsupportedOperationException;", None)
    }

    fn cast_error(&mut self, actual: ClassId, wanted: ClassId) -> super::Unwind {
        let linker = &self.vm().linker;
        let message = format!(
            "{} cannot be cast to {}",
            dotted(linker, actual),
            dotted(linker, wanted)
        );
        self.throw("Ljava/lang/ClassCastException;", Some(message))
    }

    pub(super) fn boot_class(&mut self, descriptor: &str) -> Exec<ClassId> {
        let result = self.vm().linker.load_class(Linker::BOOT, descriptor);
        self.check(result)
    }

    /// Offset field milik kelas boot, dicari berdasarkan nama (ADR 0001).
    pub(super) fn boot_field(&mut self, class: &str, name: &str, ty: &str) -> Exec<u32> {
        let class = self.boot_class(class)?;
        let linker = &self.vm().linker;
        let field = linker
            .lookup_signature(name, ty)
            .and_then(|sig| linker.class(class).declared_fields.get(&sig))
            .map(|&field| linker.field(field).offset);
        let missing = || LinkError::new(ErrorKind::NoSuchField, name);
        self.check(field.ok_or_else(missing))
    }

    /// Kelas yang diwakili objek `Class`.
    pub(super) fn represented(&mut self, object: ObjRef) -> Exec<ClassId> {
        match self.vm().class_id_of(object) {
            Some(class) => Ok(class),
            None => self.verify_error("objek Class tidak dikenal"),
        }
    }

    pub(super) fn invoke_polymorphic(&mut self, instruction: Instruction) -> Exec {
        let Operands::Polymorphic {
            arguments,
            index,
            proto,
        } = instruction.operands
        else {
            return self.verify_error("invoke-polymorphic rusak");
        };
        let dex = self.stack().frames.last().map_or(0, |frame| frame.code.dex);
        let linker = &self.vm().linker;
        let file = &linker.dex[dex as usize];
        let target = file.method(MethodIdx(index)).and_then(|method| {
            let class = file.type_descriptor(method.class)?.as_bytes();
            let name = file.string(method.name)?.as_bytes();
            let proto = file.proto(ProtoIdx(proto))?;
            let type_of = |ty: TypeIdx| {
                let name = file.type_descriptor(ty)?.as_bytes();
                Ok::<_, orata_dex::DexError>(name.first().copied().unwrap_or_default())
            };
            let parameters = proto.parameters.iter().map(|&ty| type_of(ty));
            let parameters = parameters.collect::<Result<Vec<u8>, _>>()?;
            let returns = (type_of(proto.return_type)?, proto.return_type);
            Ok((class, name, parameters, returns))
        });
        let (class, name, parameters, (returns, return_type)) = self.check(target)?;
        let mode = (class == VAR_HANDLE.as_bytes())
            .then(|| Mode::of(name))
            .flatten();
        let Some(mode) = mode else {
            let message = format!(
                "invoke-polymorphic {}.{} belum didukung (ADR 0007)",
                String::from_utf8_lossy(class),
                String::from_utf8_lossy(name)
            );
            eprintln!("orata-vm: {message}");
            return self.verify_error(&message);
        };

        let registers: Vec<usize> = arguments.iter().map(|register| register as usize).collect();
        let Some((&receiver, registers)) = registers.split_first() else {
            return self.verify_error("invoke-polymorphic tanpa penerima");
        };
        let handle = self.non_null(receiver)?;
        let actual = self.class_of(handle);
        let base = self.boot_class(VAR_HANDLE)?;
        if !self.vm().linker.is_assignable(actual, base) {
            return self.verify_error("penerima bukan VarHandle");
        }

        // Apa yang ditunjuk handle ini.
        let field_class = self.boot_class(FIELD_HANDLE)?;
        let field = if actual == field_class {
            let offset = self.boot_field(FIELD_HANDLE, "artField", "J")?;
            let index = self.vm().read_raw(handle, offset, b'J');
            Some(FieldRef(index as u32))
        } else {
            None
        };
        let class_field = "Ljava/lang/Class;";
        let offset = self.boot_field(VAR_HANDLE, "varType", class_field)?;
        let var_type = self.vm().heap.read_ref(handle, offset);
        let var_type = self.represented(var_type)?;
        let offset = self.boot_field(VAR_HANDLE, "coordinateType0", class_field)?;
        let coordinate = self.vm().heap.read_ref(handle, offset);
        let linker = &self.vm().linker;
        let ty = linker.descriptor(var_type).bytes().next().unwrap_or(b'L');
        let (is_static, is_final) = field.map_or((false, false), |field| {
            let field = linker.field(field);
            (field.is_static(), field.access_flags & flags::FINAL != 0)
        });
        if (is_final && mode != Mode::Get) || !mode.allows(ty) {
            return Err(self.unsupported_access());
        }

        let coordinates = match (field, is_static) {
            (Some(_), true) => 0,
            (Some(_), false) => 1,
            (None, _) => 2,
        };
        if parameters.len() != coordinates + mode.values() {
            return Err(self.wrong_type("jumlah argumen VarHandle salah"));
        }
        // Register dan tipe tiap parameter; `long` dan `double` memakai dua register.
        let mut at = 0;
        let mut inputs = Vec::new();
        for &parameter in &parameters {
            let wide = matches!(parameter, b'J' | b'D');
            let Some(&register) = registers.get(at) else {
                return self.verify_error("register invoke-polymorphic kurang");
            };
            inputs.push((parameter, register, wide));
            at += 1 + usize::from(wide);
        }
        if at != registers.len() {
            return self.verify_error("register invoke-polymorphic berlebih");
        }

        let result_type = match mode {
            Mode::Set => b'V',
            Mode::CompareAndSet => b'Z',
            _ => ty,
        };
        let convertible = returns == b'V'
            || (result_type != b'V'
                && if is_reference(result_type) {
                    is_reference(returns)
                } else {
                    widen(result_type, returns, 0).is_some()
                });
        if !convertible {
            return Err(self.no_conversion(name, result_type, returns));
        }

        // Lokasi. `<clinit>` bisa menjalankan GC, tetapi argumen tetap di register.
        let (object, offset) = match field {
            Some(field) if is_static => {
                let class = self.vm().linker.field(field).class;
                self.ensure_initialized(class)?;
                let found = self.vm().static_field(field);
                let (object, offset, _) = self.check(found)?;
                (object, offset)
            }
            Some(field) => {
                let (parameter, register, _) = inputs[0];
                if !is_reference(parameter) {
                    return Err(self.wrong_type("penerima VarHandle bukan objek"));
                }
                let object = self.non_null(register)?;
                let (actual, wanted) = (self.class_of(object), self.represented(coordinate)?);
                if !self.vm().linker.is_assignable(actual, wanted) {
                    return Err(self.cast_error(actual, wanted));
                }
                let found = self.vm().field_address(object, field);
                (object, self.check(found)?.0)
            }
            None => {
                let (parameter, register, _) = inputs[0];
                if !is_reference(parameter) {
                    return Err(self.wrong_type("VarHandle array butuh array"));
                }
                let array = self.non_null(register)?;
                let (actual, wanted) = (self.class_of(array), self.represented(coordinate)?);
                if !self.vm().linker.is_assignable(actual, wanted) {
                    return Err(self.cast_error(actual, wanted));
                }
                let (parameter, register, _) = inputs[1];
                let Some(index) = widen(parameter, b'I', self.get(register).into()) else {
                    return Err(self.wrong_type("index array bukan int"));
                };
                let found = self.vm().element(array, index as i32);
                (array, self.check(found)?.0)
            }
        };

        // Nilai, diubah ke bit yang sama dengan isi slotnya.
        let mut values = [0u64; 2];
        for (value, &(parameter, register, wide)) in values.iter_mut().zip(&inputs[coordinates..]) {
            *value = if is_reference(ty) {
                if !is_reference(parameter) {
                    return Err(self.no_conversion(name, parameter, ty));
                }
                let reference = self.object(register);
                if !reference.is_null() {
                    let actual = self.class_of(reference);
                    if !self.vm().linker.is_assignable(actual, var_type) {
                        return Err(self.cast_error(actual, var_type));
                    }
                }
                reference.0.into()
            } else {
                match widen(parameter, ty, self.read(register, wide)) {
                    Some(bits) => bits,
                    None => return Err(self.no_conversion(name, parameter, ty)),
                }
            };
        }
        // Yang akan ditulis selalu nilai terakhir.
        if field.is_none() && is_reference(ty) && mode != Mode::Get {
            let (_, register, _) = inputs[inputs.len() - 1];
            let stored = self.object(register);
            self.check_store(object, stored)?;
        }

        let old = self.vm().read_raw(object, offset, ty);
        let [first, second] = values;
        let (new, result) = match mode {
            Mode::Get => (None, old),
            Mode::Set => (Some(first), 0),
            Mode::CompareAndSet => ((old == first).then_some(second), u64::from(old == first)),
            Mode::CompareAndExchange => ((old == first).then_some(second), old),
            Mode::GetAndSet => (Some(first), old),
            Mode::Add | Mode::Bitwise(_) => {
                // Awal keluarga operasi int, long, float, dan double di `arith`.
                let family = match ty {
                    b'J' => 11,
                    b'F' => 22,
                    b'D' => 27,
                    _ => 0,
                };
                let operation = if let Mode::Bitwise(operation) = mode {
                    operation
                } else {
                    0
                };
                (arith::binary(family + operation, old, first), old)
            }
        };
        if let Some(new) = new {
            self.vm().write_raw(object, offset, ty, new);
        }

        let mut out = (0, ObjRef::NULL);
        if returns != b'V' {
            if is_reference(result_type) {
                let reference = ObjRef(result as u32);
                // Di-root lebih dulu, lalu diperiksa.
                self.stack().result = (result, reference);
                if !reference.is_null() {
                    let wanted = self.resolve_type(return_type.0)?;
                    let actual = self.class_of(reference);
                    if !self.vm().linker.is_assignable(actual, wanted) {
                        return Err(self.cast_error(actual, wanted));
                    }
                }
                out = (result, reference);
            } else {
                out.0 = widen(result_type, returns, result).unwrap_or_default();
            }
        }
        self.stack().result = out;
        Ok(())
    }

    /// `MethodHandles.lookup()`: mengingat kelas pemanggilnya untuk pemeriksaan akses.
    pub(super) fn new_lookup(&mut self) -> Exec<ObjRef> {
        let caller = self.current_class();
        let prepared = self.vm().prepare(caller);
        let caller = self.check(prepared)?;
        let class = self.boot_class(LOOKUP)?;
        let offset = self.boot_field(LOOKUP, "lookupClass", "Ljava/lang/Class;")?;
        let result = self.vm().scope(|vm| {
            let lookup = vm.new_object(class)?;
            let lookup = vm.deref(lookup);
            vm.write_raw(lookup, offset, b'L', caller.0.into());
            Ok::<_, VmError>(lookup)
        });
        self.check(result)
    }

    /// `findVarHandle` dan `findStaticVarHandle`. Argumennya `lookup`, kelas pemilik,
    /// nama, dan tipe.
    pub(super) fn find_var_handle(
        &mut self,
        arguments: &[(u32, ObjRef)],
        is_static: bool,
    ) -> Exec<ObjRef> {
        let &[(_, lookup), (_, owner), (_, name), (_, ty)] = arguments else {
            return self.verify_error("argumen findVarHandle salah");
        };
        if owner.is_null() || name.is_null() || ty.is_null() {
            return Err(self.raise(VmError::NullPointer));
        }
        let offset = self.boot_field(LOOKUP, "lookupClass", "Ljava/lang/Class;")?;
        let from = self.vm().heap.read_ref(lookup, offset);
        let (from, class) = (self.represented(from)?, self.represented(owner)?);
        let var_type = self.represented(ty)?;
        let read = self.vm().scope(|vm| {
            let name = vm.local(name);
            vm.string(name)
        });
        let name = String::from_utf16_lossy(&self.check(read)?);

        let linker = &self.vm().linker;
        let sig = linker.lookup_signature(&name, &linker.descriptor(var_type));
        let mut supers = Vec::new();
        let mut next = Some(class);
        while let Some(id) = next {
            supers.push(id);
            next = linker.class(id).superclass;
        }
        supers.extend(&linker.class(class).all_interfaces);
        let found = sig.and_then(|sig| {
            supers
                .iter()
                .find_map(|&id| linker.class(id).declared_fields.get(&sig).copied())
        });
        let Some(field) = found else {
            let message = format!("{}.{name}", dotted(linker, class));
            return Err(self.throw("Ljava/lang/NoSuchFieldException;", Some(message)));
        };
        let declared = linker.field(field);
        let accessible = declared.is_static() == is_static
            && linker.can_access_class(linker.class(from), linker.class(class))
            && linker.can_access_member(from, declared.class, declared.access_flags);
        if !accessible {
            let message = format!("{}.{name}", dotted(linker, class));
            return Err(self.throw("Ljava/lang/IllegalAccessException;", Some(message)));
        }

        let handle_class = self.boot_class(FIELD_HANDLE)?;
        let var_type_at = self.boot_field(VAR_HANDLE, "varType", "Ljava/lang/Class;")?;
        let coordinate_at = self.boot_field(VAR_HANDLE, "coordinateType0", "Ljava/lang/Class;")?;
        let field_at = self.boot_field(FIELD_HANDLE, "artField", "J")?;
        let coordinate = if is_static { ObjRef::NULL } else { owner };
        let result = self.vm().scope(|vm| {
            let handle = vm.new_object(handle_class)?;
            let handle = vm.deref(handle);
            vm.write_raw(handle, var_type_at, b'L', ty.0.into());
            vm.write_raw(handle, coordinate_at, b'L', coordinate.0.into());
            vm.write_raw(handle, field_at, b'J', field.0.into());
            Ok::<_, VmError>(handle)
        });
        self.check(result)
    }
}
