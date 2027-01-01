//! Tes integrasi di Windows nyata. Program ini juga menjadi isi sandbox-nya:
//! argumen pertama memilih peran.

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    windows::main();
}

#[cfg(windows)]
mod windows {
    use std::fs;
    use std::io::{self, PipeReader, PipeWriter, Read, Write};
    use std::mem::ManuallyDrop;
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::{AsHandle, AsRawHandle, FromRawHandle, OwnedHandle};
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};
    use std::ptr::{null, null_mut};
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    use orata_ipc::{Message, Peer};
    use orata_sandbox::{
        Access, Child, DataRoot, Profile, check_package_name, from_arg, open_beneath, spawn,
    };
    use windows_sys::Win32::Foundation::{ERROR_IO_PENDING, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OVERLAPPED;
    use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
    use windows_sys::Win32::System::IO::{DeviceIoControl, OVERLAPPED};
    use windows_sys::Win32::System::Ioctl::FSCTL_REQUEST_BATCH_OPLOCK;
    use windows_sys::Win32::System::Memory::{
        CreateFileMappingW, FILE_MAP_EXECUTE, FILE_MAP_READ, FILE_MAP_WRITE, MEM_COMMIT,
        MEMORY_BASIC_INFORMATION, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile, PAGE_EXECUTE_READ,
        PAGE_EXECUTE_READWRITE, PAGE_READWRITE, SEC_RESERVE, UnmapViewOfFile, VirtualAlloc,
        VirtualProtect, VirtualQuery,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    const WAIT: Duration = Duration::from_secs(20);
    const APP: &str = "dev.orata.sandboxtest.a";
    const OTHER: &str = "dev.orata.sandboxtest.b";

    pub fn main() {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        match args.as_slice() {
            ["probe", input, output] => probe(input, output),
            ["sleep", output] => sleep(output),
            ["broker", exe] => broker(Path::new(exe)),
            ["noop"] => {}
            _ => tests(),
        }
    }

    /// Satu akar data sementara dengan dua aplikasi, dibersihkan saat dibuang.
    struct Fixture {
        root: PathBuf,
        data: DataRoot,
        app: Profile,
        probe: PathBuf,
    }

    impl Fixture {
        fn new() -> Self {
            // `%TEMP%` ada di NTFS, sedangkan folder build bisa di exFAT (C15).
            let root = std::env::temp_dir().join(format!("orata-sandbox-{}", std::process::id()));
            fs::create_dir(&root).unwrap();
            let data = DataRoot::create(root.join("OrataPlay")).unwrap();
            let app = Profile::create(APP).unwrap();
            let probe = data.app(&app).unwrap().code.join("probe.exe");
            fs::copy(std::env::current_exe().unwrap(), &probe).unwrap();
            Self {
                root,
                data,
                app,
                probe,
            }
        }

        /// Menjalankan peran `probe` beserta sambungan IPC ke sana.
        fn probe(&self, extra: Vec<OwnedHandle>) -> (Child, Peer) {
            let (from_child, child_output) = io::pipe().unwrap();
            let (child_input, to_child) = io::pipe().unwrap();
            let args = [number(&child_input), number(&child_output)];
            let mut handles = vec![child_input.into(), child_output.into()];
            handles.extend(extra);
            let args = ["probe", &args[0], &args[1]];
            let child = spawn(&self.app, &self.probe, &args, handles).unwrap();
            let (peer, _) = Peer::accept(from_child, to_child, WAIT).unwrap();
            (child, peer)
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            // `probe.exe` masih terpetakan sesaat setelah pipe proses anak tertutup.
            for _ in 0..100 {
                if fs::remove_dir_all(&self.root).is_ok() {
                    break;
                }
                thread::sleep(Duration::from_millis(100));
            }
            let _ = Profile::delete(APP);
            let _ = Profile::delete(OTHER);
        }
    }

    fn number(handle: &impl AsRawHandle) -> String {
        (handle.as_raw_handle() as usize).to_string()
    }

    fn ask(peer: &Peer, action: &str, target: &str) -> String {
        peer.request(&(action, target), WAIT).unwrap()
    }

    fn tests() {
        let fixture = Fixture::new();
        let run = |name: &str, test: &dyn Fn(&Fixture)| {
            test(&fixture);
            println!("test {name} ... ok");
        };
        run("package_names", &|_| package_names());
        run("profile_lifecycle", &|_| profile_lifecycle());
        run("rejects_filesystem_without_acl", &|_| without_acl());
        run("rejects_case_collision", &case_collision);
        run("folder_access", &folder_access);
        run("opens_only_beneath_base", &open_beneath_base);
        run("oplock_does_not_block_opening", &oplock);
        run("process_limits", &process_limits);
        run("jit_pages_are_never_writable_and_executable", &jit_pages);
        run("only_listed_handles_are_inherited", &handle_list);
        run("dropping_child_kills_it", &drop_kills);
        run("broker_death_kills_child", &broker_death);
    }

    fn junction(link: &Path, target: &Path) {
        let status = Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .args([link, target])
            .stdout(Stdio::null())
            .status()
            .unwrap();
        assert!(status.success(), "mklink gagal");
    }

    fn open_beneath_base(fixture: &Fixture) {
        let base = fixture.root.join("beneath");
        let outside = fixture.root.join("outside");
        fs::create_dir_all(base.join("in")).unwrap();
        fs::create_dir(&outside).unwrap();
        fs::write(outside.join("secret"), "rahasia").unwrap();
        fs::write(base.join("in").join("file"), "isi").unwrap();
        let open = |names: &[&str], access| open_beneath(&base, names, access);
        let read = |names: &[&str]| {
            let mut text = String::new();
            open(names, Access::Read)?.read_to_string(&mut text)?;
            io::Result::Ok(text)
        };

        assert_eq!(read(&["in", "file"]).unwrap(), "isi");
        assert_eq!(read(&["IN", "FILE"]).unwrap(), "isi");
        let missing = read(&["in", "tidak-ada"]).unwrap_err();
        assert_eq!(missing.kind(), io::ErrorKind::NotFound);
        open(&["in", "file"], Access::ReadWrite).unwrap();
        assert_eq!(read(&["in", "file"]).unwrap(), "isi");
        open(&["in", "file"], Access::Write).unwrap();
        assert_eq!(read(&["in", "file"]).unwrap(), "");
        open(&["in", "baru"], Access::Write).unwrap();
        assert!(base.join("in").join("baru").is_file());
        assert!(open(&["in"], Access::Read).is_err(), "folder ikut dibuka");
        for bad in [&["..", "outside", "secret"][..], &["in\\file"], &[]] {
            let error = open(bad, Access::Read).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput, "{bad:?}");
        }

        // Junction di tengah path, dan sebagai folder pertama di bawah `base`.
        junction(&base.join("in").join("escape"), &outside);
        junction(&base.join("link"), &outside);
        for names in [&["in", "escape", "secret"][..], &["link", "secret"]] {
            let path = base.join(names.join("\\"));
            // Kontrol positif: pembukaan biasa mengikutinya.
            assert_eq!(fs::read_to_string(path).unwrap(), "rahasia");
            for access in [Access::Read, Access::Write, Access::ReadWrite] {
                assert!(open(names, access).is_err(), "{names:?} {access:?}");
            }
        }
        assert!(open(&["link", "baru"], Access::Write).is_err());
        assert!(!outside.join("baru").exists());

        fs::hard_link(outside.join("secret"), base.join("in").join("hard")).unwrap();
        for access in [Access::Read, Access::Write] {
            let error = open(&["in", "hard"], access).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        }
        assert_eq!(
            fs::read_to_string(outside.join("secret")).unwrap(),
            "rahasia"
        );
    }

    /// Aplikasi bisa memasang oplock pada filenya sendiri lalu diam.
    fn oplock(fixture: &Fixture) {
        let base = fixture.root.join("oplock");
        fs::create_dir(&base).unwrap();
        fs::write(base.join("file"), "isi").unwrap();
        let holder = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(FILE_FLAG_OVERLAPPED)
            .open(base.join("file"))
            .unwrap();
        // Hidup selamanya, karena kernel menulisinya saat oplock putus.
        // SAFETY: struktur C yang sah kalau semua byte-nya nol.
        let overlapped: &mut OVERLAPPED = Box::leak(Box::new(unsafe { std::mem::zeroed() }));
        // SAFETY: handle milik `holder`, `overlapped` tidak pernah dibebaskan, dan
        // tanpa buffer pointernya null dengan panjang nol.
        let pending = unsafe {
            DeviceIoControl(
                holder.as_raw_handle(),
                FSCTL_REQUEST_BATCH_OPLOCK,
                null(),
                0,
                null_mut(),
                0,
                null_mut(),
                overlapped,
            )
        };
        assert_eq!(pending, 0);
        assert_eq!(
            io::Error::last_os_error().raw_os_error(),
            Some(ERROR_IO_PENDING as i32),
            "oplock tidak diberikan"
        );
        let (sender, opened) = mpsc::channel();
        thread::spawn(move || {
            let result = open_beneath(&base, &["file"], Access::Read);
            let _ = sender.send(result.map(drop).map_err(|error| error.kind()));
        });
        let result = opened.recv_timeout(Duration::from_secs(5));
        drop(holder);
        assert_eq!(result, Ok(Err(io::ErrorKind::ResourceBusy)));
    }

    fn package_names() {
        for good in ["com.example.App", "a.b_2.c", "com.con"] {
            check_package_name(good).unwrap();
        }
        let long = format!("a.{}", "b".repeat(255));
        for bad in [
            "",
            "android",
            "..",
            "a..b",
            "a.b.",
            ".a.b",
            "a\\b.c",
            "a/b.c",
            "a.b c",
            "a.1b",
            "a.b:s",
            "con.example",
            "COM1.example",
            "é.example",
            &long,
        ] {
            assert!(check_package_name(bad).is_err(), "{bad:?} diterima");
        }
    }

    fn profile_lifecycle() {
        let first = Profile::create(OTHER).unwrap();
        let again = Profile::create(OTHER).unwrap();
        assert_eq!(first.sid_text(), again.sid_text());
        assert!(first.sid_text().starts_with("S-1-15-2-"));
        assert_eq!(first.name().len(), 38);
        let local = std::env::var_os("LOCALAPPDATA").unwrap();
        let folder = Path::new(&local).join("Packages").join(first.name());
        assert!(folder.is_dir(), "{} tidak ada", folder.display());
        Profile::delete(OTHER).unwrap();
        assert!(!folder.exists(), "{} masih ada", folder.display());
    }

    fn without_acl() {
        // Hanya bisa diuji kalau repo ada di filesystem tanpa ACL, seperti exFAT.
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("acl-check");
        match DataRoot::create(&root) {
            Err(error) => {
                assert_eq!(error.kind(), io::ErrorKind::Unsupported);
                assert!(!root.exists());
            }
            Ok(_) => {
                println!("  (volume repo mendukung ACL, penolakan tidak diuji)");
                fs::remove_dir_all(&root).unwrap();
            }
        }
    }

    fn case_collision(fixture: &Fixture) {
        let upper = Profile::create(&APP.to_uppercase()).unwrap();
        assert_ne!(upper.sid_text(), fixture.app.sid_text());
        let error = fixture.data.app(&upper).map(drop).unwrap_err();
        Profile::delete(upper.package()).unwrap();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
    }

    fn folder_access(fixture: &Fixture) {
        let other = Profile::create(OTHER).unwrap();
        let mine = fixture.data.app(&fixture.app).unwrap();
        let theirs = fixture.data.app(&other).unwrap();
        // `outside` mewakili folder biasa pengguna, seperti Documents.
        let (readable, hidden) = (
            [fixture.data.image(), mine.code.clone()],
            [
                fixture.data.state(),
                theirs.data,
                theirs.code,
                fixture.root.clone(),
            ],
        );
        for folder in readable.iter().chain(&hidden) {
            fs::write(folder.join("secret"), "rahasia").unwrap();
        }
        let (_child, peer) = fixture.probe(Vec::new());
        let path = |folder: &Path, name: &str| folder.join(name).display().to_string();
        for folder in &readable {
            assert_eq!(ask(&peer, "read", &path(folder, "secret")), "ok");
            assert_eq!(
                ask(&peer, "write", &path(folder, "secret")),
                "PermissionDenied"
            );
            assert_eq!(
                ask(&peer, "write", &path(folder, "new")),
                "PermissionDenied"
            );
        }
        for folder in &hidden {
            assert_eq!(
                ask(&peer, "read", &path(folder, "secret")),
                "PermissionDenied"
            );
            assert_eq!(
                ask(&peer, "write", &path(folder, "new")),
                "PermissionDenied"
            );
        }
        let file = path(&mine.data, "file");
        assert_eq!(ask(&peer, "write", &file), "ok");
        assert_eq!(ask(&peer, "read", &file), "ok");
        assert_eq!(ask(&peer, "remove", &file), "ok");
        assert_eq!(ask(&peer, "mkdir", &path(&mine.data, "dir")), "ok");
        assert_eq!(ask(&peer, "write", &path(&mine.data, "dir\\file")), "ok");
    }

    fn process_limits(fixture: &Fixture) {
        let noop = Command::new(&fixture.probe).arg("noop").status().unwrap();
        assert!(noop.success(), "kontrol positif: exe harus bisa dijalankan");
        let (child, peer) = fixture.probe(Vec::new());
        assert_ne!(ask(&peer, "spawn", "noop"), "ok");
        // Kode dinamis (untuk JIT), handle ketat, extension point, asal DLL.
        assert_eq!(ask(&peer, "mitigations", ""), "0 3 1 7");
        for line in ask(&peer, "env", "").lines() {
            let (name, value) = line.split_once('=').unwrap();
            match name.to_ascii_uppercase().as_str() {
                "SYSTEMROOT" => {}
                // Windows mengarahkannya ke folder milik profil.
                "LOCALAPPDATA" | "TEMP" | "TMP" => {
                    assert!(value.contains(fixture.app.name()), "{line}");
                }
                _ => panic!("variabel {name} bocor ke anak"),
            }
        }
        assert_eq!(child.wait(Duration::ZERO).unwrap(), None);
        drop(peer);
        assert_eq!(child.wait(WAIT).unwrap(), Some(0));

        let (child, peer) = fixture.probe(Vec::new());
        assert!(peer.request::<_, String>(&("abort", ""), WAIT).is_err());
        assert_ne!(child.wait(WAIT).unwrap(), Some(0));
    }

    /// Cara membuat halaman JIT di ADR 0012, di luar dan di dalam sandbox.
    fn jit_pages(fixture: &Fixture) {
        // Dua hasil kode, proteksi view tulis dan jalan, halaman yang belum
        // di-commit, dan berapa kali proteksi berhasil dinaikkan.
        let expected = "42 43 tulis=0x4 jalan=0x20 sisa=0x2000 naik=0";
        assert_eq!(jit().unwrap(), expected, "kontrol di luar sandbox");
        let (_child, peer) = fixture.probe(Vec::new());
        assert_eq!(ask(&peer, "jit", ""), expected);
    }

    fn handle_list(fixture: &Fixture) {
        // Kontrol positif: handle yang masuk daftar sampai ke anak.
        assert_eq!(poke(fixture, true), b"x");
        assert_eq!(poke(fixture, false), b"");
    }

    /// Menyuruh anak menulis ke sebuah handle, lalu mengembalikan yang sampai.
    fn poke(fixture: &Fixture, listed: bool) -> Vec<u8> {
        let (mut canary, sender) = io::pipe().unwrap();
        let value = number(&sender);
        let (extra, kept) = if listed {
            (vec![sender.into()], None)
        } else {
            make_inheritable(&sender);
            (Vec::new(), Some(sender))
        };
        let (child, peer) = fixture.probe(extra);
        // Handle yang tidak sah mematikan anak, jadi balasannya boleh gagal.
        let _ = peer.request::<_, String>(&("poke", value.as_str()), WAIT);
        drop(peer);
        child.wait(WAIT).unwrap().expect("anak selesai");
        drop(kept);
        let mut received = Vec::new();
        canary.read_to_end(&mut received).unwrap();
        received
    }

    fn make_inheritable(handle: &PipeWriter) {
        use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};
        // SAFETY: handle milik `handle`.
        let ok = unsafe {
            SetHandleInformation(
                handle.as_raw_handle(),
                HANDLE_FLAG_INHERIT,
                HANDLE_FLAG_INHERIT,
            )
        };
        assert_ne!(ok, 0);
    }

    fn drop_kills(fixture: &Fixture) {
        let (mut alive, sender) = io::pipe().unwrap();
        let args = ["sleep", &number(&sender)];
        let child = spawn(&fixture.app, &fixture.probe, &args, vec![sender.into()]).unwrap();
        ready(&mut alive);
        let ended = closed(alive);
        assert!(ended.recv_timeout(Duration::from_millis(300)).is_err());
        drop(child);
        ended.recv_timeout(WAIT).expect("anak masih hidup");
    }

    fn broker_death(fixture: &Fixture) {
        let mut broker = Command::new(&fixture.probe)
            .arg("broker")
            .arg(&fixture.probe)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut alive = broker.stdout.take().unwrap();
        ready(&mut alive);
        let ended = closed(alive);
        assert!(ended.recv_timeout(Duration::from_millis(300)).is_err());
        broker.kill().unwrap();
        broker.wait().unwrap();
        ended.recv_timeout(WAIT).expect("anak masih hidup");
    }

    fn ready(alive: &mut impl Read) {
        let mut byte = [0];
        alive.read_exact(&mut byte).expect("anak tidak jalan");
    }

    /// Memberi tanda saat semua pemegang ujung tulis sudah mati.
    fn closed(mut alive: impl Read + Send + 'static) -> mpsc::Receiver<()> {
        let (sender, ended) = mpsc::channel();
        thread::spawn(move || {
            let _ = alive.read_to_end(&mut Vec::new());
            let _ = sender.send(());
        });
        ended
    }

    // Peran anak.

    fn inherited(arg: &str) -> OwnedHandle {
        // SAFETY: nilai dari induk, diwariskan ke proses ini dan dibuka sekali.
        unsafe { from_arg(arg) }.unwrap()
    }

    fn sleep(output: &str) {
        let mut output = PipeWriter::from(inherited(output));
        output.write_all(b"r").unwrap();
        thread::sleep(Duration::from_secs(120));
    }

    /// Berperan sebagai broker: `stdout`-nya diwariskan ke anak di sandbox.
    fn broker(exe: &Path) {
        let profile = Profile::create(APP).unwrap();
        let output = io::stdout().as_handle().try_clone_to_owned().unwrap();
        let value = number(&output);
        let _child = spawn(&profile, exe, &["sleep", &value], vec![output]).unwrap();
        thread::sleep(Duration::from_secs(120));
    }

    /// Flag mitigasi yang benar-benar berlaku di proses ini.
    fn mitigations() -> String {
        use windows_sys::Win32::System::Threading::{
            GetCurrentProcess, GetProcessMitigationPolicy, ProcessDynamicCodePolicy,
            ProcessExtensionPointDisablePolicy, ProcessImageLoadPolicy,
            ProcessStrictHandleCheckPolicy,
        };
        [
            ProcessDynamicCodePolicy,
            ProcessStrictHandleCheckPolicy,
            ProcessExtensionPointDisablePolicy,
            ProcessImageLoadPolicy,
        ]
        .map(|policy| {
            let mut flags = 0u32;
            // SAFETY: tidak ada argumen.
            let process = unsafe { GetCurrentProcess() };
            // SAFETY: keempat struktur policy berisi satu `u32`.
            let ok =
                unsafe { GetProcessMitigationPolicy(process, policy, (&raw mut flags).cast(), 4) };
            assert_ne!(ok, 0);
            flags.to_string()
        })
        .join(" ")
    }

    /// Satu section tanpa nama dipetakan dua kali: tulis tanpa eksekusi, dan
    /// eksekusi tanpa tulis.
    fn jit() -> io::Result<String> {
        const RESERVED: u32 = 64 << 20;
        const PAGE: usize = 4096;
        // SAFETY: tanpa file, atribut keamanan, dan nama.
        let section = unsafe {
            CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                null(),
                PAGE_EXECUTE_READWRITE | SEC_RESERVE,
                0,
                RESERVED,
                null(),
            )
        };
        if section.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: handle baru milik kita.
        let section = unsafe { OwnedHandle::from_raw_handle(section) };
        let map = |access| {
            // SAFETY: handle section milik `section`; seluruh section dipetakan.
            let view = unsafe { MapViewOfFile(section.as_raw_handle(), access, 0, 0, 0) };
            if view.Value.is_null() {
                Err(io::Error::last_os_error())
            } else {
                Ok(view.Value.cast::<u8>())
            }
        };
        let write = map(FILE_MAP_WRITE)?;
        let execute = map(FILE_MAP_READ | FILE_MAP_EXECUTE)?;
        // View tetap hidup, dan tanpa handle tidak ada view ketiga.
        drop(section);

        // SAFETY: halaman pertama di dalam view tulis.
        let page = unsafe { VirtualAlloc(write.cast(), PAGE, MEM_COMMIT, PAGE_READWRITE) };
        if page.is_null() {
            return Err(io::Error::last_os_error());
        }
        let run = |value: u8| {
            // `mov eax, value` lalu `ret`.
            let code = [0xb8, value, 0, 0, 0, 0xc3];
            // SAFETY: halaman pertama sudah di-commit dan tidak tumpang tindih.
            unsafe { write.copy_from_nonoverlapping(code.as_ptr(), code.len()) };
            // SAFETY: tidak ada argumen.
            let process = unsafe { GetCurrentProcess() };
            // SAFETY: rentang di dalam view eksekusi.
            check(unsafe { FlushInstructionCache(process, execute.cast(), code.len()) })?;
            // SAFETY: `execute` berisi fungsi x86_64 utuh tanpa argumen.
            let function: extern "system" fn() -> u32 = unsafe { std::mem::transmute(execute) };
            io::Result::Ok(function())
        };
        // Yang kedua memastikan kode yang ditulis ulang ikut terpakai.
        let (first, second) = (run(42)?, run(43)?);

        let query = |address: *mut u8| {
            // SAFETY: struktur C yang sah kalau semua byte-nya nol.
            let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
            // SAFETY: `info` tempat hasil dengan ukuran yang benar.
            let size = unsafe { VirtualQuery(address.cast(), &mut info, size_of_val(&info)) };
            assert_ne!(size, 0);
            info
        };
        let upgraded = [
            (write, PAGE_EXECUTE_READ),
            (write, PAGE_EXECUTE_READWRITE),
            (execute, PAGE_READWRITE),
            (execute, PAGE_EXECUTE_READWRITE),
        ]
        .iter()
        .filter(|&&(view, protect)| {
            let mut old = 0;
            // SAFETY: halaman milik view ini; kalau berhasil pun tidak dipakai lagi.
            unsafe { VirtualProtect(view.cast(), PAGE, protect, &mut old) != 0 }
        })
        .count();
        let report = format!(
            "{first} {second} tulis={:#x} jalan={:#x} sisa={:#x} naik={upgraded}",
            query(write).Protect,
            query(execute).Protect,
            // SAFETY: masih di dalam view sepanjang `RESERVED`.
            query(unsafe { execute.add(PAGE) }).State,
        );
        for view in [write, execute] {
            let view = MEMORY_MAPPED_VIEW_ADDRESS { Value: view.cast() };
            // SAFETY: alamat awal view yang tidak dipakai lagi.
            check(unsafe { UnmapViewOfFile(view) })?;
        }
        Ok(report)
    }

    fn check(ok: i32) -> io::Result<()> {
        if ok == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }

    fn probe(input: &str, output: &str) {
        let input = PipeReader::from(inherited(input));
        let output = PipeWriter::from(inherited(output));
        let (_peer, messages) = Peer::connect(input, output, WAIT).unwrap();
        for message in messages {
            let Message::Request(request) = message else {
                break;
            };
            let (action, target): (String, String) = request.body().unwrap();
            let outcome = match action.as_str() {
                "read" => fs::read(&target).map(drop),
                "write" => fs::write(&target, "ditulis aplikasi"),
                "remove" => fs::remove_file(&target),
                "mkdir" => fs::create_dir(&target),
                "spawn" => Command::new(std::env::current_exe().unwrap())
                    .arg(&target)
                    .status()
                    .map(drop),
                "poke" => {
                    // SAFETY: tidak ditutup, jadi salah nilai tidak merusak pemiliknya.
                    let handle = ManuallyDrop::new(unsafe { from_arg(&target) }.unwrap());
                    let mut file = ManuallyDrop::new(fs::File::from(
                        handle.as_handle().try_clone_to_owned().unwrap(),
                    ));
                    file.write_all(b"x")
                }
                "abort" => std::process::abort(),
                "jit" => {
                    let report = jit().unwrap_or_else(|error| error.to_string());
                    request.reply(&report).unwrap();
                    continue;
                }
                "mitigations" => {
                    request.reply(&mitigations()).unwrap();
                    continue;
                }
                "env" => {
                    let lines: Vec<String> = std::env::vars()
                        .map(|(name, value)| format!("{name}={value}"))
                        .collect();
                    request.reply(&lines.join("\n")).unwrap();
                    continue;
                }
                _ => panic!("aksi tidak dikenal: {action}"),
            };
            let reply = match outcome {
                Ok(()) => "ok".to_owned(),
                Err(error) => format!("{:?}", error.kind()),
            };
            request.reply(&reply).unwrap();
        }
    }
}
