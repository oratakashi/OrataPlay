//! Inventaris native method (P2-02): dideklarasikan di DEX, ada atau belum di VM.

use std::collections::BTreeSet;
use std::error::Error;
use std::ffi::OsString;
use std::io::Write;

use orata_dex::{DexContainer, access};

/// Baris yang ditulis `NativeRegistry::lookup` untuk native yang dicari tapi belum ada.
const MISSING: &str = "orata-vm: native method belum ada: ";

/// Keluaran TSV terurut supaya bisa di-diff: status di VM, dipanggil saat boot, signature.
/// Tanpa `log`, kolom boot berisi `?`.
pub fn run(log: Option<&OsString>, paths: &[OsString]) -> Result<(), Box<dyn Error>> {
    let text = match log {
        Some(path) => Some(std::fs::read_to_string(path)?),
        None => None,
    };
    let boot = text.as_deref().map(called);
    let mut declared = BTreeSet::new();
    for path in paths {
        let mut read = || -> Result<(), Box<dyn Error>> {
            let data = std::fs::read(path)?;
            for dex in DexContainer::parse(&data)?.dex_files() {
                for class in dex.class_defs() {
                    let data = dex.class_data(&class?)?;
                    for method in data.direct_methods.iter().chain(&data.virtual_methods) {
                        if method.access_flags & access::NATIVE != 0 {
                            declared.insert(dex.method_signature(method.method)?);
                        }
                    }
                }
            }
            Ok(())
        };
        read().map_err(|error| format!("{}: {error}", path.display()))?;
    }

    let present: BTreeSet<String> = orata_vm::builtin_natives().into_iter().collect();
    let mut out = std::io::stdout().lock();
    for name in &declared {
        let status = if present.contains(name) {
            "ada"
        } else {
            "belum"
        };
        let at_boot = match &boot {
            Some(boot) if boot.contains(name.as_str()) => "ya",
            Some(_) => "-",
            None => "?",
        };
        writeln!(out, "{status}\t{at_boot}\t{name}")?;
    }
    Ok(())
}

/// Nama yang muncul di log: baris "belum ada", atau baris `run --trace` (nama method saja,
/// menjorok sedalam stack).
fn called(log: &str) -> BTreeSet<&str> {
    log.lines()
        .map(|line| line.strip_prefix(MISSING).unwrap_or(line.trim_start()))
        .collect()
}
