//! Pembuat file DEX kecil untuk tes.
//!
//! Sengaja tidak bergantung pada `orata-dex`, supaya kesalahan pemahaman format di
//! parser tidak ikut tersalin ke sini. Input yang salah menyebabkan panic.

#![forbid(unsafe_code)]

mod writer;

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

pub use writer::{build, build_container, fix_checksum};

pub const PUBLIC: u32 = 0x1;
pub const PRIVATE: u32 = 0x2;
pub const STATIC: u32 = 0x8;
pub const NATIVE: u32 = 0x100;
pub const INTERFACE: u32 = 0x200;
pub const ABSTRACT: u32 = 0x400;
pub const CONSTRUCTOR: u32 = 0x1_0000;

/// Prototipe dari descriptor seperti `(ILjava/lang/String;)V`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proto {
    pub(crate) parameters: Vec<String>,
    pub(crate) return_type: String,
}

impl Proto {
    pub fn parse(descriptor: &str) -> Self {
        let (mut rest, return_type) = descriptor
            .strip_prefix('(')
            .and_then(|rest| rest.split_once(')'))
            .expect("descriptor method");
        let mut parameters = Vec::new();
        while !rest.is_empty() {
            let element = rest.find(|c| c != '[').expect("tipe elemen");
            let len = match rest.as_bytes()[element] {
                b'L' => rest.find(';').expect("penutup kelas") + 1,
                _ => element + 1,
            };
            parameters.push(rest[..len].to_owned());
            rest = &rest[len..];
        }
        Self {
            parameters,
            return_type: return_type.to_owned(),
        }
    }

    fn shorty(&self) -> String {
        std::iter::once(&self.return_type)
            .chain(&self.parameters)
            .map(|ty| match ty.as_bytes()[0] {
                b'[' => 'L',
                byte => char::from(byte),
            })
            .collect()
    }

    fn words(&self) -> u16 {
        self.parameters
            .iter()
            .map(|ty| {
                if matches!(ty.as_str(), "J" | "D") {
                    2
                } else {
                    1
                }
            })
            .sum()
    }
}

#[derive(Debug, Clone)]
pub enum Value {
    Byte(i8),
    Short(i16),
    Char(u16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    Boolean(bool),
    Null,
    String(String),
    Type(String),
    MethodType(String),
    /// Urutan di `Dex::method_handles`.
    MethodHandle(u32),
    Array(Vec<Value>),
    Annotation(Annotation),
}

#[derive(Debug, Clone)]
pub struct Annotation {
    pub visibility: u8,
    pub ty: String,
    /// Diurutkan otomatis menurut nama.
    pub elements: Vec<(String, Value)>,
}

pub struct Field {
    pub name: String,
    pub ty: String,
    pub access_flags: u32,
    /// Nilai awal, hanya untuk static field.
    pub value: Option<Value>,
}

/// `(mulai, akhir, [(tipe, alamat)], catch_all)`.
pub type Try = (u32, u32, Vec<(String, u32)>, Option<u32>);

/// Menghasilkan instruksi. Dipanggil dua kali: pertama untuk mengumpulkan rujukan,
/// kedua dengan index yang sebenarnya.
pub type Emit = Rc<dyn Fn(&Ids) -> Vec<u16>>;

pub struct Code {
    pub registers: u16,
    pub outs: u16,
    pub emit: Emit,
    pub tries: Vec<Try>,
    /// Pasangan `(alamat, baris)` yang terurut.
    pub lines: Vec<(u32, u32)>,
}

impl Code {
    pub fn new(registers: u16, outs: u16, emit: impl Fn(&Ids) -> Vec<u16> + 'static) -> Self {
        Self {
            registers,
            outs,
            emit: Rc::new(emit),
            tries: Vec::new(),
            lines: Vec::new(),
        }
    }
}

pub struct Method {
    pub name: String,
    pub descriptor: String,
    pub access_flags: u32,
    pub code: Option<Code>,
    pub annotations: Vec<Annotation>,
    pub parameter_annotations: Vec<Vec<Annotation>>,
}

impl Method {
    pub fn new(name: &str, descriptor: &str, access_flags: u32, code: Option<Code>) -> Self {
        Self {
            name: name.to_owned(),
            descriptor: descriptor.to_owned(),
            access_flags,
            code,
            annotations: Vec::new(),
            parameter_annotations: Vec::new(),
        }
    }
}

pub struct Class {
    pub name: String,
    pub access_flags: u32,
    pub superclass: Option<String>,
    pub interfaces: Vec<String>,
    pub source_file: Option<String>,
    pub fields: Vec<Field>,
    pub methods: Vec<Method>,
    pub annotations: Vec<Annotation>,
}

impl Class {
    /// Kelas publik yang mewarisi `java.lang.Object`.
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            access_flags: PUBLIC,
            superclass: Some("Ljava/lang/Object;".to_owned()),
            interfaces: Vec::new(),
            source_file: None,
            fields: Vec::new(),
            methods: Vec::new(),
            annotations: Vec::new(),
        }
    }
}

/// `(kelas, nama, tipe atau descriptor)`.
pub type Member = (String, String, String);

pub struct CallSite {
    /// Urutan di `Dex::method_handles`.
    pub bootstrap: u32,
    pub name: String,
    pub method_type: String,
    pub arguments: Vec<Value>,
}

/// Isi satu file DEX. Semua tabel index dibuat dan diurutkan otomatis.
pub struct Dex {
    pub version: u16,
    pub classes: Vec<Class>,
    /// Jenis handle (0 sampai 8) dan anggota yang dituju.
    pub method_handles: Vec<(u16, Member)>,
    pub call_sites: Vec<CallSite>,
}

impl Dex {
    pub fn new(version: u16) -> Self {
        Self {
            version,
            classes: Vec::new(),
            method_handles: Vec::new(),
            call_sites: Vec::new(),
        }
    }
}

/// Teks yang diurutkan per code unit UTF-16, sesuai tabel string DEX.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Text(Vec<u16>);

impl Text {
    fn new(text: &str) -> Self {
        Self(text.encode_utf16().collect())
    }
}

#[derive(Default)]
struct Names {
    strings: BTreeSet<Text>,
    types: BTreeSet<Text>,
    /// Tipe kembali lalu parameter, sesuai urutan tabel.
    protos: BTreeSet<(Text, Vec<Text>)>,
    /// Kelas, nama, tipe.
    fields: BTreeSet<(Text, Text, Text)>,
    methods: BTreeSet<(Text, Text, (Text, Vec<Text>))>,
}

/// Penerjemah nama ke index. Nama baru dicatat selama tahap pengumpulan.
pub struct Ids {
    collecting: bool,
    names: RefCell<Names>,
}

impl Ids {
    fn collecting() -> Self {
        Self {
            collecting: true,
            names: RefCell::default(),
        }
    }

    fn index<T: Ord>(&self, pick: impl FnOnce(&mut Names) -> &mut BTreeSet<T>, key: T) -> u32 {
        let mut names = self.names.borrow_mut();
        let set = pick(&mut names);
        if self.collecting {
            set.insert(key);
            return 0;
        }
        assert!(set.contains(&key), "rujukan baru setelah pengumpulan");
        u32::try_from(set.range(..key).count()).unwrap()
    }

    pub fn string(&self, text: &str) -> u32 {
        self.index(|names| &mut names.strings, Text::new(text))
    }

    pub fn ty(&self, descriptor: &str) -> u32 {
        self.string(descriptor);
        self.index(|names| &mut names.types, Text::new(descriptor))
    }

    fn proto_key(proto: &Proto) -> (Text, Vec<Text>) {
        let parameters = proto.parameters.iter().map(|ty| Text::new(ty)).collect();
        (Text::new(&proto.return_type), parameters)
    }

    pub fn proto(&self, descriptor: &str) -> u32 {
        let proto = Proto::parse(descriptor);
        self.string(&proto.shorty());
        self.ty(&proto.return_type);
        for parameter in &proto.parameters {
            self.ty(parameter);
        }
        self.index(|names| &mut names.protos, Self::proto_key(&proto))
    }

    pub fn field(&self, class: &str, name: &str, ty: &str) -> u32 {
        self.ty(class);
        self.ty(ty);
        self.string(name);
        let key = (Text::new(class), Text::new(name), Text::new(ty));
        self.index(|names| &mut names.fields, key)
    }

    pub fn method(&self, class: &str, name: &str, descriptor: &str) -> u32 {
        self.ty(class);
        self.proto(descriptor);
        self.string(name);
        let proto = Self::proto_key(&Proto::parse(descriptor));
        let key = (Text::new(class), Text::new(name), proto);
        self.index(|names| &mut names.methods, key)
    }
}
