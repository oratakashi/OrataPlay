//! Proses tepercaya (docs/adr/0010-broker.md). Satu instance per user: pemanggilan
//! berikutnya meneruskan argumennya lalu keluar.

#![cfg(windows)]
#![forbid(unsafe_code)]

mod apps;
mod files;
mod instance;
mod log;

use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{RecvTimeoutError, sync_channel};
use std::time::Duration;

use orata_sandbox::{DataRoot, user_sid};

pub use apps::Apps;

use apps::Event;
use instance::Instance;
use log::Log;

/// Log dirotasi setelah sebesar ini.
const LOG_SIZE: u64 = 1 << 20;

/// Tempat broker bekerja. Tes memakai nilai sendiri supaya tidak bertabrakan.
pub struct Config {
    pub root: PathBuf,
    pub pipe: String,
    /// Broker keluar setelah selama ini tanpa aplikasi dan tanpa perintah.
    pub idle: Duration,
}

impl Config {
    /// `%LOCALAPPDATA%\OrataPlay` dan satu pipe per pengguna.
    pub fn for_user() -> io::Result<Self> {
        let local = std::env::var_os("LOCALAPPDATA")
            .ok_or_else(|| io::Error::other("LOCALAPPDATA tidak ada"))?;
        Ok(Self {
            root: PathBuf::from(local).join("OrataPlay"),
            pipe: format!(r"\\.\pipe\OrataPlay-{}", user_sid()?),
            idle: Duration::from_secs(10),
        })
    }
}

/// Menjalankan `args` di instance utama. Kalau belum ada, proses ini menjadi
/// instance utama dan baru kembali setelah menganggur.
///
/// `handler` menjalankan satu perintah di instance utama. `Err` di dalam hasil
/// berarti perintah ditolak, dengan alasannya.
pub fn run(
    config: &Config,
    args: Vec<String>,
    mut handler: impl FnMut(&mut Apps, &[String]) -> Result<(), String>,
) -> io::Result<Result<(), String>> {
    let server = match instance::claim(&config.pipe, &args)? {
        Instance::Forwarded(result) => return Ok(result),
        Instance::Primary(server) => server,
    };
    let root = DataRoot::create(&config.root)?;
    let log = Log::new(config.root.join("logs"), LOG_SIZE);
    // Terbatas, supaya aplikasi yang membanjiri hanya menahan thread-nya sendiri.
    let (sender, events) = sync_channel(64);
    let mut apps = Apps::new(root, log, sender.clone());
    instance::serve(config.pipe.clone(), server, sender);
    apps.log()
        .write("broker_start", &[("pid", &std::process::id().to_string())]);

    let mut command = |apps: &mut Apps, args: &[String]| {
        let result = handler(apps, args);
        let outcome = result.as_ref().map_or_else(String::as_str, |()| "ok");
        apps.log()
            .write("command", &[("args", &args.join(" ")), ("result", outcome)]);
        result
    };
    let first = command(&mut apps, &args);
    loop {
        match events.recv_timeout(config.idle) {
            Ok(Event::Command { args, reply }) => {
                let _ = reply.send(command(&mut apps, &args));
            }
            Ok(Event::App {
                package,
                generation,
                event,
            }) => apps.handle(&package, generation, event),
            Err(RecvTimeoutError::Timeout) if !apps.is_empty() => {}
            Err(_) => break,
        }
    }
    apps.log().write("broker_idle_exit", &[]);
    Ok(first)
}
