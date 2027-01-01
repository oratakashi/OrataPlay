use std::collections::{BTreeSet, HashMap};

use crate::class::MethodRef;
use crate::error::{ErrorKind, LinkError, Result};
use crate::linker::Linker;

/// Implementasi native method, dicari berdasarkan nama lengkap seperti
/// `Ljava/lang/Object;.hashCode:()I`.
pub struct NativeRegistry<F> {
    functions: HashMap<String, F>,
    missing: BTreeSet<String>,
}

impl<F> Default for NativeRegistry<F> {
    fn default() -> Self {
        Self {
            functions: HashMap::new(),
            missing: BTreeSet::new(),
        }
    }
}

impl<F> NativeRegistry<F> {
    pub fn register(&mut self, name: impl Into<String>, function: F) {
        self.functions.insert(name.into(), function);
    }

    /// Nama lengkap semua yang terdaftar.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.functions.keys().map(String::as_str)
    }

    /// Method yang belum ada dicatat di log, lalu menjadi `UnsatisfiedLinkError`.
    pub fn lookup(&mut self, linker: &Linker<'_>, method: MethodRef) -> Result<&F> {
        let name = linker.method_name(method);
        if let Some(function) = self.functions.get(&name) {
            return Ok(function);
        }
        if self.missing.insert(name.clone()) {
            eprintln!("orata-vm: native method belum ada: {name}");
        }
        Err(LinkError::new(ErrorKind::UnsatisfiedLink, name))
    }

    /// Semua yang pernah dicari tetapi belum ada, untuk laporan.
    pub fn missing(&self) -> impl Iterator<Item = &str> {
        self.missing.iter().map(String::as_str)
    }
}
