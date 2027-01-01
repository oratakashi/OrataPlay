//! CLI pengembangan untuk VM. Perintah `run` menyusul di P0-08.

mod disasm;

use std::ffi::OsString;
use std::process::ExitCode;

const USAGE: &str = "pemakaian:
  orata-vm disasm <file.dex>   tampilkan bytecode semua method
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
        (Some(command), _) if !matches!(command, "--version" | "disasm") => {
            eprintln!("orata-vm: perintah tidak dikenal: {command}\n{USAGE}");
            ExitCode::from(2)
        }
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}
