//! Perintah `orata-vm run`: menjalankan `main` di atas core library mini.

use std::io::Write;
use std::path::{Path, PathBuf};

use orata_dex::DexContainer;
use orata_vm::{HeapConfig, Linker, RunError, Value, Vm, VmError};

/// Core library mini (P0-08). Hanya untuk tes, diganti `core-oj` di P2-03.
const BOOTSTRAP: &[u8] = include_bytes!("../../../java/bootstrap/bootstrap.dex");

pub struct Options {
    pub heap: usize,
    pub trace: bool,
    pub gc_stress: bool,
    /// DEX boot classpath, berurutan. Kosong berarti core library mini.
    pub boot: Vec<PathBuf>,
}

/// `Ok` berisi exit code program.
pub fn run(path: &Path, class: &str, options: &Options) -> Result<i32, String> {
    let data = std::fs::read(path).map_err(|error| error.to_string())?;
    let parse = |data| DexContainer::parse(data).map_err(|error| error.to_string());
    let boot_data = options
        .boot
        .iter()
        .map(|path| std::fs::read(path).map_err(|error| format!("{}: {error}", path.display())))
        .collect::<Result<Vec<_>, _>>()?;
    let boot = if boot_data.is_empty() {
        vec![parse(BOOTSTRAP)?]
    } else {
        boot_data
            .iter()
            .map(|data| parse(data))
            .collect::<Result<_, _>>()?
    };
    let app = parse(&data)?;
    let mut linker = Linker::new(&boot).map_err(|error| error.to_string())?;
    let loader = linker
        .add_loader(Linker::BOOT, &[app])
        .map_err(|error| error.to_string())?;
    let config = HeapConfig {
        limit: options.heap,
        stress: options.gc_stress,
    };
    let mut vm = Vm::new(linker, config).map_err(|error| error.to_string())?;
    vm.set_trace(options.trace);

    let descriptor = format!("L{};", class.replace('.', "/"));
    let main = vm
        .linker_mut()
        .load_class(loader, &descriptor)
        .map_err(|error| error.to_string())?;
    let outcome = vm.scope(|vm| {
        let strings = vm
            .linker_mut()
            .load_class(Linker::BOOT, "[Ljava/lang/String;")?;
        let arguments = vm.new_array(strings, 0)?;
        let arguments = [Value::Reference(arguments)];
        Ok::<_, VmError>(vm.run(main, "main", "([Ljava/lang/String;)V", &arguments))
    });
    let _ = std::io::stdout().flush();
    match outcome.map_err(|error| error.to_string())? {
        Ok(_) => Ok(0),
        Err(RunError::Exit(status)) => Ok(status),
        Err(error @ RunError::Uncaught(_)) => {
            eprintln!("{error}");
            Ok(1)
        }
        Err(error) => Err(error.to_string()),
    }
}
