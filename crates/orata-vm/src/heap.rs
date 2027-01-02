//! Allocator: halaman 32 KiB berisi objek satu kelas ukuran, atau satu objek besar yang
//! memakai beberapa halaman. Referensi adalah offset byte dari awal wilayah; 0 = null.

use crate::region::Region;

pub(crate) const PAGE: usize = 32 * 1024;
const SIZE_CLASSES: [usize; 19] = [
    16, 24, 32, 48, 64, 96, 128, 192, 256, 384, 512, 768, 1024, 1536, 2048, 3072, 4096, 5456, 8192,
];
const LARGEST_SMALL: usize = 8192;
/// Satu bit untuk tiap slot terkecil dalam satu halaman.
const WORDS: usize = PAGE / 16 / 64;
const POISON: u8 = 0xdb;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub(crate) struct ObjRef(pub u32);

impl ObjRef {
    pub(crate) const NULL: Self = Self(0);

    pub(crate) fn is_null(self) -> bool {
        self.0 == 0
    }
}

#[derive(Clone)]
struct Bits([u64; WORDS]);

impl Bits {
    fn get(&self, index: usize) -> bool {
        self.0[index / 64] & (1 << (index % 64)) != 0
    }

    fn set(&mut self, index: usize, value: bool) {
        let mask = 1 << (index % 64);
        if value {
            self.0[index / 64] |= mask;
        } else {
            self.0[index / 64] &= !mask;
        }
    }
}

enum Page {
    Free,
    Small {
        class: usize,
        used: usize,
        allocated: Box<Bits>,
        marked: Box<Bits>,
    },
    Large {
        pages: usize,
        size: usize,
        marked: bool,
    },
    /// Lanjutan objek besar.
    Tail,
}

pub(crate) struct Heap {
    region: Region,
    pages: Vec<Page>,
    /// Halaman yang masih punya slot kosong, per kelas ukuran.
    partial: [Vec<usize>; SIZE_CLASSES.len()],
    limit: usize,
    /// Byte yang ditempati objek, termasuk pembulatan.
    pub(crate) used: usize,
    pub(crate) objects: usize,
}

impl Heap {
    /// `limit` dibulatkan ke bawah ke kelipatan halaman. Harus di bawah 4 GiB.
    pub(crate) fn new(limit: usize) -> Option<Self> {
        let limit = limit / PAGE;
        // Halaman pertama tidak dipakai, supaya offset 0 tetap berarti null.
        let reserve = limit.checked_add(1)?.checked_mul(PAGE)?;
        if limit == 0 || u32::try_from(reserve).is_err() {
            return None;
        }
        Some(Self {
            region: Region::new(reserve)?,
            pages: Vec::new(),
            partial: Default::default(),
            limit,
            used: 0,
            objects: 0,
        })
    }

    pub(crate) fn committed(&self) -> usize {
        self.pages.len() * PAGE
    }

    fn page_start(page: usize) -> usize {
        (page + 1) * PAGE
    }

    /// Objek baru berisi nol, atau `None` kalau tidak muat.
    pub(crate) fn allocate(&mut self, size: usize) -> Option<ObjRef> {
        let (start, size) = if size <= LARGEST_SMALL {
            self.allocate_small(size)?
        } else {
            self.allocate_large(size)?
        };
        self.region.bytes_mut()[start..start + size].fill(0);
        self.used += size;
        self.objects += 1;
        // `new` menjamin seluruh wilayah muat dalam u32.
        u32::try_from(start).ok().map(ObjRef)
    }

    fn allocate_small(&mut self, size: usize) -> Option<(usize, usize)> {
        let class = SIZE_CLASSES.iter().position(|&slot| size <= slot)?;
        let slot_size = SIZE_CLASSES[class];
        let page = match self.partial[class].last() {
            Some(&page) => page,
            None => {
                let page = self.take_pages(1)?;
                self.pages[page] = Page::Small {
                    class,
                    used: 0,
                    allocated: Box::new(Bits([0; WORDS])),
                    marked: Box::new(Bits([0; WORDS])),
                };
                self.partial[class].push(page);
                page
            }
        };
        let Page::Small {
            used, allocated, ..
        } = &mut self.pages[page]
        else {
            return None;
        };
        let slots = PAGE / slot_size;
        let slot = (0..slots).find(|&slot| !allocated.get(slot))?;
        allocated.set(slot, true);
        *used += 1;
        if *used == slots {
            self.partial[class].pop();
        }
        Some((Self::page_start(page) + slot * slot_size, slot_size))
    }

    fn allocate_large(&mut self, size: usize) -> Option<(usize, usize)> {
        let pages = size.div_ceil(PAGE);
        let first = self.take_pages(pages)?;
        self.pages[first] = Page::Large {
            pages,
            size,
            marked: false,
        };
        for page in &mut self.pages[first + 1..first + pages] {
            *page = Page::Tail;
        }
        Some((Self::page_start(first), size))
    }

    /// Mencari halaman kosong berurutan, atau meng-commit tambahan di ujung.
    fn take_pages(&mut self, count: usize) -> Option<usize> {
        let mut run = 0;
        for (index, page) in self.pages.iter().enumerate() {
            run = if matches!(page, Page::Free) {
                run + 1
            } else {
                0
            };
            if run == count {
                return Some(index + 1 - count);
            }
        }
        let first = self.pages.len() - run;
        let end = first.checked_add(count)?;
        if end > self.limit || !self.region.commit(Self::page_start(end)) {
            return None;
        }
        self.pages.resize_with(end, || Page::Free);
        Some(first)
    }

    /// Halaman dan slot objek yang dimulai tepat di `object`.
    fn locate(&self, object: ObjRef) -> Option<(usize, usize)> {
        let offset = (object.0 as usize).checked_sub(PAGE)?;
        let (page, within) = (offset / PAGE, offset % PAGE);
        match self.pages.get(page)? {
            Page::Small {
                class, allocated, ..
            } => {
                let size = SIZE_CLASSES[*class];
                let slot = within / size;
                let valid = within % size == 0 && slot < PAGE / size && allocated.get(slot);
                valid.then_some((page, slot))
            }
            Page::Large { .. } => (within == 0).then_some((page, 0)),
            Page::Free | Page::Tail => None,
        }
    }

    /// `true` kalau ada objek hidup yang dimulai tepat di `object`.
    pub(crate) fn is_object(&self, object: ObjRef) -> bool {
        self.locate(object).is_some()
    }

    /// `true` kalau objek ini baru ditandai. Referensi yang bukan objek diabaikan.
    pub(crate) fn mark(&mut self, object: ObjRef) -> bool {
        let Some((page, slot)) = self.locate(object) else {
            return false;
        };
        match &mut self.pages[page] {
            Page::Small { marked, .. } => {
                let new = !marked.get(slot);
                marked.set(slot, true);
                new
            }
            Page::Large { marked, .. } => !std::mem::replace(marked, true),
            Page::Free | Page::Tail => false,
        }
    }

    pub(crate) fn is_marked(&self, object: ObjRef) -> bool {
        self.locate(object)
            .is_some_and(|(page, slot)| match &self.pages[page] {
                Page::Small { marked, .. } => marked.get(slot),
                Page::Large { marked, .. } => *marked,
                Page::Free | Page::Tail => false,
            })
    }

    /// Membebaskan objek yang tidak ditandai, lalu menghapus semua tanda. Dengan
    /// `poison`, memori bekas diisi pola supaya pemakaian sesudah bebas terlihat.
    pub(crate) fn sweep(&mut self, poison: bool) {
        for list in &mut self.partial {
            list.clear();
        }
        let bytes = self.region.bytes_mut();
        let mut freed_tails = 0;
        for (index, page) in self.pages.iter_mut().enumerate() {
            let start = Self::page_start(index);
            match page {
                Page::Small {
                    class,
                    used,
                    allocated,
                    marked,
                } => {
                    let size = SIZE_CLASSES[*class];
                    for slot in 0..PAGE / size {
                        if allocated.get(slot) && !marked.get(slot) {
                            allocated.set(slot, false);
                            *used -= 1;
                            self.used -= size;
                            self.objects -= 1;
                            if poison {
                                let at = start + slot * size;
                                bytes[at..at + size].fill(POISON);
                            }
                        }
                    }
                    **marked = Bits([0; WORDS]);
                    if *used == 0 {
                        *page = Page::Free;
                    } else if *used < PAGE / size {
                        self.partial[*class].push(index);
                    }
                }
                Page::Large {
                    pages,
                    size,
                    marked,
                } => {
                    if std::mem::take(marked) {
                        continue;
                    }
                    let length = *pages * PAGE;
                    self.used -= *size;
                    self.objects -= 1;
                    freed_tails = *pages - 1;
                    if poison {
                        bytes[start..start + length].fill(POISON);
                    }
                    *page = Page::Free;
                }
                Page::Tail if freed_tails > 0 => {
                    freed_tails -= 1;
                    *page = Page::Free;
                }
                Page::Free | Page::Tail => {}
            }
        }
    }

    pub(crate) fn read<const N: usize>(&self, object: ObjRef, offset: u32) -> [u8; N] {
        let at = object.0 as usize + offset as usize;
        let mut value = [0; N];
        value.copy_from_slice(&self.region.bytes()[at..at + N]);
        value
    }

    pub(crate) fn write<const N: usize>(&mut self, object: ObjRef, offset: u32, value: [u8; N]) {
        let at = object.0 as usize + offset as usize;
        self.region.bytes_mut()[at..at + N].copy_from_slice(&value);
    }

    pub(crate) fn read_u32(&self, object: ObjRef, offset: u32) -> u32 {
        u32::from_le_bytes(self.read(object, offset))
    }

    pub(crate) fn write_u32(&mut self, object: ObjRef, offset: u32, value: u32) {
        self.write(object, offset, value.to_le_bytes());
    }

    pub(crate) fn read_ref(&self, object: ObjRef, offset: u32) -> ObjRef {
        ObjRef(self.read_u32(object, offset))
    }
}
