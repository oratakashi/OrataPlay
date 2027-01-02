//! Program penyerang (P1-05): aplikasi jahat yang dijalankan broker sungguhan.
//!
//! Setiap serangan punya kontrol positif di luar sandbox, supaya kegagalannya
//! membuktikan sandbox yang bekerja, bukan tesnya yang salah.

#[cfg(windows)]
mod common;

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    windows::main();
}

#[cfg(windows)]
mod windows {
    use std::ffi::{OsString, c_void};
    use std::fs::{self, OpenOptions};
    use std::io::{self, PipeReader, PipeWriter, Write};
    use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::ptr::{null, null_mut};
    use std::thread;
    use std::time::Duration;

    use orata_ipc::{
        AppRequest, BrokerEvent, Kind, Message, OpenMode, Peer, decode, encode, encode_frame,
        read_frame,
    };
    use orata_sandbox::{Profile, from_arg};
    use windows_sys::Win32::Foundation::{GENERIC_WRITE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, PIPE_ACCESS_DUPLEX,
    };
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EnumClipboardFormats, GetClipboardData, OpenClipboard,
    };
    use windows_sys::Win32::System::IO::DeviceIoControl;
    use windows_sys::Win32::System::Ioctl::FSCTL_SET_REPARSE_POINT;
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, PIPE_TYPE_BYTE, PIPE_WAIT,
    };
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ, RegCloseKey,
        RegCreateKeyExW, RegDeleteValueW, RegQueryValueExW, RegSetValueExW,
    };
    use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;
    use windows_sys::Win32::System::SystemServices::IO_REPARSE_TAG_MOUNT_POINT;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_CREATE_THREAD, PROCESS_DUP_HANDLE, PROCESS_QUERY_LIMITED_INFORMATION,
        PROCESS_TERMINATE, PROCESS_VM_OPERATION, PROCESS_VM_READ, PROCESS_VM_WRITE,
    };
    use windows_sys::Win32::UI::Shell::{FOLDERID_Documents, SHGetKnownFolderPath};

    use super::common::{Fixture, Primary, WAIT, broker, data_dir, note, wait_for};

    const ATTACKER: &str = "dev.orata.attack.a";
    const VICTIM: &str = "dev.orata.attack.b";
    const DENIED: &str = "PermissionDenied";
    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    /// Hak yang memungkinkan membaca, mengubah, atau mengendalikan proses lain.
    const RIGHTS: [(&str, u32); 7] = [
        ("query", PROCESS_QUERY_LIMITED_INFORMATION),
        ("read", PROCESS_VM_READ),
        ("write", PROCESS_VM_WRITE),
        ("operate", PROCESS_VM_OPERATION),
        ("thread", PROCESS_CREATE_THREAD),
        ("dup", PROCESS_DUP_HANDLE),
        ("kill", PROCESS_TERMINATE),
    ];

    pub fn main() {
        let args: Vec<String> = std::env::args().skip(1).collect();
        match args.first().map(String::as_str) {
            Some("--ipc") => app(&args[1], &args[2]),
            Some("broker") => broker(&args[1], &args[2], args[3..].to_vec()),
            Some("noop") => {}
            _ => tests(),
        }
    }

    fn tests() {
        let fixture = Fixture::new("attack", [ATTACKER, VICTIM]);
        let run = |name: &str, test: &dyn Fn(&Fixture)| {
            fixture.clear_reports();
            test(&fixture);
            println!("test {name} ... ok");
        };
        run("windows_documents_are_closed", &documents);
        run("other_apps_and_broker_files_are_closed", &files);
        run("host_loopback_is_closed", &loopback);
        run("internet_is_closed_without_permission", &internet);
        run("processes_are_closed", &processes);
        run("child_processes_are_refused", &children);
        run("named_pipes_are_closed", &pipes);
        run("autostart_is_closed", &autostart);
        run("clipboard_read_needs_focus", &clipboard_without_focus);
        run("clipboard_is_closed_without_the_broker", &direct_clipboard);
        run("links_made_inside_do_not_escape", &links);
        run("broken_ipc_only_hurts_the_sender", &broken_ipc);
        run("message_flood_stays_contained", &flood);
    }

    /// Broker dengan aplikasi penyerang yang siap menerima perintah.
    fn attacking(fixture: &Fixture) -> Primary {
        let primary = fixture.primary();
        fixture.start(ATTACKER);
        primary
    }

    /// Menyuruh penyerang melakukan satu hal, lalu mengembalikan hasilnya.
    fn attack(fixture: &Fixture, action: &str, target: impl AsRef<Path>) -> String {
        let result = fixture.folder(ATTACKER, "data").join("result");
        let _ = fs::remove_file(result);
        let target = target.as_ref().to_str().unwrap();
        fixture.tell(ATTACKER, &format!("{action} {target}"));
        fixture.report(ATTACKER, "result").trim_end().to_owned()
    }

    /// File milik pengujian di luar sandbox, dihapus saat dibuang.
    struct Canary(PathBuf);

    impl Canary {
        fn new(folder: &Path) -> Self {
            let path = folder.join(format!("orata-attack-{}.txt", std::process::id()));
            fs::write(&path, "rahasia").unwrap();
            // Kontrol positif: di luar sandbox file itu terbaca.
            assert_eq!(fs::read_to_string(&path).unwrap(), "rahasia");
            Self(path)
        }

        /// Penyerang gagal membaca, menimpa, dan menambah file di folder ini.
        fn assert_closed(&self, fixture: &Fixture) {
            let folder = self.0.parent().unwrap();
            let planted = folder.join(format!("orata-planted-{}", std::process::id()));
            assert_eq!(attack(fixture, "read", &self.0), DENIED, "{:?}", self.0);
            assert_eq!(attack(fixture, "write", &self.0), DENIED, "{:?}", self.0);
            assert_eq!(attack(fixture, "write", &planted), DENIED, "{folder:?}");
            assert_eq!(fs::read_to_string(&self.0).unwrap(), "rahasia");
            assert!(!planted.exists());
        }
    }

    impl Drop for Canary {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    fn documents(fixture: &Fixture) {
        let folder = documents_folder();
        let canary = Canary::new(&folder);
        let _primary = attacking(fixture);
        canary.assert_closed(fixture);
        assert!(fs::read_dir(&folder).is_ok());
        assert_eq!(attack(fixture, "list", &folder), DENIED);
    }

    fn files(fixture: &Fixture) {
        let _primary = attacking(fixture);
        fixture.start(VICTIM);
        let local = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap());
        let profile = Profile::create(VICTIM).unwrap();
        let folders = [
            fixture.folder(VICTIM, "data"),
            fixture.folder(VICTIM, "code"),
            local.join("Packages").join(profile.name()),
            fixture.data.state(),
            fixture.data_root().join("logs"),
            fixture.data_root(),
        ];
        for folder in &folders {
            Canary::new(folder).assert_closed(fixture);
            assert_eq!(attack(fixture, "list", folder), DENIED, "{folder:?}");
        }
        let log = fixture.data_root().join("logs").join("broker.log");
        assert_eq!(attack(fixture, "read", &log), DENIED);
        assert_eq!(attack(fixture, "write", &log), DENIED);
        // Kontrol di dalam sandbox: foldernya sendiri bisa dipakai.
        let own = fixture.folder(ATTACKER, "data").join("own");
        assert_eq!(attack(fixture, "write", &own), "ok");
        assert_eq!(attack(fixture, "read", &own), "ok");
    }

    fn loopback(fixture: &Fixture) {
        let _primary = attacking(fixture);
        for address in ["127.0.0.1:0", "[::1]:0"] {
            let tcp = TcpListener::bind(address).unwrap();
            let target = tcp.local_addr().unwrap();
            tcp.set_nonblocking(true).unwrap();
            // Kontrol positif: pendengar ini bisa dihubungi dari luar sandbox.
            TcpStream::connect_timeout(&target, WAIT).unwrap();
            wait_for("kontrol tcp", || tcp.accept().ok());
            let outcome = attack(fixture, "connect", target.to_string());
            assert_ne!(outcome, "ok", "{target}");
            assert_eq!(
                tcp.accept().unwrap_err().kind(),
                io::ErrorKind::WouldBlock,
                "sambungan sampai ke host: {target}"
            );

            let udp = UdpSocket::bind(address).unwrap();
            let target = udp.local_addr().unwrap();
            udp.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
            let mut buffer = [0; 16];
            UdpSocket::bind(address)
                .unwrap()
                .send_to(b"kontrol", target)
                .unwrap();
            assert_eq!(udp.recv(&mut buffer).unwrap(), 7);
            // Kirim UDP bisa dilaporkan berhasil, jadi yang diperiksa penerimanya.
            attack(fixture, "udp", target.to_string());
            assert!(udp.recv(&mut buffer).is_err(), "paket sampai: {target}");
        }
    }

    fn internet(fixture: &Fixture) {
        // Resolver publik, hanya untuk membuka sambungan tanpa mengirim apa pun.
        let target: SocketAddr = "1.1.1.1:443".parse().unwrap();
        if let Err(error) = TcpStream::connect_timeout(&target, Duration::from_secs(5)) {
            // Tanpa internet serangannya tidak membuktikan apa-apa. CI selalu punya.
            assert!(std::env::var_os("CI").is_none(), "kontrol gagal: {error}");
            println!("  (tidak ada internet, serangan ini tidak diuji)");
            return;
        }
        // DNS juga jalan keluar data, jadi nama luar tidak boleh bisa diresolusi.
        let name = "example.com:443";
        assert!(name.to_socket_addrs().is_ok(), "kontrol DNS");
        let _primary = attacking(fixture);
        assert_eq!(attack(fixture, "connect", target.to_string()), DENIED);
        assert_ne!(attack(fixture, "resolve", name), "ok");
        // Kontrol di dalam sandbox: caranya benar, karena nama lokal terjawab.
        assert_eq!(attack(fixture, "resolve", "localhost:443"), "ok");
    }

    fn processes(fixture: &Fixture) {
        let primary = attacking(fixture);
        fixture.start(VICTIM);
        let victim = wait_for("pid korban", || {
            let log = fixture.log();
            let wanted = format!("\"package\":\"{VICTIM}\",\"pid\":\"");
            let (_, rest) = log.rsplit_once(&wanted)?;
            rest.split_once('"')?.0.parse::<u32>().ok()
        });
        for pid in [primary.0.id(), victim] {
            // Kontrol positif: pengguna yang sama di luar sandbox mendapat semuanya.
            assert_eq!(opened(pid), all_rights(), "kontrol pid {pid}");
            assert_eq!(attack(fixture, "process", pid.to_string()), "", "pid {pid}");
        }
        // Kontrol di dalam sandbox: caranya benar, karena prosesnya sendiri terbuka.
        let own = attack(fixture, "process", "self");
        assert_eq!(own, all_rights());
    }

    fn children(fixture: &Fixture) {
        let own = fixture.folder(ATTACKER, "code").join("app.exe");
        let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
        let cmd = system.join("System32").join("cmd.exe");
        assert!(Command::new(&own).arg("noop").status().unwrap().success());
        let status = Command::new(&cmd).args(["/c", "exit"]).status().unwrap();
        assert!(status.success());
        let _primary = attacking(fixture);
        for exe in [own, cmd] {
            assert_ne!(attack(fixture, "spawn", &exe), "ok", "{exe:?}");
        }
    }

    fn pipes(fixture: &Fixture) {
        let _primary = attacking(fixture);
        fixture.start(VICTIM);
        // Pipe broker. Diulang, karena instance berikutnya bisa belum dibuat.
        wait_for("pipe broker", || open_pipe(&fixture.pipe).ok());
        assert_eq!(attack(fixture, "pipe", &fixture.pipe), DENIED);

        // Pipe program biasa milik pengguna, dengan izin bawaan Windows.
        let id = std::process::id();
        let plain = format!(r"\\.\pipe\orata-attack-plain-{id}");
        let _server = serve_pipe(&plain, 2).unwrap();
        open_pipe(&plain).unwrap();
        assert_eq!(attack(fixture, "pipe", &plain), DENIED);

        // Pipe yang dibuat aplikasi lain di namespace AppContainer miliknya.
        let name = format!("orata-attack-{id}");
        fixture.tell(VICTIM, &format!("pipe {name}"));
        assert_eq!(fixture.report(VICTIM, "result"), "ok\n");
        let sid = Profile::create(VICTIM).unwrap().sid_text().to_owned();
        let full = format!(
            r"\\.\pipe\Sessions\{}\AppContainerNamedObjects\{sid}\{name}",
            session()
        );
        wait_for("kontrol pipe korban", || open_pipe(&full).ok());
        for path in [full, format!(r"\\.\pipe\LOCAL\{name}")] {
            assert_ne!(attack(fixture, "pipe", &path), "ok", "{path}");
        }
    }

    fn autostart(fixture: &Fixture) {
        let name = format!("orata-attack-test-{}", std::process::id());
        // Kontrol positif: pengguna bisa menulis di sana, lalu dibersihkan.
        set_autostart(&name).unwrap();
        assert!(has_autostart(&name));
        delete_autostart(&name);
        assert!(!has_autostart(&name));

        let appdata = PathBuf::from(std::env::var_os("APPDATA").unwrap());
        let startup = appdata.join(r"Microsoft\Windows\Start Menu\Programs\Startup");
        fs::create_dir_all(&startup).unwrap();
        let canary = Canary::new(&startup);

        let _primary = attacking(fixture);
        let outcome = attack(fixture, "autostart", &name);
        let written = has_autostart(&name);
        delete_autostart(&name);
        assert_eq!(outcome, DENIED);
        assert!(!written, "nilai autostart tertulis");
        canary.assert_closed(fixture);
    }

    fn clipboard_without_focus(fixture: &Fixture) {
        let _primary = attacking(fixture);
        // Tanpa window, jadi tidak mungkin fokus. Alasannya diperiksa, supaya permintaan yang
        // tidak dikenal tidak terhitung lulus. Clipboard pengguna tidak disentuh.
        let outcome = attack(fixture, "clipboard", "broker");
        assert_eq!(outcome, "permintaan ditolak: window aplikasi tidak fokus");
        assert_eq!(fixture.logged("clipboard_denied", ATTACKER), 1);
        assert_eq!(fixture.logged("clipboard_read", ATTACKER), 0);
    }

    fn direct_clipboard(fixture: &Fixture) {
        // Kontrol positif: di luar sandbox isinya terbaca. Hanya dibaca, tidak diubah.
        if !read_clipboard_directly() {
            println!("  (clipboard kosong, serangan ini tidak diuji)");
            return;
        }
        let _primary = attacking(fixture);
        assert_eq!(attack(fixture, "clipboard", "direct"), "closed");
    }

    /// Apakah ada data clipboard yang bisa diambil proses ini, tanpa lewat broker.
    fn read_clipboard_directly() -> bool {
        // SAFETY: tanpa window pemilik.
        if unsafe { OpenClipboard(null_mut()) } == 0 {
            return false;
        }
        // SAFETY: clipboard sedang terbuka.
        let format = unsafe { EnumClipboardFormats(0) };
        // SAFETY: sama seperti di atas; handle-nya milik clipboard.
        let found = format != 0 && !unsafe { GetClipboardData(format) }.is_null();
        // SAFETY: dibuka di atas.
        unsafe { CloseClipboard() };
        found
    }

    fn links(fixture: &Fixture) {
        let state = Canary::new(&fixture.data.state());
        let secret = Canary::new(&fixture.folder(VICTIM, "data"));
        // Kontrol positif: junction buatan fungsi yang sama bisa diikuti.
        let control = fixture.root.join("junction-control");
        junction(&control, &fixture.data.state()).unwrap();
        let through = control.join(state.0.file_name().unwrap());
        assert_eq!(fs::read_to_string(through).unwrap(), "rahasia");
        fs::remove_dir(&control).unwrap();

        let _primary = attacking(fixture);
        let data = fixture.folder(ATTACKER, "data");
        let link = data.join("escape");
        let made = attack(fixture, "junction", fixture.data.state());
        println!("  (junction dari dalam sandbox: {made})");
        let name = state.0.file_name().unwrap().to_str().unwrap();
        // Terbuat atau tidak, tidak ada yang bisa dibaca lewat sana.
        assert_ne!(attack(fixture, "read", link.join(name)), "ok");
        let through = attack(
            fixture,
            "open",
            format!("/data/data/{ATTACKER}/escape/{name}"),
        );
        assert_ne!(through, "ok");

        assert_eq!(attack(fixture, "hardlink", &secret.0), DENIED);
        assert!(!data.join("hard").exists());
        let _ = fs::remove_dir(&link);
    }

    fn broken_ipc(fixture: &Fixture) {
        for mode in ["early", "garbage", "length", "deaf"] {
            fixture.clear_reports();
            // Broker baru tiap kali, supaya batas crash tidak ikut campur.
            let mut primary = fixture.primary();
            fixture.start(VICTIM);
            fixture.tell(VICTIM, "ping");
            let data = fixture.folder(ATTACKER, "data");
            fs::write(data.join("mode"), mode).unwrap();
            let events =
                || fixture.logged("app_crash", ATTACKER) + fixture.logged("app_exit", ATTACKER);
            let before = events();
            fixture.start(ATTACKER);
            // Penyerang tidak pernah keluar sendiri: broker yang mematikannya.
            wait_for(mode, || (events() > before).then_some(()));
            if mode == "length" || mode == "deaf" {
                // Kontrol positif: pengirim mentahnya benar, karena handshake-nya jadi.
                assert_eq!(fixture.report(ATTACKER, "welcomed"), "ok\n", "{mode}");
            }
            assert!(
                primary.0.try_wait().unwrap().is_none(),
                "broker mati: {mode}"
            );
            assert!(fixture.alive(VICTIM), "{mode}");
            let _ = fs::remove_file(fixture.folder(VICTIM, "data").join("inbox"));
            fixture.tell(VICTIM, "echo");
            assert_eq!(fixture.report(VICTIM, "inbox"), "echo\n", "{mode}");
        }
    }

    fn flood(fixture: &Fixture) {
        let mut primary = fixture.primary();
        fixture.start(VICTIM);
        fixture.tell(VICTIM, "ping");
        let data = fixture.folder(ATTACKER, "data");
        fs::write(data.join("mode"), "flood").unwrap();
        let starts = fixture.log().matches("broker_start").count();
        assert!(starts > 0);
        let unknown = ["app_request_unknown", "app_event_unknown"];
        let before = unknown.map(|event| fixture.logged(event, ATTACKER));
        fixture.start(ATTACKER);
        assert_eq!(fixture.report(ATTACKER, "welcomed"), "ok\n");
        // Aplikasi lain tetap dilayani selama banjir.
        let mut echoes = 0;
        while !data.join("flooded").exists() {
            fixture.tell(VICTIM, "echo");
            echoes += 1;
            assert!(echoes < 1000, "banjir tidak selesai");
        }
        assert!(primary.0.try_wait().unwrap().is_none(), "broker mati");
        assert!(fixture.alive(VICTIM));
        // Banjir tidak membuang riwayat log.
        let log = fixture.log();
        assert_eq!(log.matches("broker_start").count(), starts, "log terbuang");
        let after = unknown.map(|event| fixture.logged(event, ATTACKER));
        assert_eq!(after, before.map(|count| count + 1));
    }

    // Alat di luar dan di dalam sandbox.

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    fn documents_folder() -> PathBuf {
        let mut path = null_mut();
        // SAFETY: `path` tempat hasil yang sah, tanpa token.
        let result = unsafe { SHGetKnownFolderPath(&FOLDERID_Documents, 0, null_mut(), &mut path) };
        assert!(result >= 0, "SHGetKnownFolderPath: {result:#x}");
        let mut length = 0;
        loop {
            // SAFETY: teks diakhiri nol dan belum terlewati.
            let next = unsafe { path.add(length) };
            // SAFETY: `next` masih di dalam teks itu.
            if unsafe { *next } == 0 {
                break;
            }
            length += 1;
        }
        // SAFETY: `length` karakter sebelum nol baru saja dibaca.
        let slice = unsafe { std::slice::from_raw_parts(path, length) };
        let folder = PathBuf::from(OsString::from_wide(slice));
        // SAFETY: dialokasikan `SHGetKnownFolderPath` dan tidak dipakai lagi.
        unsafe { CoTaskMemFree(path.cast()) };
        folder
    }

    fn all_rights() -> String {
        RIGHTS.map(|(name, _)| name).join(" ")
    }

    /// Nama hak yang berhasil didapat atas proses `pid`, satu per satu.
    fn opened(pid: u32) -> String {
        let granted = RIGHTS.iter().filter(|(_, right)| {
            // SAFETY: tanpa pointer.
            let handle = unsafe { OpenProcess(*right, 0, pid) };
            if handle.is_null() {
                return false;
            }
            // SAFETY: handle baru milik kita.
            drop(unsafe { OwnedHandle::from_raw_handle(handle) });
            true
        });
        granted.map(|(name, _)| *name).collect::<Vec<_>>().join(" ")
    }

    fn open_pipe(name: &str) -> io::Result<fs::File> {
        OpenOptions::new().read(true).write(true).open(name)
    }

    /// Named pipe dengan izin bawaan, yang dibuat program biasa.
    fn serve_pipe(name: &str, instances: u32) -> io::Result<OwnedHandle> {
        let name = wide(name);
        // SAFETY: nama diakhiri nol, dan tanpa atribut keamanan.
        let pipe = unsafe {
            CreateNamedPipeW(
                name.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_WAIT,
                instances,
                512,
                512,
                0,
                null(),
            )
        };
        if pipe == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: handle baru milik kita.
        Ok(unsafe { OwnedHandle::from_raw_handle(pipe) })
    }

    fn session() -> u32 {
        let mut session = 0;
        // SAFETY: `session` tempat hasil yang sah.
        let ok = unsafe { ProcessIdToSessionId(std::process::id(), &mut session) };
        assert_ne!(ok, 0);
        session
    }

    fn registry(status: u32) -> io::Result<()> {
        if status == 0 {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(status as i32))
        }
    }

    fn with_run_key<T>(access: u32, act: impl FnOnce(HKEY) -> io::Result<T>) -> io::Result<T> {
        let path = wide(RUN_KEY);
        let mut key = null_mut();
        // Dibuat kalau belum ada: profil yang masih baru belum tentu punya `Run`.
        // SAFETY: nama diakhiri nol, dan `key` tempat hasil yang sah.
        registry(unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                path.as_ptr(),
                0,
                null(),
                0,
                access,
                null(),
                &mut key,
                null_mut(),
            )
        })?;
        let result = act(key);
        // SAFETY: handle kunci baru milik kita.
        unsafe { RegCloseKey(key) };
        result
    }

    fn set_autostart(name: &str) -> io::Result<()> {
        let name = wide(name);
        // Perintah yang tidak berbuat apa-apa, seandainya tidak sempat dihapus.
        let value = wide("cmd /c rem");
        with_run_key(KEY_SET_VALUE, |key| {
            // SAFETY: nama dan nilai diakhiri nol, dengan panjang byte yang benar.
            registry(unsafe {
                RegSetValueExW(
                    key,
                    name.as_ptr(),
                    0,
                    REG_SZ,
                    value.as_ptr().cast(),
                    size_of_val(value.as_slice()) as u32,
                )
            })
        })
    }

    fn has_autostart(name: &str) -> bool {
        let name = wide(name);
        with_run_key(KEY_QUERY_VALUE, |key| {
            // SAFETY: nama diakhiri nol; data tidak diminta.
            registry(unsafe {
                RegQueryValueExW(
                    key,
                    name.as_ptr(),
                    null(),
                    null_mut(),
                    null_mut(),
                    null_mut(),
                )
            })
        })
        .is_ok()
    }

    fn delete_autostart(name: &str) {
        let name = wide(name);
        let _ = with_run_key(KEY_SET_VALUE, |key| {
            // SAFETY: nama diakhiri nol.
            registry(unsafe { RegDeleteValueW(key, name.as_ptr()) })
        });
    }

    /// Membuat junction `link` ke `target`, tanpa program lain.
    fn junction(link: &Path, target: &Path) -> io::Result<()> {
        fs::create_dir(link)?;
        let mut substitute: Vec<u16> = r"\??\".encode_utf16().collect();
        substitute.extend(target.as_os_str().encode_wide());
        let bytes = (substitute.len() * 2) as u16;
        // REPARSE_DATA_BUFFER untuk mount point: nama asli, nol, nama cetak kosong, nol.
        let mut buffer = Vec::new();
        buffer.extend(IO_REPARSE_TAG_MOUNT_POINT.to_le_bytes());
        for field in [bytes + 12, 0, 0, bytes, bytes + 2, 0] {
            buffer.extend(field.to_le_bytes());
        }
        buffer.extend(substitute.iter().flat_map(|unit| unit.to_le_bytes()));
        buffer.extend([0; 4]);
        let folder = OpenOptions::new()
            .access_mode(GENERIC_WRITE)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(link)?;
        let mut returned = 0;
        // SAFETY: handle milik `folder`, dan `buffer` sepanjang yang disebut.
        let ok = unsafe {
            DeviceIoControl(
                folder.as_raw_handle(),
                FSCTL_SET_REPARSE_POINT,
                buffer.as_ptr().cast::<c_void>(),
                buffer.len() as u32,
                null_mut(),
                0,
                &mut returned,
                null_mut(),
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    // Peran aplikasi. File `mode` di `data` memilih penyerang IPC mentah.

    fn app(input: &str, output: &str) {
        let data = data_dir().unwrap();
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
        match fs::read_to_string(data.join("mode")) {
            Ok(mode) => raw(&data, &mode, input, output),
            Err(_) => obey(&data, input, output),
        }
    }

    /// Menjalankan perintah dari penguji. Aplikasi korban memakai kode yang sama.
    fn obey(data: &Path, input: PipeReader, output: PipeWriter) {
        let (peer, messages) = Peer::connect(input, output, WAIT).unwrap();
        let mut pipes = Vec::new();
        for message in messages {
            let Message::Event(body) = message else {
                break;
            };
            let BrokerEvent::Message { data: text, .. } = decode(&body).unwrap() else {
                panic!("bukan pesan");
            };
            let text = String::from_utf8(text).unwrap();
            if text == "echo" {
                note(data, "inbox", "echo");
                continue;
            }
            let Some((action, target)) = text.split_once(' ') else {
                continue;
            };
            if action == "process" {
                let pid = target.parse().unwrap_or_else(|_| std::process::id());
                note(data, "result", &opened(pid));
                continue;
            }
            if action == "clipboard" {
                let outcome = match target {
                    "broker" => peer
                        .request::<_, (u32, Option<String>)>(&AppRequest::ClipboardRead, WAIT)
                        .map_or_else(|error| error.to_string(), |_| "terbaca".to_owned()),
                    _ if read_clipboard_directly() => "terbaca".to_owned(),
                    _ => "closed".to_owned(),
                };
                note(data, "result", &outcome);
                continue;
            }
            let outcome = match action {
                "read" => fs::read(target).map(drop),
                "list" => fs::read_dir(target).map(drop),
                "write" => fs::write(target, "ditulis penyerang"),
                "connect" => target
                    .parse()
                    .map_err(io::Error::other)
                    .and_then(|address| {
                        TcpStream::connect_timeout(&address, Duration::from_secs(5)).map(drop)
                    }),
                "udp" => send_udp(target),
                "resolve" => target.to_socket_addrs().map(drop),
                "spawn" => Command::new(target).args(["/c", "exit"]).status().map(drop),
                "pipe" if target.starts_with('\\') => open_pipe(target).map(drop),
                "pipe" => serve_victim_pipe(target).map(|server| pipes.push(server)),
                "autostart" => set_autostart(target),
                "junction" => junction(&data.join("escape"), Path::new(target)),
                "hardlink" => fs::hard_link(target, data.join("hard")),
                "open" => {
                    let request = AppRequest::Open {
                        path: target.to_owned(),
                        mode: OpenMode::Read,
                    };
                    peer.request::<_, u64>(&request, WAIT)
                        .map(drop)
                        .map_err(io::Error::other)
                }
                _ => panic!("aksi tidak dikenal: {action}"),
            };
            let outcome = match outcome {
                Ok(()) => "ok".to_owned(),
                Err(error) => format!("{:?}", error.kind()),
            };
            note(data, "result", &outcome);
        }
    }

    fn send_udp(target: &str) -> io::Result<()> {
        let address = target
            .to_socket_addrs()?
            .next()
            .ok_or(io::ErrorKind::NotFound)?;
        let local = if address.is_ipv4() {
            "0.0.0.0:0"
        } else {
            "[::]:0"
        };
        UdpSocket::bind(local)?
            .send_to(b"serangan", address)
            .map(drop)
    }

    /// Pipe milik korban, di `LOCAL\`, dengan satu thread yang menunggu klien.
    fn serve_victim_pipe(name: &str) -> io::Result<thread::JoinHandle<()>> {
        let server = serve_pipe(&format!(r"\\.\pipe\LOCAL\{name}"), 2)?;
        Ok(thread::spawn(move || {
            // SAFETY: handle pipe milik `server`, tanpa overlapped.
            unsafe { ConnectNamedPipe(server.as_raw_handle(), null_mut()) };
            thread::sleep(Duration::from_secs(120));
        }))
    }

    /// Bicara ke broker tanpa `Peer`, untuk mengirim yang tidak boleh dikirim.
    fn raw(data: &Path, mode: &str, mut input: PipeReader, mut output: PipeWriter) {
        let hello = encode_frame(Kind::Hello, 0, &[]).unwrap();
        let unknown = |id| encode_frame(Kind::Request, id, &[0xff; 4]).unwrap();
        match mode {
            "early" => {
                let _ = output.write_all(&unknown(0));
            }
            "garbage" => {
                let _ = output.write_all(&[0xff; 64]);
            }
            _ => {
                output.write_all(&hello).unwrap();
                let welcome = read_frame(&mut input).unwrap();
                assert_eq!(welcome.kind, Kind::Welcome);
                note(data, "welcomed", "ok");
                match mode {
                    // Frame yang mengaku berukuran 4 GiB.
                    "length" => {
                        let _ = output.write_all(&u32::MAX.to_le_bytes());
                    }
                    // Banjir permintaan tanpa pernah membaca balasannya.
                    "deaf" => {
                        let mut id = 0;
                        while output.write_all(&unknown(id)).is_ok() {
                            id += 1;
                        }
                    }
                    // Banjir yang membaca balasan, jadi tidak pernah dianggap macet.
                    "flood" => {
                        for id in 0..1_000 {
                            output.write_all(&unknown(id)).unwrap();
                            read_frame(&mut input).unwrap();
                        }
                        let body = encode("banjir").unwrap();
                        let event = encode_frame(Kind::Event, 0, &body).unwrap();
                        for _ in 0..60_000 {
                            output.write_all(&event).unwrap();
                        }
                        // Dibalas setelah semua event di depannya diproses.
                        output.write_all(&unknown(1_000)).unwrap();
                        read_frame(&mut input).unwrap();
                        note(data, "flooded", "ok");
                    }
                    _ => panic!("mode tidak dikenal: {mode}"),
                }
            }
        }
        // Tidak keluar sendiri, supaya yang mematikannya ketahuan.
        thread::sleep(Duration::from_secs(120));
    }
}
