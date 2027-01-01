//! `orata-broker.exe`: proses latar belakang tanpa console.

#![cfg_attr(windows, windows_subsystem = "windows")]
#![forbid(unsafe_code)]

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    match start() {
        Ok(Ok(())) => std::process::ExitCode::SUCCESS,
        Ok(Err(reason)) => {
            eprintln!("orata-broker: {reason}");
            std::process::ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("orata-broker: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(windows)]
fn start() -> std::io::Result<Result<(), String>> {
    let args: Result<Vec<String>, _> = std::env::args_os()
        .skip(1)
        .map(std::ffi::OsString::into_string)
        .collect();
    let args = args.map_err(|_| std::io::Error::other("argumen bukan Unicode"))?;
    let config = orata_broker::Config::for_user()?;
    // Belum ada perintah: install dan launch menyusul di Fase 3.
    orata_broker::run(&config, args, |_, args| match args {
        [] => Ok(()),
        _ => Err(format!("perintah belum didukung: {}", args.join(" "))),
    })
}

#[cfg(not(windows))]
fn main() {}
