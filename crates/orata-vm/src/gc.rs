//! Tahap mark dari ADR 0002: penelusuran dengan stack eksplisit, reference, finalizer.

use crate::heap::{Heap, ObjRef};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReferenceKind {
    Soft,
    Weak,
    Phantom,
}

/// Bentuk objek sebuah kelas, cukup untuk menelusurinya.
pub(crate) enum Shape {
    Instance {
        size: u32,
        refs: Box<[u32]>,
        reference: Option<ReferenceKind>,
        finalizable: bool,
    },
    Array {
        element: u32,
        references: bool,
    },
    String,
    /// Objek `java.lang.Class`.
    Class {
        refs: Box<[u32]>,
    },
}

/// Area static di dalam objek `Class`.
pub(crate) struct Statics {
    pub base: u32,
    pub refs: Box<[u32]>,
}

pub(crate) struct Types {
    /// Diindeks nomor kelas. Terisi saat objek `Class`-nya dibuat.
    pub shapes: Vec<Option<(Shape, Statics)>>,
    /// Offset nomor kelas di dalam setiap objek `Class`.
    pub class_index: u32,
    pub referent: u32,
    pub queue: u32,
}

pub(crate) const ARRAY_LENGTH: u32 = 8;

pub(crate) fn array_data(element: u32) -> u32 {
    if element == 8 { 16 } else { 12 }
}

impl Types {
    /// Nomor kelas sebuah objek, dibaca lewat objek `Class` yang ditunjuk headernya.
    pub(crate) fn class_of(&self, heap: &Heap, object: ObjRef) -> usize {
        let class_object = heap.read_ref(object, 0);
        heap.read_u32(class_object, self.class_index) as usize
    }

    pub(crate) fn shape(&self, class: usize) -> Option<&(Shape, Statics)> {
        self.shapes.get(class)?.as_ref()
    }
}

#[derive(Default)]
pub(crate) struct Marked {
    /// `Reference` yang baru dikosongkan dan punya `ReferenceQueue`.
    pub cleared: Vec<ObjRef>,
    /// Objek dengan finalizer yang baru tidak terjangkau.
    pub finalize: Vec<ObjRef>,
}

struct Marker<'h> {
    heap: &'h mut Heap,
    types: &'h Types,
    preserve_soft: bool,
    stack: Vec<ObjRef>,
    discovered: Vec<(ReferenceKind, ObjRef)>,
    cleared: Vec<ObjRef>,
}

impl Marker<'_> {
    fn mark(&mut self, object: ObjRef) {
        if self.heap.mark(object) {
            self.stack.push(object);
        }
    }

    fn mark_at(&mut self, object: ObjRef, offset: u32) {
        self.mark(self.heap.read_ref(object, offset));
    }

    fn drain(&mut self) {
        while let Some(object) = self.stack.pop() {
            let class_object = self.heap.read_ref(object, 0);
            // Objek `Class` pertama sedang dibuat kalau header-nya masih kosong.
            if class_object.is_null() {
                continue;
            }
            self.mark(class_object);
            let types = self.types;
            let Some((shape, _)) = types.shape(types.class_of(self.heap, object)) else {
                continue;
            };
            match shape {
                Shape::Instance {
                    refs, reference, ..
                } => {
                    for &offset in refs {
                        if let Some(kind) = *reference
                            && offset == types.referent
                            && !(kind == ReferenceKind::Soft && self.preserve_soft)
                        {
                            self.discovered.push((kind, object));
                            continue;
                        }
                        self.mark_at(object, offset);
                    }
                }
                Shape::Array { references, .. } => {
                    if *references {
                        let length = self.heap.read_u32(object, ARRAY_LENGTH);
                        for index in 0..length {
                            self.mark_at(object, array_data(4) + index * 4);
                        }
                    }
                }
                Shape::String => {}
                Shape::Class { refs } => {
                    for &offset in refs {
                        self.mark_at(object, offset);
                    }
                    let represented = self.heap.read_u32(object, types.class_index) as usize;
                    if let Some((_, statics)) = types.shape(represented) {
                        for &offset in &statics.refs {
                            self.mark_at(object, statics.base + offset);
                        }
                    }
                }
            }
        }
    }

    /// Mengosongkan reference jenis `kinds` yang referent-nya tidak terjangkau.
    fn clear_dead(&mut self, kinds: &[ReferenceKind]) {
        let (chosen, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.discovered)
            .into_iter()
            .partition(|(kind, _)| kinds.contains(kind));
        self.discovered = rest;
        for (_, reference) in chosen {
            let referent = self.heap.read_ref(reference, self.types.referent);
            if referent.is_null() || self.heap.is_marked(referent) {
                continue;
            }
            self.heap.write_u32(reference, self.types.referent, 0);
            if !self.heap.read_ref(reference, self.types.queue).is_null() {
                self.cleared.push(reference);
            }
        }
    }
}

/// `finalizable` berisi objek yang finalizer-nya belum pernah diantrekan.
pub(crate) fn mark(
    heap: &mut Heap,
    types: &Types,
    roots: impl IntoIterator<Item = ObjRef>,
    preserve_soft: bool,
    finalizable: &mut Vec<ObjRef>,
) -> Marked {
    use ReferenceKind::{Phantom, Soft, Weak};
    let mut marker = Marker {
        heap,
        types,
        preserve_soft,
        stack: Vec::new(),
        discovered: Vec::new(),
        cleared: Vec::new(),
    };
    for root in roots {
        marker.mark(root);
    }
    marker.drain();
    marker.clear_dead(&[Soft, Weak]);

    let (alive, dead): (Vec<_>, Vec<_>) = std::mem::take(finalizable)
        .into_iter()
        .partition(|&object| marker.heap.is_marked(object));
    *finalizable = alive;
    for &object in &dead {
        marker.mark(object);
    }
    marker.drain();
    marker.clear_dead(&[Soft, Weak]);
    marker.clear_dead(&[Phantom]);
    Marked {
        cleared: marker.cleared,
        finalize: dead,
    }
}
