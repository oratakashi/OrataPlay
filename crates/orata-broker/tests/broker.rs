//! Tes integrasi. Program ini berperan sebagai penguji, sebagai broker, dan
//! sebagai aplikasi di dalam AppContainer.

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    windows::main();
}

#[cfg(windows)]
mod windows {
    use std::fs::{self, OpenOptions};
    use std::io::{self, PipeReader, PipeWriter, Read, Write};
    use std::os::windows::fs::OpenOptionsExt;
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command, Output, Stdio};
    use std::thread;
    use std::time::{Duration, Instant};

    use orata_broker::{Config, run};
    use orata_ipc::{AppRequest, BrokerEvent, Message, OpenMode, Peer, decode};
    use orata_sandbox::{DataRoot, PipeServer, Profile, connect_pipe, from_arg, from_value};

    const WAIT: Duration = Duration::from_secs(20);
    const IDLE: Duration = Duration::from_secs(3);
    const A: &str = "dev.orata.brokertest.a";
    const B: &str = "dev.orata.brokertest.b";

    pub fn main() {
        let args: Vec<String> = std::env::args().skip(1).collect();
        match args.first().map(String::as_str) {
            Some("--ipc") => app(&args[1], &args[2]),
            Some("broker") => broker(&args[1], &args[2], args[3..].to_vec()),
            _ => tests(),
        }
    }

    struct Fixture {
        root: PathBuf,
        pipe: String,
        data: DataRoot,
    }

    impl Fixture {
        fn new() -> Self {
            let id = std::process::id();
            let root = std::env::temp_dir().join(format!("orata-broker-{id}"));
            fs::create_dir(&root).unwrap();
            let data = DataRoot::create(root.join("data")).unwrap();
            for package in [A, B] {
                let dirs = data.app(&Profile::create(package).unwrap()).unwrap();
                fs::copy(std::env::current_exe().unwrap(), dirs.code.join("app.exe")).unwrap();
            }
            let pipe = format!(r"\\.\pipe\orata-broker-test-{id}");
            Self { root, pipe, data }
        }

        fn command(&self, args: &[&str]) -> Command {
            let mut command = Command::new(std::env::current_exe().unwrap());
            command
                .arg("broker")
                .arg(self.data_root())
                .arg(&self.pipe)
                .args(args);
            command
        }

        fn data_root(&self) -> PathBuf {
            self.root.join("data")
        }

        /// Instance utama, setelah pipe-nya siap menerima perintah.
        fn primary(&self) -> Primary {
            let mut primary = Primary(self.command(&[]).spawn().unwrap());
            wait_for("broker siap", || {
                assert!(primary.0.try_wait().unwrap().is_none(), "broker mati");
                connect_pipe(&self.pipe).ok()
            });
            primary
        }

        /// Pemanggilan kedua: meneruskan perintah lalu keluar.
        fn send(&self, args: &[&str]) -> Output {
            self.command(args).stderr(Stdio::piped()).output().unwrap()
        }

        fn ok(&self, args: &[&str]) {
            let output = self.send(args);
            let error = String::from_utf8_lossy(&output.stderr);
            assert!(output.status.success(), "{args:?}: {error}");
        }

        fn start(&self, package: &str) {
            let exe = self.folder(package, "code").join("app.exe");
            self.ok(&["start", package, exe.to_str().unwrap()]);
        }

        /// Diulang sampai aplikasinya selesai handshake.
        fn tell(&self, package: &str, text: &str) {
            wait_for("aplikasi siap", || {
                self.send(&["tell", package, text])
                    .status
                    .success()
                    .then_some(())
            });
        }

        fn folder(&self, package: &str, name: &str) -> PathBuf {
            self.data_root().join("apps").join(package).join(name)
        }

        /// Baris yang ditulis aplikasi ke `data` miliknya, begitu ada.
        fn report(&self, package: &str, name: &str) -> String {
            let path = self.folder(package, "data").join(name);
            wait_for(name, || {
                fs::read_to_string(&path)
                    .ok()
                    .filter(|text| text.ends_with('\n'))
            })
        }

        fn log(&self) -> String {
            fs::read_to_string(self.data_root().join("logs").join("broker.log")).unwrap_or_default()
        }

        fn logged(&self, event: &str, package: &str) -> usize {
            let wanted = format!("\"event\":\"{event}\",\"package\":\"{package}\"");
            self.log().matches(&wanted).count()
        }

        /// Aplikasi memegang `alive` tanpa berbagi, jadi bisa dibuka setelah ia mati.
        fn alive(&self, package: &str) -> bool {
            let path = self.folder(package, "data").join("alive");
            OpenOptions::new().read(true).open(path).is_err()
        }

        fn clear_reports(&self) {
            for package in [A, B] {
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
            let _ = Profile::delete(A);
            let _ = Profile::delete(B);
        }
    }

    /// Broker yang dimatikan saat dibuang, supaya tes gagal tidak meninggalkan proses.
    struct Primary(Child);

    impl Primary {
        fn exit(mut self) {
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

    fn wait_for<T>(what: &str, mut ready: impl FnMut() -> Option<T>) -> T {
        let deadline = Instant::now() + WAIT;
        loop {
            if let Some(value) = ready() {
                return value;
            }
            assert!(Instant::now() < deadline, "menunggu terlalu lama: {what}");
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn tests() {
        let fixture = Fixture::new();
        let run = |name: &str, test: &dyn Fn(&Fixture)| {
            fixture.clear_reports();
            test(&fixture);
            println!("test {name} ... ok");
        };
        run("second_instance_forwards_to_first", &forwarding);
        run("concurrent_starts_elect_one", &election);
        run("apps_exchange_messages", &messages);
        // Sebelum `crashes`, yang membuat A ditolak start selama semenit.
        run("apps_open_only_their_own_files", &files);
        run("crash_is_detected_and_limited", &crashes);
        run("app_cannot_open_broker_pipe", &pipe_closed_to_apps);
        run("killing_broker_kills_apps", &broker_death);
        run("broker_exits_when_idle", &idle_exit);
    }

    fn forwarding(fixture: &Fixture) {
        let _primary = fixture.primary();
        let output = fixture.send(&["tidak-ada", "x y"]);
        assert!(!output.status.success());
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(
            error.contains("perintah tidak dikenal: tidak-ada x y"),
            "{error}"
        );
        // Yang menjalankan perintah adalah instance pertama.
        assert!(fixture.log().contains("\"args\":\"tidak-ada x y\""));
        assert_eq!(fixture.log().matches("broker_start").count(), 1);
    }

    fn election(fixture: &Fixture) {
        let before = fixture.log().matches("broker_start").count();
        let brokers: Vec<_> = (0..8)
            .map(|_| Primary(fixture.command(&[]).spawn().unwrap()))
            .collect();
        // Selama ada instance utama, nama pipe-nya tidak bisa direbut. Balapannya
        // sendiri terlalu sempit untuk diandalkan sebagai tes.
        wait_for("pipe terbuka", || connect_pipe(&fixture.pipe).ok());
        let taken = PipeServer::new(&fixture.pipe, true).map(drop).unwrap_err();
        assert_eq!(taken.kind(), io::ErrorKind::PermissionDenied);
        brokers.into_iter().for_each(Primary::exit);
        let started = fixture.log().matches("broker_start").count() - before;
        assert_eq!(started, 1);
    }

    fn messages(fixture: &Fixture) {
        let _primary = fixture.primary();
        fixture.start(A);
        fixture.start(B);
        fixture.start(A);
        fixture.tell(A, &format!("send:{B}:halo"));
        assert_eq!(fixture.report(B, "inbox"), format!("{A} halo\n"));
        assert_eq!(fixture.report(A, "sent"), "ok\n");
        fixture.tell(B, &format!("send:{A}:balik"));
        assert_eq!(fixture.report(A, "inbox"), format!("{B} balik\n"));
        fs::remove_file(fixture.folder(A, "data").join("sent")).unwrap();
        fixture.tell(A, "send:dev.orata.brokertest.tidakjalan:halo");
        assert_eq!(
            fixture.report(A, "sent"),
            "permintaan ditolak: aplikasi tujuan tidak siap\n"
        );
        // Start kedua tidak membuat proses baru.
        assert_eq!(fixture.logged("app_start", A), 1);
    }

    fn files(fixture: &Fixture) {
        let _primary = fixture.primary();
        fixture.start(A);
        let data = fixture.folder(A, "data");
        let open = |mode: &str, path: &str| {
            let _ = fs::remove_file(data.join("opened-file"));
            fixture.tell(A, &format!("file:{mode}:{path}"));
            fixture.report(A, "opened-file")
        };
        let own = format!("/data/data/{A}/x.txt");
        // Handle hanya boleh melakukan yang diminta.
        assert_eq!(open("w", &own), "read=PermissionDenied write=ok\n");
        assert_eq!(fs::read_to_string(data.join("x.txt")).unwrap(), "+isi");
        assert_eq!(open("r", &own), "read=+isi write=PermissionDenied\n");
        assert_eq!(open("rw", &own), "read=+isi write=ok\n");
        assert_eq!(fs::read_to_string(data.join("x.txt")).unwrap(), "+isi+isi");

        fs::write(fixture.folder(B, "data").join("secret"), "milik B").unwrap();
        fs::write(fixture.data.state().join("secret"), "state").unwrap();
        let status = Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .args([&data.join("escape"), &fixture.data.state()])
            .stdout(Stdio::null())
            .status()
            .unwrap();
        assert!(status.success(), "mklink gagal");
        for path in [
            format!("/data/data/{B}/secret"),
            format!("/data/data/{A}/../../{B}/data/secret"),
            format!("/data/data/{A}/escape/secret"),
        ] {
            let outcome = open("r", &path);
            assert!(outcome.starts_with("permintaan ditolak: "), "{outcome}");
            // Path host tidak ikut terkirim.
            assert!(!outcome.contains("orata-broker-"), "{outcome}");
        }
        fixture.ok(&["stop", A]);
        wait_for("A berhenti", || (!fixture.alive(A)).then_some(()));
    }

    fn crashes(fixture: &Fixture) {
        let _primary = fixture.primary();
        fixture.start(B);
        fixture.tell(B, "ping");
        let exe = fixture.folder(A, "code").join("app.exe");
        let exe = exe.to_str().unwrap();
        for number in 1..=3 {
            fixture.start(A);
            fixture.tell(A, "crash");
            wait_for("crash tercatat", || {
                (fixture.logged("app_crash", A) == number).then_some(())
            });
        }
        let output = fixture.send(&["start", A, exe]);
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(error.contains("terlalu sering crash"), "{error}");
        // Broker dan aplikasi lain tetap jalan.
        assert!(fixture.alive(B));
        fixture.tell(B, "ping");
        // Dimatikan broker atau keluar sendiri bukan crash.
        fixture.ok(&["stop", B]);
        wait_for("B berhenti", || {
            (fixture.logged("app_exit", B) == 1).then_some(())
        });
        assert!(!fixture.alive(B));
        fixture.start(B);
        fixture.tell(B, "quit");
        wait_for("B keluar", || {
            (fixture.logged("app_exit", B) == 2).then_some(())
        });
        assert_eq!(fixture.logged("app_crash", B), 0);
    }

    fn pipe_closed_to_apps(fixture: &Fixture) {
        let _primary = fixture.primary();
        // Kontrol positif: di luar sandbox pipe itu bisa dibuka.
        // Diulang, karena instance berikutnya bisa belum dibuat.
        wait_for("pipe terbuka", || connect_pipe(&fixture.pipe).ok());
        fixture.start(A);
        fixture.tell(A, &format!("open:{}", fixture.pipe));
        assert_eq!(fixture.report(A, "opened"), "PermissionDenied\n");
    }

    fn broker_death(fixture: &Fixture) {
        let primary = fixture.primary();
        fixture.start(A);
        fixture.start(B);
        fixture.report(A, "ready");
        fixture.report(B, "ready");
        assert!(fixture.alive(A) && fixture.alive(B));
        drop(primary);
        wait_for("aplikasi ikut mati", || {
            (!fixture.alive(A) && !fixture.alive(B)).then_some(())
        });
    }

    fn idle_exit(fixture: &Fixture) {
        // Selama ada aplikasi, broker tidak keluar.
        let mut primary = fixture.primary();
        fixture.start(A);
        fixture.report(A, "ready");
        thread::sleep(IDLE + Duration::from_secs(1));
        assert!(
            primary.0.try_wait().unwrap().is_none(),
            "keluar saat ada aplikasi"
        );
        fixture.tell(A, "quit");
        primary.exit();
        assert!(fixture.log().contains("broker_idle_exit"));
        // Pemanggilan berikutnya menjadi instance utama yang baru.
        let starts = fixture.log().matches("broker_start").count();
        let started = Instant::now();
        fixture.ok(&[]);
        assert!(started.elapsed() >= IDLE);
        assert_eq!(fixture.log().matches("broker_start").count(), starts + 1);
    }

    // Peran broker.

    fn broker(root: &str, pipe: &str, args: Vec<String>) {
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

    // Peran aplikasi. Folder `data` ditemukan dari letak exe di `code`.

    fn app(input: &str, output: &str) {
        let exe = std::env::current_exe().unwrap();
        let data = exe.parent().unwrap().parent().unwrap().join("data");
        let _alive = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .share_mode(0)
            .open(data.join("alive"))
            .unwrap();
        // SAFETY: nilai dari broker, diwariskan ke proses ini dan dibuka sekali.
        let input = PipeReader::from(unsafe { from_arg(input) }.unwrap());
        // SAFETY: sama seperti di atas.
        let output = PipeWriter::from(unsafe { from_arg(output) }.unwrap());
        let (peer, messages) = Peer::connect(input, output, WAIT).unwrap();
        note(&data, "ready", "ok");
        for message in messages {
            let Message::Event(body) = message else {
                break;
            };
            let BrokerEvent::Message { from, data: text } = decode(&body).unwrap();
            let text = String::from_utf8(text).unwrap();
            if !from.is_empty() {
                note(&data, "inbox", &format!("{from} {text}"));
            } else if let Some(rest) = text.strip_prefix("send:") {
                let (to, text) = rest.split_once(':').unwrap();
                let request = AppRequest::Send {
                    to: to.to_owned(),
                    data: text.as_bytes().to_vec(),
                };
                // Di thread lain, supaya antrean masuk tetap terbaca.
                let (peer, data) = (peer.clone(), data.clone());
                thread::spawn(move || {
                    let outcome = match peer.request::<_, ()>(&request, WAIT) {
                        Ok(()) => "ok".to_owned(),
                        Err(error) => error.to_string(),
                    };
                    note(&data, "sent", &outcome);
                });
            } else if let Some(rest) = text.strip_prefix("file:") {
                let (mode, path) = rest.split_once(':').unwrap();
                let request = AppRequest::Open {
                    path: path.to_owned(),
                    mode: match mode {
                        "r" => OpenMode::Read,
                        "w" => OpenMode::Write,
                        _ => OpenMode::ReadWrite,
                    },
                };
                let (peer, data) = (peer.clone(), data.clone());
                thread::spawn(move || {
                    let outcome = match peer.request::<_, u64>(&request, WAIT) {
                        Ok(handle) => use_file(handle),
                        Err(error) => error.to_string(),
                    };
                    note(&data, "opened-file", &outcome);
                });
            } else if let Some(path) = text.strip_prefix("open:") {
                let outcome = match OpenOptions::new().read(true).write(true).open(path) {
                    Ok(_) => "ok".to_owned(),
                    Err(error) => format!("{:?}", error.kind()),
                };
                note(&data, "opened", &outcome);
            } else if text == "crash" {
                std::process::abort();
            } else if text == "quit" {
                break;
            }
        }
    }

    /// Mencoba membaca lalu menulis lewat handle dari broker.
    fn use_file(handle: u64) -> String {
        // SAFETY: nilai dari balasan broker, diduplikasi ke proses ini untuk kita.
        let mut file = fs::File::from(unsafe { from_value(handle) }.unwrap());
        let mut text = String::new();
        let read = match file.read_to_string(&mut text) {
            Ok(_) => text,
            Err(error) => format!("{:?}", error.kind()),
        };
        let write = match file.write_all(b"+isi") {
            Ok(()) => "ok".to_owned(),
            Err(error) => format!("{:?}", error.kind()),
        };
        format!("read={read} write={write}")
    }

    fn note(data: &Path, name: &str, line: &str) {
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(data.join(name))
            .unwrap();
        writeln!(file, "{line}").unwrap();
    }
}
