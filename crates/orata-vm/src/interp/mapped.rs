//! File yang dipetakan ke "memori native": `FileChannel.map`, lalu `libcore.io.Memory`
//! (P2-07). Hanya baca.
//!
//! Alamatnya angka buatan. Halaman dibaca dari file saat pertama disentuh, jadi data ICU
//! dan font yang besar tidak disalin utuh ke memori.

use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

use super::Exec;
use super::thread::Cx;
use crate::heap::ObjRef;
use crate::vm::VmError;

const PAGE: u64 = 4096;
/// Jauh di atas "alamat" dari `VMRuntime.addressOf`, yang berupa nomor objek 32 bit.
const BASE: u64 = 1 << 40;
/// `allocationGranularity` yang dilaporkan ke `FileChannelImpl`.
const GRANULARITY: u64 = 65536;

#[derive(Default)]
pub(crate) struct Mappings {
    /// Alamat awal ke daerahnya.
    regions: BTreeMap<u64, Region>,
    next: u64,
}

struct Region {
    file: File,
    offset: u64,
    length: u64,
    pages: HashMap<u64, Box<[u8; PAGE as usize]>>,
}

impl Mappings {
    fn map(&mut self, file: File, offset: u64, length: u64) -> u64 {
        let address = BASE + self.next;
        // Satu celah di belakang tiap daerah, supaya lewat batas tidak masuk ke tetangga.
        self.next += (length / GRANULARITY + 2) * GRANULARITY;
        let region = Region {
            file,
            offset,
            length,
            pages: HashMap::new(),
        };
        self.regions.insert(address, region);
        address
    }

    fn unmap(&mut self, address: u64) {
        self.regions.remove(&address);
    }

    /// Mengisi `buffer` dari `address`. `None` kalau di luar daerah atau filenya gagal
    /// dibaca.
    fn read(&mut self, address: u64, buffer: &mut [u8]) -> Option<()> {
        let (&start, region) = self.regions.range_mut(..=address).next_back()?;
        let mut at = address - start;
        if at.checked_add(buffer.len() as u64)? > region.length {
            return None;
        }
        let mut done = 0;
        while done < buffer.len() {
            let index = at / PAGE;
            let within = (at % PAGE) as usize;
            let page = match region.pages.entry(index) {
                std::collections::hash_map::Entry::Occupied(page) => page.into_mut(),
                std::collections::hash_map::Entry::Vacant(free) => {
                    let mut page = Box::new([0; PAGE as usize]);
                    load(
                        &mut region.file,
                        region.offset + index * PAGE,
                        &mut page[..],
                    )?;
                    free.insert(page)
                }
            };
            let count = (PAGE as usize - within).min(buffer.len() - done);
            buffer[done..done + count].copy_from_slice(&page[within..within + count]);
            done += count;
            at += count as u64;
        }
        Some(())
    }
}

/// Membaca satu halaman tanpa menggeser posisi file, yang dipakai bersama descriptor-nya.
/// Bagian di luar akhir file tetap nol.
fn load(file: &mut File, offset: u64, page: &mut [u8]) -> Option<()> {
    let position = file.stream_position().ok()?;
    file.seek(SeekFrom::Start(offset)).ok()?;
    let mut done = 0;
    while done < page.len() {
        match file.read(&mut page[done..]).ok()? {
            0 => break,
            read => done += read,
        }
    }
    file.seek(SeekFrom::Start(position)).ok()?;
    Some(())
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Memory {
    /// `FileChannelImpl.initIDs`, yang mengembalikan `allocationGranularity`.
    Granularity,
    Map,
    Unmap,
    /// `FileDispatcherImpl.size0`.
    Size,
    /// `peek*` satu nilai selebar sekian byte.
    Peek(u8),
    /// `peek*Array` dengan elemen selebar sekian byte.
    PeekArray(u8),
}

macro_rules! natives {
    ($(($name:literal, $native:expr)),* $(,)?) => {
        &[$(($name, $native)),*]
    };
}

pub(super) const NATIVES: &[(&str, Memory)] = natives![
    (
        "Lsun/nio/ch/FileChannelImpl;.initIDs:()J",
        Memory::Granularity
    ),
    ("Lsun/nio/ch/FileChannelImpl;.map0:(IJJ)J", Memory::Map),
    ("Lsun/nio/ch/FileChannelImpl;.unmap0:(JJ)I", Memory::Unmap),
    (
        "Lsun/nio/ch/FileDispatcherImpl;.size0:(Ljava/io/FileDescriptor;)J",
        Memory::Size
    ),
    ("Llibcore/io/Memory;.peekByte:(J)B", Memory::Peek(1)),
    ("Llibcore/io/Memory;.peekShortNative:(J)S", Memory::Peek(2)),
    ("Llibcore/io/Memory;.peekIntNative:(J)I", Memory::Peek(4)),
    ("Llibcore/io/Memory;.peekLongNative:(J)J", Memory::Peek(8)),
    (
        "Llibcore/io/Memory;.peekByteArray:(J[BII)V",
        Memory::PeekArray(1)
    ),
    (
        "Llibcore/io/Memory;.peekCharArray:(J[CIIZ)V",
        Memory::PeekArray(2)
    ),
    (
        "Llibcore/io/Memory;.peekShortArray:(J[SIIZ)V",
        Memory::PeekArray(2)
    ),
    (
        "Llibcore/io/Memory;.peekIntArray:(J[IIIZ)V",
        Memory::PeekArray(4)
    ),
    (
        "Llibcore/io/Memory;.peekFloatArray:(J[FIIZ)V",
        Memory::PeekArray(4)
    ),
    (
        "Llibcore/io/Memory;.peekLongArray:(J[JIIZ)V",
        Memory::PeekArray(8)
    ),
    (
        "Llibcore/io/Memory;.peekDoubleArray:(J[DIIZ)V",
        Memory::PeekArray(8)
    ),
];

impl Cx<'_, '_, '_, '_> {
    pub(super) fn memory_native(
        &mut self,
        native: Memory,
        arguments: &[(u32, ObjRef)],
    ) -> Exec<(u64, ObjRef)> {
        let word = |at: usize| arguments.get(at).map_or(0, |a| a.0);
        let long = |at: usize| u64::from(word(at)) | u64::from(word(at + 1)) << 32;
        let object = |at: usize| arguments.get(at).map_or(ObjRef::NULL, |a| a.1);
        let number = |value: u64| Ok((value, ObjRef::NULL));
        match native {
            Memory::Granularity => number(GRANULARITY),
            // Instance: `this`, prot, posisi, panjang. `this.fd` yang dipetakan.
            Memory::Map => {
                let field = self.boot_field(
                    "Lsun/nio/ch/FileChannelImpl;",
                    "fd",
                    "Ljava/io/FileDescriptor;",
                )?;
                let descriptor = ObjRef(self.vm().read_raw(object(0), field, b'L') as u32);
                // `MAP_RO`.
                if word(1) != 0 {
                    return Err(self.throw("Ljava/lang/UnsupportedOperationException;", None));
                }
                let (offset, length) = (long(2), long(4));
                let file = self.duplicate(descriptor)?;
                number(self.vm().machine.mappings.map(file, offset, length))
            }
            Memory::Unmap => {
                self.vm().machine.mappings.unmap(long(0));
                number(0)
            }
            Memory::Size => {
                let file = self.duplicate(object(0))?;
                match file.metadata() {
                    Ok(found) => number(found.len()),
                    Err(_) => Err(self.throw("Ljava/io/IOException;", None)),
                }
            }
            Memory::Peek(size) => {
                let mut bytes = [0; 8];
                self.peek(long(0), &mut bytes[..usize::from(size)])?;
                let value = u64::from_le_bytes(bytes);
                // `byte` dan `short` di register diperluas tandanya.
                number(match size {
                    1 => value as u8 as i8 as u32 as u64,
                    2 => value as u16 as i16 as u32 as u64,
                    _ => value,
                })
            }
            Memory::PeekArray(size) => {
                let (array, offset, count) = (object(2), word(3) as i32, word(4) as i32);
                if array.is_null() {
                    return Err(self.raise(VmError::NullPointer));
                }
                let length = self.vm().array_length_of(array) as i64;
                if offset < 0 || count < 0 || i64::from(offset) + i64::from(count) > length {
                    return Err(self.throw("Ljava/lang/ArrayIndexOutOfBoundsException;", None));
                }
                let swap = size > 1 && word(5) != 0;
                let width = usize::from(size);
                let mut bytes = vec![0; count as usize * width];
                self.peek(long(0), &mut bytes)?;
                for (index, element) in (offset..).zip(bytes.chunks_exact_mut(width)) {
                    if swap {
                        element.reverse();
                    }
                    let mut value = [0; 8];
                    value[..width].copy_from_slice(element);
                    let slot = self.vm().element(array, index);
                    let (at, ty) = self.check(slot)?;
                    self.vm()
                        .write_raw(array, at, ty, u64::from_le_bytes(value));
                }
                number(0)
            }
        }
    }

    fn peek(&mut self, address: u64, buffer: &mut [u8]) -> Exec {
        match self.vm().machine.mappings.read(address, buffer) {
            Some(()) => Ok(()),
            // Di perangkat ini `SIGSEGV`.
            None => Err(self.throw(
                "Ljava/lang/IllegalStateException;",
                Some(format!("alamat memori tidak dipetakan: {address:#x}")),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs::File;

    use super::Mappings;

    #[test]
    fn reads_across_pages_and_stops_at_the_end() {
        let path = std::env::temp_dir().join(format!("orata-map-{}", std::process::id()));
        let content: Vec<u8> = (0..10_000u32).map(|i| i as u8).collect();
        std::fs::write(&path, &content).unwrap();
        let mut mappings = Mappings::default();
        let address = mappings.map(File::open(&path).unwrap(), 0, 10_000);

        let mut bytes = [0; 8];
        mappings.read(address + 4092, &mut bytes).unwrap();
        assert_eq!(bytes, content[4092..4100]);
        assert!(mappings.read(address + 9_996, &mut bytes).is_none());
        assert!(mappings.read(address - 1, &mut bytes).is_none());
        mappings.unmap(address);
        assert!(mappings.read(address, &mut bytes).is_none());
        std::fs::remove_file(path).unwrap();
    }
}
