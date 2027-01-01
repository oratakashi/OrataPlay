//! CLI pengembangan untuk VM. Perintah `disasm` menyusul di P0-03 dan `run` di P0-08.

use std::process::ExitCode;

fn main() -> ExitCode {
    match std::env::args().nth(1).as_deref() {
        Some("--version") => {
            println!("orata-vm {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Some(command) => {
            eprintln!("orata-vm: perintah tidak dikenal: {command}");
            ExitCode::from(2)
        }
        None => {
            eprintln!("pemakaian: orata-vm --version");
            ExitCode::from(2)
        }
    }
}
