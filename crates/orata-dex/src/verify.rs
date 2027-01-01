//! Pemeriksaan lapis 2 dari ADR 0005: struktur satu method, sebelum dijalankan.
//!
//! Aturannya mengikuti pemeriksaan statis di verifier ART, tanpa bagian tipe.

use crate::code::CodeItem;
use crate::container::to_usize;
use crate::error::{DexError, Result};
use crate::file::{DexFile, TypeIdx};
use crate::instruction::{Arguments, Instruction, Ints, Item, Operands, Payload};
use crate::opcode::{Flow, IndexKind, Opcode};

/// Isi sebuah alamat di dalam kode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
    /// Bagian tengah sebuah item.
    Middle,
    Instruction,
    MoveResult,
    MoveException,
    Payload,
    /// Tabel `switch` yang sudah dipakai sebuah instruksi.
    UsedPayload,
}

fn bad(pc: u32, reason: &'static str) -> DexError {
    DexError::BadInstruction { pc, reason }
}

struct Verifier<'c, 'a> {
    dex: &'c DexFile<'a>,
    code: &'c CodeItem<'a>,
    slots: Vec<Slot>,
}

/// Setelah ini berhasil, hal berikut berlaku untuk setiap instruksi yang bisa dicapai:
/// register ada di dalam frame, index ada di tabelnya, eksekusi selalu berpindah ke
/// awal sebuah instruksi, dan `move-result` selalu tepat setelah instruksi yang
/// menghasilkan nilai.
pub(crate) fn verify<'a>(dex: &DexFile<'a>, code: &CodeItem<'a>) -> Result<()> {
    let mut verifier = Verifier {
        dex,
        code,
        slots: vec![Slot::Middle; code.instructions.len()],
    };
    verifier.mark_slots()?;
    verifier.check_tries()?;
    for (pc, item) in code.instructions.items() {
        if let Item::Instruction(instruction) = item? {
            verifier.check_registers(pc, &instruction)?;
            verifier.check_index(pc, &instruction)?;
            verifier.check_targets(pc, &instruction)?;
        }
    }
    verifier.check_flow()
}

impl<'a> Verifier<'_, 'a> {
    fn mark_slots(&mut self) -> Result<()> {
        for (pc, item) in self.code.instructions.items() {
            let kind = match item? {
                Item::Payload(_) => Slot::Payload,
                Item::Instruction(instruction) => match instruction.opcode {
                    Opcode::MoveResult | Opcode::MoveResultWide | Opcode::MoveResultObject => {
                        Slot::MoveResult
                    }
                    Opcode::MoveException => Slot::MoveException,
                    _ => Slot::Instruction,
                },
            };
            if let Some(slot) = self.slots.get_mut(to_usize(pc)) {
                *slot = kind;
            }
        }
        Ok(())
    }

    /// `Middle` juga untuk alamat di luar kode.
    fn slot(&self, pc: u32) -> Slot {
        self.slots
            .get(to_usize(pc))
            .copied()
            .unwrap_or(Slot::Middle)
    }

    fn check_tries(&self) -> Result<()> {
        for item in &self.code.tries {
            let at_end = to_usize(item.end) == self.slots.len();
            if self.slot(item.start) == Slot::Middle
                || (!at_end && self.slot(item.end) == Slot::Middle)
            {
                return Err(bad(item.start, "rentang try memotong instruksi"));
            }
        }
        for handler in &self.code.handlers {
            let typed = handler.typed.iter().map(|(_, address)| *address);
            for address in typed.chain(handler.catch_all) {
                if let Slot::Middle | Slot::MoveResult = self.slot(address) {
                    return Err(bad(address, "handler dimulai di tempat yang salah"));
                }
            }
        }
        Ok(())
    }

    fn check_registers(&self, pc: u32, instruction: &Instruction) -> Result<()> {
        let size = u32::from(self.code.registers_size);
        let wide = instruction.opcode.info().wide;
        let check = |register: u16, wide: bool| {
            if u32::from(register).saturating_add(wide.into()) < size {
                Ok(())
            } else {
                Err(bad(pc, "register di luar frame"))
            }
        };
        match instruction.operands {
            Operands::None | Operands::Branch { .. } => Ok(()),
            Operands::A { a }
            | Operands::Literal { a, .. }
            | Operands::BranchA { a, .. }
            | Operands::Payload { a, .. }
            | Operands::IndexA { a, .. } => check(a, wide.a),
            Operands::AB { a, b }
            | Operands::BinaryLiteral { a, b, .. }
            | Operands::BranchAB { a, b, .. }
            | Operands::IndexAB { a, b, .. } => {
                check(a, wide.a)?;
                check(b, wide.b)
            }
            Operands::ABC { a, b, c } => {
                check(a, wide.a)?;
                check(b, wide.b)?;
                check(c, wide.c)
            }
            Operands::Arguments { arguments, .. } | Operands::Polymorphic { arguments, .. } => {
                self.check_arguments(pc, instruction.opcode, &arguments)
            }
        }
    }

    fn check_arguments(&self, pc: u32, opcode: Opcode, arguments: &Arguments) -> Result<()> {
        let size = u32::from(self.code.registers_size);
        // Register range berurutan, jadi cukup dengan yang terakhir.
        let inside = match arguments {
            Arguments::List { .. } => arguments.iter().all(|register| register < size),
            Arguments::Range { first, count } => {
                u32::from(*first).saturating_add((*count).into()) <= size
            }
        };
        if !inside {
            return Err(bad(pc, "register di luar frame"));
        }
        if arguments.is_empty() && has_receiver(opcode) {
            return Err(bad(pc, "invoke tanpa objek penerima"));
        }
        Ok(())
    }

    fn check_index(&self, pc: u32, instruction: &Instruction) -> Result<()> {
        let (Operands::IndexA { index, .. }
        | Operands::IndexAB { index, .. }
        | Operands::Arguments { index, .. }
        | Operands::Polymorphic { index, .. }) = instruction.operands
        else {
            return Ok(());
        };
        let header = self.dex.header();
        let (kind, limit) = match instruction.opcode.info().index {
            IndexKind::None => return Ok(()),
            IndexKind::String => ("string", header.string_ids.size),
            IndexKind::Type => ("type", header.type_ids.size),
            IndexKind::Field => ("field", header.field_ids.size),
            IndexKind::Method | IndexKind::MethodAndProto => ("method", header.method_ids.size),
            IndexKind::CallSite => ("call_site", self.dex.call_site_count()),
            IndexKind::MethodHandle => ("method_handle", self.dex.method_handle_count()),
            IndexKind::Proto => ("proto", header.proto_ids.size),
        };
        check_limit(kind, index, limit)?;
        if let Operands::Polymorphic { proto, .. } = instruction.operands {
            check_limit("proto", proto, header.proto_ids.size)?;
        }
        self.check_created_type(pc, instruction.opcode, index)
    }

    /// Jenis tipe untuk instruksi yang membuat objek.
    fn check_created_type(&self, pc: u32, opcode: Opcode, index: u32) -> Result<()> {
        let is_array = match opcode {
            Opcode::NewInstance => false,
            Opcode::NewArray | Opcode::FilledNewArray | Opcode::FilledNewArrayRange => true,
            _ => return Ok(()),
        };
        let descriptor = self.dex.type_descriptor(TypeIdx(index))?;
        let descriptor = descriptor.as_bytes();
        if !is_array {
            return if descriptor.first() == Some(&b'L') {
                Ok(())
            } else {
                Err(bad(pc, "new-instance untuk tipe yang bukan kelas"))
            };
        }
        if descriptor.first() != Some(&b'[') {
            return Err(bad(pc, "tipe array bukan array"));
        }
        if opcode != Opcode::NewArray && matches!(descriptor, b"[J" | b"[D") {
            return Err(bad(pc, "filled-new-array dengan elemen 64 bit"));
        }
        Ok(())
    }

    /// Alamat tujuan lompatan, kalau ia boleh menjadi tujuan.
    fn target(&self, pc: u32, offset: i32) -> Result<u32> {
        let target = pc
            .checked_add_signed(offset)
            .ok_or(bad(pc, "lompatan ke luar kode"))?;
        match self.slot(target) {
            Slot::Middle => Err(bad(pc, "lompatan bukan ke awal instruksi")),
            Slot::MoveResult | Slot::MoveException => {
                Err(bad(pc, "lompatan ke move-result atau move-exception"))
            }
            // Payload ditolak di check_flow, hanya kalau lompatannya bisa dicapai.
            Slot::Instruction | Slot::Payload | Slot::UsedPayload => Ok(target),
        }
    }

    fn payload(&self, pc: u32, offset: i32) -> Result<(u32, Payload<'a>)> {
        let address = pc
            .checked_add_signed(offset)
            .ok_or(bad(pc, "payload di luar kode"))?;
        if !matches!(self.slot(address), Slot::Payload | Slot::UsedPayload) {
            return Err(bad(pc, "offset payload tidak menunjuk payload"));
        }
        if !address.is_multiple_of(2) {
            return Err(bad(pc, "payload tidak selaras 4 byte"));
        }
        match self.code.instructions.decode(address)? {
            (Item::Payload(payload), _) => Ok((address, payload)),
            _ => Err(bad(pc, "offset payload tidak menunjuk payload")),
        }
    }

    fn check_targets(&mut self, pc: u32, instruction: &Instruction) -> Result<()> {
        match instruction.operands {
            Operands::Branch { offset }
            | Operands::BranchA { offset, .. }
            | Operands::BranchAB { offset, .. } => {
                if offset == 0 && instruction.opcode != Opcode::Goto32 {
                    return Err(bad(pc, "lompatan ke dirinya sendiri"));
                }
                self.target(pc, offset).map(drop)
            }
            Operands::Payload { offset, .. } => {
                let (address, payload) = self.payload(pc, offset)?;
                let targets = match (instruction.opcode, payload) {
                    (Opcode::PackedSwitch, Payload::PackedSwitch { first_key, targets }) => {
                        check_packed_keys(pc, first_key, targets)?;
                        targets
                    }
                    (Opcode::SparseSwitch, Payload::SparseSwitch { keys, targets }) => {
                        if !keys.iter().is_sorted_by(|a, b| a < b) {
                            return Err(bad(pc, "kunci sparse-switch tidak terurut"));
                        }
                        targets
                    }
                    (Opcode::FillArrayData, Payload::ArrayData { width, .. }) => {
                        return if matches!(width, 1 | 2 | 4 | 8) {
                            Ok(())
                        } else {
                            Err(bad(pc, "lebar elemen array tidak valid"))
                        };
                    }
                    _ => return Err(bad(pc, "jenis payload tidak cocok")),
                };
                // Selain sama dengan ART, ini menjaga biaya tetap linear: tanpa aturan
                // ini, ribuan switch bisa berbagi satu tabel besar.
                match self.slots.get_mut(to_usize(address)) {
                    Some(slot @ Slot::Payload) => *slot = Slot::UsedPayload,
                    _ => return Err(bad(pc, "tabel switch dipakai dua kali")),
                }
                targets
                    .iter()
                    .try_for_each(|offset| self.target(pc, offset).map(drop))
            }
            _ => Ok(()),
        }
    }

    /// Menelusuri semua instruksi yang bisa dicapai dari awal method.
    fn check_flow(&self) -> Result<()> {
        let mut reached = vec![false; self.slots.len()];
        let mut handler_reached = vec![false; self.code.handlers.len()];
        if let Slot::MoveResult | Slot::MoveException = self.slot(0) {
            return Err(bad(
                0,
                "method dimulai dengan move-result atau move-exception",
            ));
        }
        let mut pending = vec![0];
        while let Some(pc) = pending.pop() {
            match reached.get_mut(to_usize(pc)) {
                Some(reached @ false) => *reached = true,
                _ => continue,
            }
            let (Item::Instruction(instruction), units) = self.code.instructions.decode(pc)? else {
                return Err(bad(pc, "eksekusi masuk ke payload"));
            };
            let info = instruction.opcode.info();
            if let Flow::Next | Flow::If | Flow::Switch = info.flow {
                let next = pc.saturating_add(units);
                match self.slot(next) {
                    Slot::Middle => return Err(bad(pc, "eksekusi melewati akhir kode")),
                    Slot::MoveException => {
                        return Err(bad(next, "move-exception di luar awal handler"));
                    }
                    Slot::MoveResult if !has_result(instruction.opcode) => {
                        return Err(bad(next, "move-result tanpa hasil sebelumnya"));
                    }
                    _ => pending.push(next),
                }
            }
            match instruction.operands {
                Operands::Branch { offset }
                | Operands::BranchA { offset, .. }
                | Operands::BranchAB { offset, .. } => pending.push(self.target(pc, offset)?),
                Operands::Payload { offset, .. } => {
                    if let (
                        _,
                        Payload::PackedSwitch { targets, .. }
                        | Payload::SparseSwitch { targets, .. },
                    ) = self.payload(pc, offset)?
                    {
                        for offset in targets.iter() {
                            pending.push(self.target(pc, offset)?);
                        }
                    }
                }
                _ => {}
            }
            if info.throws
                && let Some(index) = self.code.handler_index(pc)
                && let Some(reached @ false) = handler_reached.get_mut(index)
                && let Some(handler) = self.code.handlers.get(index)
            {
                *reached = true;
                pending.extend(handler.typed.iter().map(|(_, address)| *address));
                pending.extend(handler.catch_all);
            }
        }
        Ok(())
    }
}

fn check_limit(kind: &'static str, index: u32, limit: u32) -> Result<()> {
    if index < limit {
        Ok(())
    } else {
        Err(DexError::IndexOutOfRange { kind, index, limit })
    }
}

fn check_packed_keys(pc: u32, first_key: i32, targets: Ints<'_>) -> Result<()> {
    let last = i32::try_from(targets.len().saturating_sub(1)).unwrap_or(i32::MAX);
    match first_key.checked_add(last) {
        Some(_) => Ok(()),
        None => Err(bad(pc, "kunci packed-switch melewati batas int")),
    }
}

fn has_receiver(opcode: Opcode) -> bool {
    matches!(
        opcode.info().index,
        IndexKind::Method | IndexKind::MethodAndProto
    ) && !matches!(opcode, Opcode::InvokeStatic | Opcode::InvokeStaticRange)
}

/// Instruksi yang hasilnya diambil dengan `move-result`.
fn has_result(opcode: Opcode) -> bool {
    matches!(
        opcode.info().index,
        IndexKind::Method | IndexKind::MethodAndProto | IndexKind::CallSite
    ) || matches!(opcode, Opcode::FilledNewArray | Opcode::FilledNewArrayRange)
}
