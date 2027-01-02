//! CLI pengembangan untuk VM.

mod disasm;
mod natives;

use std::ffi::OsString;
use std::process::ExitCode;

const USAGE: &str = "pemakaian:
  orata-vm run [--heap-mb N] [--gc-stress] [--trace] --boot <dex|folder>... [--data <folder>] [--system <folder>] [--apk <file>] <file.dex> <Class>
                               jalankan main; --gc-stress: GC di setiap alokasi
                               tanpa --boot dipakai ORATA_BOOT
  orata-vm disasm <file.dex>   tampilkan bytecode semua method
  orata-vm natives [--log <log>] <file.dex>...
                               inventaris native method (TSV)
  orata-vm --version";

fn main() -> ExitCode {
    let arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    let mut arguments = arguments.iter();
    let command = arguments.next().and_then(|command| command.to_str());
    match (command, arguments.as_slice()) {
        (Some("--version"), []) => {
            println!("orata-vm {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        (Some("disasm"), [path]) => match disasm::run(path.as_ref()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("orata-vm: {}: {error}", path.display());
                ExitCode::FAILURE
            }
        },
        (Some("natives"), rest) => {
            let (log, paths) = match rest {
                [flag, log, paths @ ..] if *flag == "--log" => (Some(log), paths),
                paths => (None, paths),
            };
            if paths.is_empty() {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
            match natives::run(log, paths) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("orata-vm: {error}");
                    ExitCode::FAILURE
                }
            }
        }
        (Some("run"), rest) => match run_command(rest) {
            // Bukan `ExitCode`, yang hanya menampung satu byte.
            Some(Ok(status)) => std::process::exit(status),
            Some(Err(error)) => {
                eprintln!("orata-vm: {error}");
                ExitCode::FAILURE
            }
            None => {
                eprintln!("{USAGE}");
                ExitCode::from(2)
            }
        },
        (Some(command), _) if !matches!(command, "--version" | "disasm" | "natives" | "run") => {
            eprintln!("orata-vm: perintah tidak dikenal: {command}\n{USAGE}");
            ExitCode::from(2)
        }
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

/// `None` berarti argumennya salah.
fn run_command(mut arguments: &[OsString]) -> Option<Result<i32, String>> {
    let mut options = orata_vm::Options {
        present: None,
        input: None,
        heap: orata_vm::HeapConfig::default().limit,
        trace: false,
        gc_stress: false,
        boot: Vec::new(),
        data: None,
        system: None,
        apk: None,
        activity: None,
        host: None,
        clipboard: None,
    };
    loop {
        match arguments {
            [flag, rest @ ..] if flag == "--trace" => {
                options.trace = true;
                arguments = rest;
            }
            [flag, rest @ ..] if flag == "--gc-stress" => {
                options.gc_stress = true;
                arguments = rest;
            }
            [flag, value, rest @ ..] if flag == "--boot" => {
                options.boot.push(value.into());
                arguments = rest;
            }
            [flag, value, rest @ ..] if flag == "--data" => {
                options.data = Some(value.into());
                arguments = rest;
            }
            [flag, value, rest @ ..] if flag == "--system" => {
                options.system = Some(value.into());
                arguments = rest;
            }
            [flag, value, rest @ ..] if flag == "--apk" => {
                options.apk = Some(value.into());
                arguments = rest;
            }
            [flag, value, rest @ ..] if flag == "--heap-mb" => {
                let megabytes: usize = value.to_str()?.parse().ok()?;
                options.heap = megabytes.checked_mul(1 << 20)?;
                arguments = rest;
            }
            [path, class] => {
                if options.boot.is_empty() {
                    options
                        .boot
                        .extend(std::env::var_os("ORATA_BOOT").map(Into::into));
                }
                if options.system.is_none() {
                    options.system = std::env::var_os("ORATA_SYSTEM").map(Into::into);
                }
                return Some(orata_vm::run(Some(path.as_ref()), class.to_str()?, options));
            }
            _ => return None,
        }
    }
}
