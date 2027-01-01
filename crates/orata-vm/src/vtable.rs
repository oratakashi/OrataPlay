//! Vtable dan tabel interface, termasuk default method dan method tanpa implementasi.

use std::collections::HashMap;

use crate::class::{Class, ClassId, MethodRef, SigId, Slot, Target, flags};
use crate::error::{ErrorKind, LinkError, Result};
use crate::linker::{Linker, MAX_TABLE};

/// Method dengan signature yang sama dari berbagai interface.
type Candidates = Vec<(ClassId, MethodRef)>;

impl Linker<'_> {
    pub(crate) fn link_vtable(&mut self, class: &mut Class, virtuals: &[MethodRef]) -> Result<()> {
        // Vtable interface hanya berisi method-nya sendiri, sebagai daftar nomor.
        if class.is_interface() {
            for &method in virtuals {
                let sig = self.methods[method.index()].sig;
                let index = self.append(class, sig, self.target_of(method))?;
                self.methods[method.index()].vtable_index = Some(index);
            }
            return Ok(());
        }
        if let Some(superclass) = class.superclass {
            class.vtable = self.class(superclass).vtable.clone();
        }
        let mut positions: HashMap<SigId, Vec<u32>> = HashMap::new();
        for (index, slot) in (0..).zip(&class.vtable) {
            positions.entry(slot.sig).or_default().push(index);
        }

        for &method in virtuals {
            let sig = self.methods[method.index()].sig;
            let target = self.target_of(method);
            let mut first = None;
            for &index in positions.get(&sig).into_iter().flatten() {
                let old = self.method(class.vtable[index as usize].method());
                let owner = self.owner(class, old.class);
                // Method package-private hanya bisa ditimpa dari paket yang sama.
                let visible = owner.is_interface()
                    || old.access_flags & (flags::PUBLIC | flags::PROTECTED) != 0
                    || (owner.loader == class.loader && owner.package() == class.package());
                if !visible {
                    continue;
                }
                if !owner.is_interface() && old.access_flags & flags::FINAL != 0 {
                    let name = self.method_name(class.vtable[index as usize].method());
                    return Err(LinkError::new(
                        ErrorKind::Linkage,
                        format!("menimpa method final {name}"),
                    ));
                }
                class.vtable[index as usize].target = target;
                first.get_or_insert(index);
            }
            let index = match first {
                Some(index) => index,
                None => {
                    let index = self.append(class, sig, target)?;
                    positions.entry(sig).or_default().push(index);
                    index
                }
            };
            self.methods[method.index()].vtable_index = Some(index);
        }
        self.link_interfaces(class, &mut positions)
    }

    /// Kelas yang sedang disusun belum disimpan di daftar, jadi diambil dari `pending`.
    fn owner<'s>(&'s self, pending: &'s Class, id: ClassId) -> &'s Class {
        self.classes.get(id.index()).unwrap_or(pending)
    }

    fn target_of(&self, method: MethodRef) -> Target {
        if self.method(method).is_abstract() {
            Target::Abstract(method)
        } else {
            Target::Method(method)
        }
    }

    fn append(&self, class: &mut Class, sig: SigId, target: Target) -> Result<u32> {
        if class.vtable.len() >= MAX_TABLE {
            return Err(LinkError::new(
                ErrorKind::ClassFormat,
                "terlalu banyak method",
            ));
        }
        let index = class.vtable.len() as u32;
        class.vtable.push(Slot { sig, target });
        Ok(index)
    }

    fn link_interfaces(
        &mut self,
        class: &mut Class,
        positions: &mut HashMap<SigId, Vec<u32>>,
    ) -> Result<()> {
        let mut candidates: HashMap<SigId, Candidates> = HashMap::new();
        // Urutan signature mengikuti kemunculan pertama, supaya vtable selalu sama.
        let mut order = Vec::new();
        for &interface in &class.all_interfaces {
            for slot in &self.class(interface).vtable {
                let entry = candidates.entry(slot.sig).or_default();
                if entry.is_empty() {
                    order.push(slot.sig);
                }
                entry.push((interface, slot.method()));
            }
        }

        let mut chosen = HashMap::with_capacity(order.len());
        for sig in order {
            let existing = positions.get(&sig);
            let from_class = |index: &&u32| {
                let method = self.method(class.vtable[**index as usize].method());
                !self.owner(class, method.class).is_interface()
            };
            let public = |index: &&u32| {
                self.method(class.vtable[**index as usize].method())
                    .is_public()
            };
            // Method dari kelas selalu menang atas default method.
            let mut class_methods = existing.into_iter().flatten().rev().filter(from_class);
            let implementation = class_methods
                .clone()
                .find(public)
                .or_else(|| class_methods.next());
            let index = if let Some(&index) = implementation {
                index
            } else {
                let target = self.default_target(&candidates[&sig]);
                match existing.and_then(|indices| indices.first()) {
                    Some(&index) => {
                        class.vtable[index as usize].target = target;
                        index
                    }
                    None => {
                        let index = self.append(class, sig, target)?;
                        positions.entry(sig).or_default().push(index);
                        index
                    }
                }
            };
            chosen.insert(sig, index);
        }

        for &interface in &class.all_interfaces {
            let table = self.class(interface).vtable.iter();
            let table = table.map(|slot| chosen[&slot.sig]).collect();
            class.itables.insert(interface, table);
        }
        Ok(())
    }

    /// Default method yang paling spesifik, sesuai JVMS 5.4.3.3.
    pub(crate) fn default_target(&self, candidates: &[(ClassId, MethodRef)]) -> Target {
        let specific: Vec<MethodRef> = candidates
            .iter()
            .filter(|(interface, _)| {
                !candidates
                    .iter()
                    .any(|(other, _)| self.class(*other).all_interfaces.contains(interface))
            })
            .map(|(_, method)| *method)
            .collect();
        let mut concrete = specific.iter().filter(|m| !self.method(**m).is_abstract());
        match (concrete.next(), concrete.next()) {
            (Some(&method), None) => Target::Method(method),
            (Some(&method), Some(_)) => Target::Conflict(method),
            // Daftar tidak pernah kosong, dan hierarki interface tidak bersiklus.
            (None, _) => Target::Abstract(specific[0]),
        }
    }
}
