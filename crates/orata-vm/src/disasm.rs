use std::error::Error;
use std::io::{BufWriter, ErrorKind, Write};
use std::path::Path;

use orata_dex::{CodeItem, DexContainer, DexFile, EncodedMethod};

pub fn run(path: &Path) -> Result<(), Box<dyn Error>> {
    let data = std::fs::read(path)?;
    let container = DexContainer::parse(&data)?;
    let mut out = BufWriter::new(std::io::stdout().lock());
    match write_container(&mut out, &container).and_then(|()| Ok(out.flush()?)) {
        // Pembaca seperti `head` boleh menutup pipe lebih dulu.
        Err(error) if is_closed_pipe(error.as_ref()) => Ok(()),
        result => result,
    }
}

fn is_closed_pipe(error: &(dyn Error + 'static)) -> bool {
    error
        .downcast_ref::<std::io::Error>()
        .is_some_and(|error| error.kind() == ErrorKind::BrokenPipe)
}

fn write_container(
    out: &mut impl Write,
    container: &DexContainer<'_>,
) -> Result<(), Box<dyn Error>> {
    for (position, dex) in container.dex_files().iter().enumerate() {
        writeln!(out, "# DEX {position}, versi {:03}", dex.header().version)?;
        for class in dex.class_defs() {
            let data = dex.class_data(&class?)?;
            for method in data.direct_methods.iter().chain(&data.virtual_methods) {
                if let Some(offset) = method.code_off {
                    write_method(out, dex, method, &dex.code(offset)?)?;
                }
            }
        }
    }
    Ok(())
}

fn write_method(
    out: &mut impl Write,
    dex: &DexFile<'_>,
    method: &EncodedMethod,
    code: &CodeItem<'_>,
) -> Result<(), Box<dyn Error>> {
    writeln!(out, "\n{}", dex.method_signature(method.method)?)?;
    writeln!(
        out,
        "  # registers={} ins={} outs={}",
        code.registers_size, code.ins_size, code.outs_size
    )?;
    if let Err(error) = dex.verify_code(code) {
        writeln!(out, "  # ditolak: {error}")?;
    }
    for (pc, item) in code.instructions.items() {
        match item {
            Ok(item) => writeln!(out, "  {pc:04x}: {}", dex.disassemble(pc, item))?,
            Err(error) => writeln!(out, "  # {error}")?,
        }
    }
    for item in &code.tries {
        write!(out, "  # try {:04x}..{:04x}:", item.start, item.end)?;
        if let Some(handler) = code.handlers.get(item.handler) {
            for (ty, address) in &handler.typed {
                write!(out, " {} -> {address:04x}", dex.type_descriptor(*ty)?)?;
            }
            if let Some(address) = handler.catch_all {
                write!(out, " * -> {address:04x}")?;
            }
        }
        writeln!(out)?;
    }
    Ok(())
}
