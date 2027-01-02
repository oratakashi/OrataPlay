//! Broker sungguhan menjalankan APK contoh di AppContainer sampai activity-nya resume.
//! Butuh system image: `ORATA_BOOT` dan `ORATA_SYSTEM`.

#![cfg(windows)]

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use orata_broker::{Config, run};
use orata_sandbox::{DataRoot, Profile};
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{SetKeyboardState, VK_CONTROL};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetClientRect, GetWindowRect, GetWindowThreadProcessId, PostMessageW,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, SetWindowPos, WM_CHAR, WM_KEYDOWN, WM_KEYUP,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SETFOCUS,
};

const PACKAGE: &str = "com.contoh.app";

#[test]
fn the_broker_sees_the_activity_resume() {
    let (Some(boot), Some(system)) = (
        std::env::var_os("ORATA_BOOT"),
        std::env::var_os("ORATA_SYSTEM"),
    ) else {
        eprintln!("dilewati: ORATA_BOOT atau ORATA_SYSTEM kosong");
        return;
    };
    let id = std::process::id();
    let root = std::env::temp_dir().join(format!("orata-runtime-{id}"));
    fs::create_dir(&root).unwrap();
    let home = root.join("data");
    let data = DataRoot::create(&home).unwrap();
    // Disalin, bukan di-link: file baru mewarisi ACL yang bisa dibaca aplikasi.
    copy(Path::new(&system), &data.image());
    copy(Path::new(&boot), &data.image().join("boot"));
    let dirs = data.app(&Profile::create(PACKAGE).unwrap()).unwrap();
    let exe = dirs.code.join("app.exe");
    fs::copy(env!("CARGO_BIN_EXE_orata-runtime"), &exe).unwrap();
    let apk = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../orata-vm/tests/fixtures/app/app.apk"
    );
    fs::copy(apk, dirs.code.join("base.apk")).unwrap();

    let config = Config {
        root: home.clone(),
        pipe: format!(r"\\.\pipe\orata-runtime-test-{id}"),
        idle: Duration::from_secs(3),
    };
    // Kembali setelah aplikasinya keluar dan broker menganggur.
    // Aplikasi yang macet tidak boleh menggantung tesnya. Keluarnya proses ini mematikan job-nya.
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(180));
        eprintln!("aplikasi tidak keluar dalam 3 menit");
        std::process::exit(101);
    });
    let clicker = std::thread::spawn(click_the_button);
    run(&config, Vec::new(), |apps, _| apps.start(PACKAGE, &exe))
        .unwrap()
        .unwrap();
    assert!(clicker.join().unwrap(), "window tidak muncul");

    let log = fs::read_to_string(home.join("logs").join("broker.log")).unwrap();
    let errors = fs::read_to_string(dirs.data.join("runtime.log")).unwrap_or_default();
    let tail: Vec<&str> = errors.lines().rev().take(200).collect();
    let context = format!(
        "{log}\n{}",
        tail.into_iter().rev().collect::<Vec<_>>().join("\n")
    );
    assert!(log.contains("activity_resumed"), "{context}");
    assert!(log.contains("window_present"), "{context}");
    let exit = log
        .lines()
        .find(|line| line.contains("app_exit"))
        .expect(&context);
    // Status 0 hanya datang dari `onClick`, sesudah ketikan dan gulirannya sampai.
    assert!(exit.contains(r#""code":"0""#), "{context}");
    assert!(
        exit.contains("com.contoh.app/.MainActivity Resumed"),
        "{context}"
    );
    fs::remove_dir_all(&root).unwrap();
}

/// Menunggu window aplikasi, mengetik "ab", menghapus "b", menggulir satu takik, lalu mengklik
/// tombol "Tekan" di frame 360 x 640.
fn click_the_button() -> bool {
    let wide = |text: &str| -> Vec<u16> { text.encode_utf16().chain([0]).collect() };
    let (class, title) = (wide("OrataPlayApp"), wide(PACKAGE));
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(120) {
        // SAFETY: kedua teks diakhiri nol.
        let window = unsafe { FindWindowW(class.as_ptr(), title.as_ptr()) };
        if window.is_null() {
            std::thread::sleep(Duration::from_millis(50));
            continue;
        }
        std::thread::sleep(Duration::from_millis(1000));
        // SAFETY: struktur C yang sah kalau semua byte-nya nol.
        let mut client: RECT = unsafe { std::mem::zeroed() };
        // SAFETY: `client` tempat hasil yang sah.
        unsafe { GetClientRect(window, &mut client) };
        let (x, y) = (60 * client.right / 360, 107 * client.bottom / 640);
        let position = (y << 16 | x) as isize;
        // Kolom teks; mengetuknya meminta keyboard layar.
        let field = (218 * client.bottom / 640) << 16 | (100 * client.right / 360);
        let field = field as isize;
        // `VK_BACK`, dan satu takik roda ke arah pengguna.
        let back = 0x08;
        let wheel = usize::from(-120_i16 as u16) << 16;
        // Posisi roda dikirim dalam koordinat layar.
        let mut point = POINT { x, y };
        // SAFETY: `point` tempat hasil yang sah.
        unsafe { ClientToScreen(window, &mut point) };
        let on_screen = (point.y << 16 | (point.x & 0xFFFF)) as isize;
        for (message, value, extra) in [
            (WM_SETFOCUS, 0, 0),
            (WM_CHAR, usize::from(b'a'), 0),
            (WM_CHAR, usize::from(b'b'), 0),
            // Mengetuk di belakang teksnya: kursor dicari lewat `getTextRunCursor`.
            (WM_LBUTTONDOWN, 0, field),
            (WM_LBUTTONUP, 0, field),
            (WM_KEYDOWN, back, 0),
            (WM_KEYUP, back, 0),
            // Tinggi 640 menjadi 720: activity dibuat ulang, dan teksnya harus selamat.
            (RESIZE, 0, 0),
            (WM_LBUTTONDOWN, 0, field),
            (WM_LBUTTONUP, 0, field),
            // Ctrl+A lalu mengetik mengganti seluruh isinya; tanpa seleksi menjadi "aa".
            (SELECT_ALL, 0, 0),
            (WM_CHAR, usize::from(b'a'), 0),
            // Salin lalu tempel menimpa seleksinya: tetap "a".
            (SELECT_ALL, 0, 0),
            (CTRL, usize::from(b'C'), 0),
            (CTRL, usize::from(b'V'), 0),
            // `VK_END`: kalau window tidak di depan, broker menolak baca clipboard dan
            // seleksinya tertinggal.
            (WM_KEYDOWN, 0x23, 0),
            (WM_KEYUP, 0x23, 0),
            // Menyeret mouse melewati teksnya juga memilihnya.
            (DRAG, 0, field),
            (WM_CHAR, usize::from(b'a'), 0),
            // Sesudah menimpa seleksi, kursor ada di belakangnya: "b" menambah, bukan menimpa.
            // Lewat tombol, bukan teks: `TextView` memasukkan hurufnya dari `KeyEvent`. Kalau
            // tidak masuk, Backspace di bawah menghapus "a" dan tesnya gagal.
            (WM_KEYDOWN, usize::from(b'B'), 0),
            (WM_KEYUP, usize::from(b'B'), 0),
            (WM_KEYDOWN, back, 0),
            (WM_KEYUP, back, 0),
            // Tombol sesudah klik mouse mengakhiri mode sentuh.
            (WM_KEYDOWN, 0x25, 0),
            (WM_KEYUP, 0x25, 0),
            (WM_MOUSEWHEEL, wheel, on_screen),
            // Satu takik ke kanan.
            (WM_MOUSEHWHEEL, usize::from(120_u16) << 16, on_screen),
            // Mouse bergerak tanpa tombol, lalu klik kanan dan tengah: tidak boleh crash.
            (WM_MOUSEMOVE, 0, position),
            (WM_MOUSEMOVE, 0, field),
            (WM_RBUTTONDOWN, 2, position),
            (WM_RBUTTONUP, 0, position),
            (WM_MBUTTONDOWN, 0x10, position),
            (WM_MBUTTONUP, 0, position),
            (WM_LBUTTONDOWN, 0, position),
            (WM_LBUTTONUP, 0, position),
        ] {
            match message {
                DRAG => {
                    // Dikirim sekaligus, supaya selesai sebelum tekan-lama (400 ms): selain itu Android
                    // memindahkan kursor dan membuka menu sisipan.
                    for (message, value, at) in [
                        (WM_LBUTTONDOWN, 0, extra),
                        (WM_MOUSEMOVE, 1, extra - 40),
                        (WM_MOUSEMOVE, 1, extra - 90),
                        (WM_LBUTTONUP, 0, extra - 90),
                    ] {
                        // SAFETY: hanya mengirim pesan; handle yang sudah mati ditolak.
                        unsafe { PostMessageW(window, message, value, at) };
                    }
                    std::thread::sleep(Duration::from_millis(200));
                }
                SELECT_ALL => ctrl(window, b'A'),
                CTRL => ctrl(window, value as u8),
                RESIZE => {
                    resize(window, 80);
                    std::thread::sleep(Duration::from_secs(8));
                }
                _ => {
                    let extra = if message == WM_KEYUP { RELEASED } else { extra };
                    // SAFETY: hanya mengirim pesan; handle yang sudah mati ditolak.
                    unsafe { PostMessageW(window, message, value, extra) };
                    std::thread::sleep(Duration::from_millis(200));
                }
            }
        }
        return true;
    }
    false
}

/// Bukan pesan Windows: penanda langkah resize di daftar pesan.
const RESIZE: u32 = 0;
const SELECT_ALL: u32 = u32::MAX;
const CTRL: u32 = u32::MAX - 1;
const DRAG: u32 = u32::MAX - 2;
/// `lparam` `WM_KEYUP`: bit 30 dan 31. Tanpanya `TranslateMessage` membuat `WM_CHAR` kedua.
const RELEASED: isize = 0xC000_0001_u32 as i32 as isize;

/// Menambah tinggi window sebanyak `extra` piksel, seperti pengguna menariknya.
fn resize(window: HWND, extra: i32) {
    // SAFETY: struktur C yang sah kalau semua byte-nya nol.
    let mut bounds: RECT = unsafe { std::mem::zeroed() };
    // SAFETY: `bounds` tempat hasil yang sah.
    unsafe { GetWindowRect(window, &mut bounds) };
    let (width, height) = (bounds.right - bounds.left, bounds.bottom - bounds.top);
    let flags = SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE;
    // SAFETY: handle yang sudah mati ditolak.
    unsafe {
        SetWindowPos(
            window,
            std::ptr::null_mut(),
            0,
            0,
            width,
            height + extra,
            flags,
        )
    };
}

/// Ctrl bersama `key`. Status tombol Ctrl tidak ikut pesan, jadi dipasang di antrean input thread window.
fn ctrl(window: HWND, key: u8) {
    // SAFETY: handle yang sudah mati menghasilkan nol.
    let thread = unsafe { GetWindowThreadProcessId(window, std::ptr::null_mut()) };
    // SAFETY: tanpa argumen.
    let own = unsafe { GetCurrentThreadId() };
    let mut keys = [0_u8; 256];
    keys[usize::from(VK_CONTROL)] = 0x80;
    // SAFETY: kedua id thread sah.
    unsafe { AttachThreadInput(own, thread, 1) };
    // SAFETY: `keys` 256 byte seperti yang diminta.
    unsafe { SetKeyboardState(keys.as_ptr()) };
    for (message, extra) in [(WM_KEYDOWN, 0), (WM_KEYUP, RELEASED)] {
        // SAFETY: hanya mengirim pesan; handle yang sudah mati ditolak.
        unsafe { PostMessageW(window, message, usize::from(key), extra) };
    }
    std::thread::sleep(Duration::from_millis(500));
    // SAFETY: 256 byte nol.
    unsafe { SetKeyboardState([0_u8; 256].as_ptr()) };
    // SAFETY: sama seperti saat menempelkannya.
    unsafe { AttachThreadInput(own, thread, 0) };
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}
