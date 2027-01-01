//! Lock word dan monitor (ADR 0001 dan 0003). Semua perubahan terjadi sambil memegang
//! lock VM, jadi tidak perlu operasi atomik.

use crate::heap::{Heap, ObjRef};

const LOCK_WORD: u32 = 4;
const FAT: u32 = 0b01 << 30;
const HASH: u32 = 0b10 << 30;
const PAYLOAD: u32 = (1 << 30) - 1;
const RECURSION: u32 = 1 << 16;

pub(super) struct Monitor {
    object: ObjRef,
    /// 0 berarti bebas.
    pub owner: u32,
    pub count: u32,
    hash: u32,
    /// Thread yang sedang `wait`, yang paling lama di depan.
    pub waiters: Vec<u32>,
}

#[derive(Default)]
pub(crate) struct Monitors {
    list: Vec<Option<Monitor>>,
    free: Vec<usize>,
    seed: u32,
}

impl Monitors {
    pub(super) fn get(&mut self, index: usize) -> &mut Monitor {
        self.list[index]
            .as_mut()
            .expect("lock word menunjuk monitor hidup")
    }

    /// Mengubah lock word menjadi monitor penuh dan mengembalikan nomornya.
    pub(super) fn inflate(&mut self, heap: &mut Heap, object: ObjRef) -> usize {
        let word = heap.read_u32(object, LOCK_WORD);
        if word >> 30 == 1 {
            return (word & PAYLOAD) as usize;
        }
        let thin = word >> 30 == 0 && word != 0;
        let monitor = Monitor {
            object,
            owner: if thin { word % RECURSION } else { 0 },
            count: if thin { word / RECURSION + 1 } else { 0 },
            hash: if word >> 30 == 2 { word & PAYLOAD } else { 0 },
            waiters: Vec::new(),
        };
        let index = self.free.pop().unwrap_or_else(|| {
            self.list.push(None);
            self.list.len() - 1
        });
        self.list[index] = Some(monitor);
        // Paling banyak satu monitor per objek, jadi muat dalam 30 bit.
        heap.write_u32(object, LOCK_WORD, FAT | index as u32);
        index
    }

    /// `false` kalau dipegang thread lain.
    pub(super) fn try_lock(&mut self, heap: &mut Heap, object: ObjRef, thread: u32) -> bool {
        let word = heap.read_u32(object, LOCK_WORD);
        if word == 0 && thread < RECURSION {
            heap.write_u32(object, LOCK_WORD, thread);
            return true;
        }
        if word >> 30 == 0 && word != 0 {
            if word % RECURSION != thread {
                return false;
            }
            if word / RECURSION < PAYLOAD / RECURSION {
                heap.write_u32(object, LOCK_WORD, word + RECURSION);
                return true;
            }
        }
        let index = self.inflate(heap, object);
        let monitor = self.get(index);
        if monitor.owner != 0 && monitor.owner != thread {
            return false;
        }
        monitor.owner = thread;
        monitor.count += 1;
        true
    }

    /// `None` kalau `thread` tidak memegangnya. `Some(true)` kalau sekarang bebas.
    pub(super) fn unlock(&mut self, heap: &mut Heap, object: ObjRef, thread: u32) -> Option<bool> {
        let word = heap.read_u32(object, LOCK_WORD);
        match word >> 30 {
            0 if word != 0 && word % RECURSION == thread => {
                let free = word < RECURSION;
                let next = if free { 0 } else { word - RECURSION };
                heap.write_u32(object, LOCK_WORD, next);
                Some(free)
            }
            1 => {
                let monitor = self.get((word & PAYLOAD) as usize);
                if monitor.owner != thread {
                    return None;
                }
                monitor.count -= 1;
                if monitor.count == 0 {
                    monitor.owner = 0;
                }
                Some(monitor.count == 0)
            }
            _ => None,
        }
    }

    /// Nomor monitor kalau `thread` memegang objek ini.
    pub(super) fn owned(&mut self, heap: &mut Heap, object: ObjRef, thread: u32) -> Option<usize> {
        let word = heap.read_u32(object, LOCK_WORD);
        let held = match word >> 30 {
            0 => word != 0 && word % RECURSION == thread,
            1 => self.get((word & PAYLOAD) as usize).owner == thread,
            _ => false,
        };
        held.then(|| self.inflate(heap, object))
    }

    fn new_hash(&mut self) -> u32 {
        // Weyl: berbeda-beda selama 2^28 objek.
        self.seed = self.seed.wrapping_add(0x9e37_79b9);
        (self.seed & 0x0fff_ffff).max(1)
    }

    pub(super) fn identity_hash(&mut self, heap: &mut Heap, object: ObjRef) -> u32 {
        let word = heap.read_u32(object, LOCK_WORD);
        if word >> 30 == 2 {
            return word & PAYLOAD;
        }
        if word == 0 {
            let hash = self.new_hash();
            heap.write_u32(object, LOCK_WORD, HASH | hash);
            return hash;
        }
        let index = self.inflate(heap, object);
        if self.get(index).hash == 0 {
            self.get(index).hash = self.new_hash();
        }
        self.get(index).hash
    }

    /// Membuang monitor milik objek yang tidak terjangkau. Dipanggil sesudah mark.
    pub(crate) fn sweep(&mut self, heap: &Heap) {
        for (index, slot) in self.list.iter_mut().enumerate() {
            if slot
                .as_ref()
                .is_some_and(|monitor| !heap.is_marked(monitor.object))
            {
                *slot = None;
                self.free.push(index);
            }
        }
    }
}
