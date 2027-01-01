//! Pembantu bersama untuk tes linker.
#![allow(dead_code)] // Tidak semua tes memakai setiap pembantu.

use orata_dex::DexContainer;
use orata_dex_testkit::*;
use orata_vm::{ClassId, ErrorKind, Linker, LoaderId, Result};

pub mod link_everything;

pub const BOOTSTRAP: &[u8] = include_bytes!("../../../../java/bootstrap/bootstrap.dex");
pub const DISPATCH: &[u8] = include_bytes!("../fixtures/dispatch/dispatch.dex");
pub const FINAL: u32 = 0x10;

pub fn parse(data: &[u8]) -> DexContainer<'_> {
    DexContainer::parse(data).unwrap()
}

pub fn dex(classes: Vec<Class>) -> Vec<u8> {
    let mut dex = Dex::new(39);
    dex.classes = classes;
    build(&dex)
}

/// Kelas publik dengan superclass tertentu.
pub fn class(name: &str, superclass: &str) -> Class {
    let mut class = Class::new(name);
    class.superclass = Some(superclass.to_owned());
    class
}

pub fn interface(name: &str, extends: &[&str]) -> Class {
    let mut class = Class::new(name);
    class.access_flags = PUBLIC | INTERFACE | ABSTRACT;
    class.interfaces = extends.iter().map(|name| (*name).to_owned()).collect();
    class
}

pub fn implements(mut class: Class, interfaces: &[&str]) -> Class {
    class.interfaces = interfaces.iter().map(|name| (*name).to_owned()).collect();
    class
}

pub fn method(name: &str, access_flags: u32) -> Method {
    let has_code = access_flags & (ABSTRACT | NATIVE) == 0;
    // return-void
    let registers = u16::from(access_flags & STATIC == 0);
    let code = has_code.then(|| Code::new(registers, 0, |_| vec![0x000e]));
    Method::new(name, "()V", access_flags, code)
}

pub fn field(name: &str, ty: &str, access_flags: u32) -> Field {
    Field {
        name: name.to_owned(),
        ty: ty.to_owned(),
        access_flags,
        value: None,
    }
}

/// Linker dengan bootstrap dan satu loader aplikasi.
pub fn linker<'a>(app: &'a [u8]) -> (Linker<'a>, LoaderId) {
    let mut linker = Linker::new(&[parse(BOOTSTRAP)]).unwrap();
    let app = linker.add_loader(Linker::BOOT, &[parse(app)]).unwrap();
    (linker, app)
}

#[track_caller]
pub fn fails<T: std::fmt::Debug>(result: Result<T>, kind: ErrorKind) -> String {
    match result {
        Err(error) if error.kind == kind => error.message,
        other => panic!("seharusnya {kind:?}: {other:?}"),
    }
}

pub fn load(linker: &mut Linker<'_>, loader: LoaderId, name: &str) -> ClassId {
    linker
        .load_class(loader, name)
        .unwrap_or_else(|error| panic!("{name}: {error}"))
}
