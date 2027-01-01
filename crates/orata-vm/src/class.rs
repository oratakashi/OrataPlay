use std::collections::HashMap;

use orata_dex::access;

/// Bit access flag yang belum ada di `orata_dex::access`.
pub(crate) mod flags {
    pub const PUBLIC: u32 = 0x1;
    pub const PROTECTED: u32 = 0x4;
    pub const FINAL: u32 = 0x10;
    pub const INTERFACE: u32 = 0x200;
}

macro_rules! ids {
    ($($(#[$doc:meta])* $name:ident),+) => {$(
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(pub(crate) u32);

        impl $name {
            pub fn index(self) -> usize {
                self.0 as usize
            }
        }
    )+};
}

ids! { ClassId, LoaderId, MethodRef, FieldRef }

/// Nama dan tipe anggota yang sudah dijadikan angka, sehingga bisa dibandingkan
/// antar DEX.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct SigId(pub(crate) u32);

#[derive(Debug)]
pub struct Class {
    /// Descriptor dalam MUTF-8, misalnya `Ljava/lang/Object;`.
    pub(crate) name: Box<[u8]>,
    pub loader: LoaderId,
    pub access_flags: u32,
    pub superclass: Option<ClassId>,
    /// Interface yang ditulis di deklarasi kelas.
    pub interfaces: Vec<ClassId>,
    /// Semua interface, langsung maupun tidak. Supertype selalu lebih dulu.
    pub all_interfaces: Vec<ClassId>,
    /// Tipe elemen, hanya untuk array.
    pub component: Option<ClassId>,
    pub is_primitive: bool,
    /// Nomor DEX dan `class_def` yang mendefinisikan kelas ini. `None` untuk array dan
    /// primitif.
    pub(crate) definition: Option<(u32, u32)>,
    pub fields: Vec<FieldRef>,
    pub methods: Vec<MethodRef>,
    pub(crate) declared_fields: HashMap<SigId, FieldRef>,
    pub(crate) declared_methods: HashMap<SigId, MethodRef>,
    /// Akhir field instance terakhir, dalam byte dari awal objek.
    pub instance_size: u32,
    /// Offset field instance yang berisi referensi, termasuk warisan.
    pub reference_offsets: Vec<u32>,
    /// Ukuran dan offset referensi dihitung dari awal area static kelas ini.
    pub static_size: u32,
    pub static_reference_offsets: Vec<u32>,
    pub vtable: Vec<Slot>,
    /// Untuk tiap interface: posisi di vtable bagi setiap method interface itu.
    pub(crate) itables: HashMap<ClassId, Vec<u32>>,
}

impl Class {
    pub fn is_interface(&self) -> bool {
        self.access_flags & flags::INTERFACE != 0
    }

    pub fn is_public(&self) -> bool {
        self.access_flags & flags::PUBLIC != 0
    }

    pub fn is_abstract(&self) -> bool {
        self.access_flags & access::ABSTRACT != 0
    }

    /// Nama paket dalam bentuk descriptor, kosong untuk paket default.
    pub(crate) fn package(&self) -> &[u8] {
        let end = self.name.iter().rposition(|byte| *byte == b'/');
        self.name.get(..end.unwrap_or(0)).unwrap_or_default()
    }
}

#[derive(Debug)]
pub struct Method {
    pub class: ClassId,
    pub(crate) sig: SigId,
    pub access_flags: u32,
    /// Nomor DEX dan offset `code_item`. `None` untuk abstract dan native.
    pub(crate) code: Option<(u32, u32)>,
    /// Posisi di vtable kelas pemilik. `None` untuk method static dan direct.
    pub vtable_index: Option<u32>,
}

impl Method {
    /// Nomor DEX dan offset `code_item`, untuk interpreter.
    pub fn code(&self) -> Option<(u32, u32)> {
        self.code
    }

    pub fn is_static(&self) -> bool {
        self.access_flags & access::STATIC != 0
    }

    pub fn is_abstract(&self) -> bool {
        self.access_flags & access::ABSTRACT != 0
    }

    pub fn is_native(&self) -> bool {
        self.access_flags & access::NATIVE != 0
    }

    pub fn is_private(&self) -> bool {
        self.access_flags & access::PRIVATE != 0
    }

    pub fn is_public(&self) -> bool {
        self.access_flags & flags::PUBLIC != 0
    }
}

#[derive(Debug)]
pub struct Field {
    pub class: ClassId,
    pub(crate) sig: SigId,
    pub access_flags: u32,
    /// Untuk field instance dari awal objek, untuk static dari awal area static.
    pub offset: u32,
}

impl Field {
    pub fn is_static(&self) -> bool {
        self.access_flags & access::STATIC != 0
    }
}

/// Apa yang dijalankan sebuah posisi vtable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Method(MethodRef),
    /// Tidak ada implementasi: memanggilnya melempar `AbstractMethodError`.
    Abstract(MethodRef),
    /// Dua default method bersaing: `IncompatibleClassChangeError`.
    Conflict(MethodRef),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slot {
    pub(crate) sig: SigId,
    pub target: Target,
}

impl Slot {
    /// Method yang menjadi asal posisi ini, ada implementasinya atau tidak.
    pub fn method(&self) -> MethodRef {
        match self.target {
            Target::Method(method) | Target::Abstract(method) | Target::Conflict(method) => method,
        }
    }
}
