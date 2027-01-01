//! Broker sungguhan untuk tes: proses tesnya sendiri dijalankan ulang sebagai
//! broker, dan salinannya di `code` sebagai aplikasi.

#![cfg(windows)]
// Tiap program tes hanya memakai sebagian.
#![allow(dead_code)]

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use orata_broker::{Config, run};
use orata_sandbox::{DataRoot, Profile, connect_pipe};

pub const WAIT: Duration = Duration::from_secs(20);
pub const IDLE: Duration = Duration::from_secs(3);

/// Akar data sementara dengan dua aplikasi, dibersihkan saat dibuang.
pub struct Fixture {
    pub root: PathBuf,
    pub pipe: String,
    pub data: DataRoot,
    packages: [&'static str; 2],
}

impl Fixture {
    pub fn new(name: &str, packages: [&'static str; 2]) -> Self {
        let id = std::process::id();
        let root = std::env::temp_dir().join(format!("orata-{name}-{id}"));
        fs::create_dir(&root).unwrap();
        let data = DataRoot::create(root.join("data")).unwrap();
        for package in packages {
            let dirs = data.app(&Profile::create(package).unwrap()).unwrap();
            fs::copy(std::env::current_exe().unwrap(), dirs.code.join("app.exe")).unwrap();
        }
        let pipe = format!(r"\\.\pipe\orata-{name}-test-{id}");
        Self {
            root,
            pipe,
            data,
            packages,
        }
    }

    pub fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .arg("broker")
            .arg(self.data_root())
            .arg(&self.pipe)
            .args(args);
        command
    }

    pub fn data_root(&self) -> PathBuf {
        self.root.join("data")
    }

    /// Instance utama, setelah pipe-nya siap menerima perintah.
    pub fn primary(&self) -> Primary {
        let mut primary = Primary(self.command(&[]).spawn().unwrap());
        wait_for("broker siap", || {
            assert!(primary.0.try_wait().unwrap().is_none(), "broker mati");
            connect_pipe(&self.pipe).ok()
        });
        primary
    }

    /// Pemanggilan kedua: meneruskan perintah lalu keluar.
    pub fn send(&self, args: &[&str]) -> Output {
        self.command(args).stderr(Stdio::piped()).output().unwrap()
    }

    pub fn ok(&self, args: &[&str]) {
        let output = self.send(args);
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{args:?}: {error}");
    }

    pub fn start(&self, package: &str) {
        let exe = self.folder(package, "code").join("app.exe");
        self.ok(&["start", package, exe.to_str().unwrap()]);
    }

    /// Diulang sampai aplikasinya selesai handshake.
    pub fn tell(&self, package: &str, text: &str) {
        wait_for("aplikasi siap", || {
            self.send(&["tell", package, text])
                .status
                .success()
                .then_some(())
        });
    }

    pub fn folder(&self, package: &str, name: &str) -> PathBuf {
        self.data_root().join("apps").join(package).join(name)
    }

    /// Baris yang ditulis aplikasi ke `data` miliknya, begitu ada.
    pub fn report(&self, package: &str, name: &str) -> String {
        let path = self.folder(package, "data").join(name);
        wait_for(name, || {
            fs::read_to_string(&path)
                .ok()
                .filter(|text| text.ends_with('\n'))
        })
    }

    pub fn log(&self) -> String {
        fs::read_to_string(self.data_root().join("logs").join("broker.log")).unwrap_or_default()
    }

    pub fn logged(&self, event: &str, package: &str) -> usize {
        let wanted = format!("\"event\":\"{event}\",\"package\":\"{package}\"");
        self.log().matches(&wanted).count()
    }

    /// Aplikasi memegang `alive` tanpa berbagi, jadi bisa dibuka setelah ia mati.
    pub fn alive(&self, package: &str) -> bool {
        let path = self.folder(package, "data").join("alive");
        OpenOptions::new().read(true).open(path).is_err()
    }

    pub fn clear_reports(&self) {
        for package in self.packages {
            let _ = fs::remove_dir_all(self.folder(package, "data"));
            let profile = Profile::create(package).unwrap();
            self.data.app(&profile).unwrap();
        }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        for _ in 0..100 {
            if fs::remove_dir_all(&self.root).is_ok() {
                break;
            }
            thread::sleep(Duration::from_millis(100));
        }
        for package in self.packages {
            let _ = Profile::delete(package);
        }
    }
}

/// Broker yang dimatikan saat dibuang, supaya tes gagal tidak meninggalkan proses.
pub struct Primary(pub Child);

impl Primary {
    pub fn exit(mut self) {
        wait_for("broker keluar", || self.0.try_wait().unwrap())
            .success()
            .then_some(())
            .expect("broker keluar dengan kode 0");
    }
}

impl Drop for Primary {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub fn wait_for<T>(what: &str, mut ready: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + WAIT;
    loop {
        if let Some(value) = ready() {
            return value;
        }
        assert!(Instant::now() < deadline, "menunggu terlalu lama: {what}");
        thread::sleep(Duration::from_millis(20));
    }
}

/// Peran broker.
pub fn broker(root: &str, pipe: &str, args: Vec<String>) {
    let config = Config {
        root: PathBuf::from(root),
        pipe: pipe.to_owned(),
        idle: IDLE,
    };
    let result = run(&config, args, |apps, args| {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        match args.as_slice() {
            [] => Ok(()),
            ["start", package, exe] => apps.start(package, Path::new(exe)),
            ["stop", package] => apps.stop(package),
            ["tell", package, text] => apps.send("", package, text.as_bytes().to_vec()),
            _ => Err(format!("perintah tidak dikenal: {}", args.join(" "))),
        }
    })
    .unwrap();
    if let Err(reason) = result {
        eprintln!("{reason}");
        std::process::exit(1);
    }
}

/// Menambah satu baris ke file di `data`.
pub fn note(data: &Path, name: &str, line: &str) {
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(data.join(name))
        .unwrap();
    writeln!(file, "{line}").unwrap();
}

/// Folder `data` milik aplikasi, ditemukan dari letak exe di `code`.
pub fn data_dir() -> io::Result<PathBuf> {
    let exe = std::env::current_exe()?;
    let app = exe.parent().and_then(Path::parent);
    Ok(app.ok_or(io::ErrorKind::NotFound)?.join("data"))
}
