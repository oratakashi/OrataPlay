//! Satu window per `Window`, dengan thread dan message loop sendiri.
//!
//! shortcut: digambar GDI dari salinan frame. P4-01 menggantinya dengan DirectComposition.

use std::io;
use std::os::windows::ffi::OsStrExt;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::sync_channel;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;

use orata_ipc::{Input, PointerAction};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BeginPaint, DIB_RGB_COLORS, EndPaint, InvalidateRect, PAINTSTRUCT, SRCCOPY,
    ScreenToClient, StretchDIBits,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem,
    SetThreadDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::Ime::{GCS_COMPSTR, GCS_RESULTSTR, ISC_SHOWUICOMPOSITIONWINDOW};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetCapture, GetKeyState, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT,
    TrackMouseEvent, VK_CAPITAL, VK_CONTROL, VK_F4, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN,
    VK_MENU, VK_NUMLOCK, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SCROLL, VK_SHIFT, VK_SPACE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWLP_USERDATA,
    GetClientRect, GetForegroundWindow, GetMessageW, GetWindowLongPtrW, HTCLIENT, IDC_ARROW,
    IDC_CROSS, IDC_HAND, IDC_HELP, IDC_IBEAM, IDC_NO, IDC_SIZEALL, IDC_SIZENESW, IDC_SIZENS,
    IDC_SIZENWSE, IDC_SIZEWE, IDC_WAIT, LoadCursorW, MSG, PM_NOREMOVE, PM_REMOVE, PeekMessageW,
    PostMessageW, PostQuitMessage, RegisterClassW, SIZE_MINIMIZED, SW_SHOWNORMAL, SetCursor,
    SetWindowLongPtrW, ShowWindow, TranslateMessage, WM_APP, WM_CHAR, WM_CLOSE, WM_DESTROY,
    WM_ENTERSIZEMOVE, WM_EXITSIZEMOVE, WM_IME_COMPOSITION, WM_IME_ENDCOMPOSITION,
    WM_IME_SETCONTEXT, WM_IME_STARTCOMPOSITION, WM_KEYDOWN, WM_KEYUP, WM_KILLFOCUS, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL,
    WM_PAINT, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SETCURSOR, WM_SETFOCUS, WM_SIZE, WM_SYSCHAR,
    WM_SYSKEYDOWN, WM_SYSKEYUP, WM_XBUTTONDOWN, WM_XBUTTONUP, WNDCLASSW, WS_OVERLAPPEDWINDOW,
    XBUTTON1,
};
use windows_sys::core::PCWSTR;

use crate::Frame;
use crate::ime::{self, Caret};

/// Kolom teks berubah: IME diatur ulang di thread window.
const WM_TEXT_INPUT: u32 = WM_APP + 2;
/// `wparam` bukan nol: tampilkan keyboard layar.
const WM_SOFT_KEYBOARD: u32 = WM_APP + 3;
/// Diminta pemilik `Window`: tutup tanpa memanggil `on_close`.
const WM_DROP: u32 = WM_APP + 1;
const STYLE: u32 = WS_OVERLAPPEDWINDOW;
/// Sisi terpendek yang dilaporkan ke aplikasi.
const MIN_SIDE: i32 = 160;

/// Yang sedang tampil: piksel BGRA dan ukurannya.
struct Screen {
    pixels: Vec<u8>,
    width: i32,
    height: i32,
}

struct State {
    screen: Arc<Mutex<Screen>>,
    /// `PointerIcon.TYPE_*` yang diminta aplikasi.
    cursor: Arc<AtomicU32>,
    /// Dalam piksel frame.
    caret: Arc<Mutex<Caret>>,
    /// IME sedang punya teks komposisi di aplikasi.
    composing: std::cell::Cell<bool>,
    /// Sudah meminta `WM_MOUSELEAVE`.
    tracking: std::cell::Cell<bool>,
    /// Selama tepi window ditarik; ukurannya dilaporkan sesudah dilepas.
    sizing: std::cell::Cell<bool>,
    on_close: Box<dyn Fn() + Send>,
    on_input: Box<dyn Fn(Input) + Send>,
    /// Paruh pertama pasangan surrogate dari `WM_CHAR`.
    surrogate: std::cell::Cell<u16>,
}

pub struct Window {
    frame: Frame,
    screen: Arc<Mutex<Screen>>,
    cursor: Arc<AtomicU32>,
    caret: Arc<Mutex<Caret>>,
    /// `HWND` sebagai angka, supaya bisa dipakai dari thread lain.
    handle: usize,
    thread: Option<JoinHandle<()>>,
}

impl Window {
    /// Window yang menampilkan `frame`, satu piksel frame selebar satu piksel pada skala 100%.
    /// `on_close` dipanggil di thread window kalau pengguna menutupnya, `on_input` untuk mouse,
    /// keyboard, dan fokus.
    pub fn open(
        title: &str,
        frame: Frame,
        on_close: impl Fn() + Send + 'static,
        on_input: impl Fn(Input) + Send + 'static,
    ) -> io::Result<Self> {
        let title: Vec<u16> = std::ffi::OsStr::new(title)
            .encode_wide()
            .filter(|&unit| unit != 0)
            .chain([0])
            .collect();
        let (width, height) = frame.size();
        let screen = Arc::new(Mutex::new(Screen {
            pixels: vec![0; width as usize * height as usize * 4],
            width: width as i32,
            height: height as i32,
        }));
        let cursor = Arc::new(AtomicU32::new(1));
        let caret = Arc::new(Mutex::new(Caret::default()));
        let state = State {
            screen: screen.clone(),
            caret: caret.clone(),
            composing: Default::default(),
            cursor: cursor.clone(),
            tracking: Default::default(),
            sizing: Default::default(),
            on_close: Box::new(on_close),
            on_input: Box::new(on_input),
            surrogate: Default::default(),
        };
        let (ready, opened) = sync_channel(1);
        let thread = std::thread::Builder::new()
            .name("orata-window".into())
            .spawn(move || run(title, state, ready))?;
        let handle = opened
            .recv()
            .map_err(|_| io::Error::other("thread window berhenti"))??;
        Ok(Self {
            frame,
            screen,
            cursor,
            caret,
            handle,
            thread: Some(thread),
        })
    }

    /// Mengganti frame, sesudah ukuran window berubah. Gambar lama tetap tampil sampai
    /// [`Window::present`] berikutnya.
    pub fn resize(&mut self, frame: Frame) {
        self.frame = frame;
    }

    /// Bentuk kursor di atas isi window, nomor `PointerIcon.TYPE_*`. Berlaku saat mouse
    /// bergerak berikutnya.
    pub fn set_cursor(&self, kind: u32) {
        self.cursor.store(kind, Ordering::Relaxed);
    }

    /// Posisi kursor teks dalam piksel frame. `ime` `false` mematikan IME, supaya tombol
    /// sampai apa adanya di luar kolom teks.
    pub fn set_text_input(&self, ime: bool, x: i32, y: i32, height: i32) {
        let caret = Caret { ime, x, y, height };
        *self.caret.lock().unwrap_or_else(PoisonError::into_inner) = caret;
        // SAFETY: mengirim pesan ke handle yang sudah mati hanya gagal.
        unsafe { PostMessageW(self.handle as HWND, WM_TEXT_INPUT, 0, 0) };
    }

    pub fn set_soft_keyboard(&self, show: bool) {
        // SAFETY: mengirim pesan ke handle yang sudah mati hanya gagal.
        unsafe { PostMessageW(self.handle as HWND, WM_SOFT_KEYBOARD, show.into(), 0) };
    }

    /// Window ini sedang menerima keyboard pengguna, menurut Windows saat ini juga.
    pub fn focused(&self) -> bool {
        // SAFETY: tanpa argumen.
        unsafe { GetForegroundWindow() == self.handle as HWND }
    }

    /// Menampilkan isi frame saat ini.
    pub fn present(&self) {
        let mut pixels = self.frame.read();
        // RGBA menjadi BGRA.
        for pixel in pixels.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        let (width, height) = self.frame.size();
        *lock(&self.screen) = Screen {
            pixels,
            width: width as i32,
            height: height as i32,
        };
        // SAFETY: `InvalidateRect` boleh dari thread mana pun; handle yang sudah mati ditolak.
        unsafe { InvalidateRect(self.handle as HWND, null(), 0) };
    }
}

fn lock(screen: &Mutex<Screen>) -> std::sync::MutexGuard<'_, Screen> {
    screen.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: mengirim pesan ke handle yang sudah mati hanya gagal.
        unsafe { PostMessageW(self.handle as HWND, WM_DROP, 0, 0) };
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run(title: Vec<u16>, state: State, ready: std::sync::mpsc::SyncSender<io::Result<usize>>) {
    let window = match create(&title, &state) {
        Ok(window) => window,
        Err(error) => {
            let _ = ready.send(Err(error));
            return;
        }
    };
    let _ = ready.send(Ok(window as usize));
    // SAFETY: struktur C yang sah kalau semua byte-nya nol.
    let mut message: MSG = unsafe { std::mem::zeroed() };
    // SAFETY: `message` tempat hasil yang sah.
    while unsafe { GetMessageW(&mut message, null_mut(), 0, 0) } > 0 {
        // SAFETY: pesan dari `GetMessageW`.
        unsafe { TranslateMessage(&message) };
        // SAFETY: sama seperti di atas.
        unsafe { DispatchMessageW(&message) };
    }
    // `state` dibuang di sini, sesudah window-nya hancur.
    drop(state);
}

fn create(title: &[u16], state: &State) -> io::Result<HWND> {
    // SAFETY: hanya mengubah thread ini.
    unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let class: Vec<u16> = "OrataPlayApp\0".encode_utf16().collect();
    // SAFETY: nama null berarti exe ini.
    let instance = unsafe { GetModuleHandleW(null()) };
    // SAFETY: struktur C yang sah kalau semua byte-nya nol.
    let mut definition: WNDCLASSW = unsafe { std::mem::zeroed() };
    definition.lpfnWndProc = Some(procedure);
    definition.hInstance = instance;
    definition.lpszClassName = class.as_ptr();
    // SAFETY: kursor bawaan sistem.
    definition.hCursor = unsafe { LoadCursorW(null_mut(), IDC_ARROW) };
    // Gagal kalau sudah terdaftar, dan itu tidak apa-apa.
    // SAFETY: `definition` dan nama kelasnya hidup selama panggilan.
    unsafe { RegisterClassW(&definition) };

    // shortcut: skala monitor utama, dan gambarnya diregangkan. Density Android yang mengikuti
    // monitor datang bersama configuration change.
    // SAFETY: tanpa argumen.
    let dpi = unsafe { GetDpiForSystem() };
    let scaled = |side: i32| side * dpi as i32 / 96;
    let (width, height) = {
        let screen = lock(&state.screen);
        (screen.width, screen.height)
    };
    let mut bounds = RECT {
        left: 0,
        top: 0,
        right: scaled(width),
        bottom: scaled(height),
    };
    // SAFETY: `bounds` tempat hasil yang sah.
    unsafe { AdjustWindowRectExForDpi(&mut bounds, STYLE, 0, 0, dpi) };
    // SAFETY: kelas sudah terdaftar dan semua teks diakhiri nol.
    let window = unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            STYLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            bounds.right - bounds.left,
            bounds.bottom - bounds.top,
            null_mut(),
            null_mut(),
            instance,
            null(),
        )
    };
    if window.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `state` hidup sampai message loop selesai, sesudah window hancur.
    unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, std::ptr::from_ref(state) as isize) };
    // Tanpa kolom teks, tombol tidak lewat IME.
    ime::apply(window, Caret::default());
    // SAFETY: window milik thread ini.
    unsafe { ShowWindow(window, SW_SHOWNORMAL) };
    Ok(window)
}

unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: nilai yang dipasang `create`, atau 0 sebelum itu.
    let state = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *const State;
    // SAFETY: pointer itu menunjuk `State` yang masih hidup selama window ada.
    let state = unsafe { state.as_ref() };
    match (message, state) {
        (WM_PAINT, Some(state)) => {
            paint(window, state);
            0
        }
        (WM_CLOSE, Some(state)) => {
            (state.on_close)();
            // SAFETY: window milik thread ini.
            unsafe { DestroyWindow(window) };
            0
        }
        (WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN, Some(state)) => {
            // Lepas di luar window tetap sampai.
            // SAFETY: window milik thread ini.
            unsafe { SetCapture(window) };
            let button = match message {
                WM_LBUTTONDOWN => PRIMARY,
                WM_RBUTTONDOWN => SECONDARY,
                _ => TERTIARY,
            };
            let buttons = buttons(wparam) | button;
            pointer(window, state, PointerAction::Down, button, buttons, lparam);
            0
        }
        (WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP, Some(state))
            // SAFETY: tanpa argumen.
            if unsafe { GetCapture() } == window =>
        {
            let button = match message {
                WM_LBUTTONUP => PRIMARY,
                WM_RBUTTONUP => SECONDARY,
                _ => TERTIARY,
            };
            let buttons = buttons(wparam) & !button;
            pointer(window, state, PointerAction::Up, button, buttons, lparam);
            if buttons == 0 {
                // SAFETY: capture milik window ini.
                unsafe { ReleaseCapture() };
            }
            0
        }
        (WM_MOUSEMOVE, Some(state)) => {
            // SAFETY: tanpa argumen.
            let dragging = unsafe { GetCapture() } == window;
            let action = if dragging {
                PointerAction::Move
            } else {
                PointerAction::Hover
            };
            if !dragging && !state.tracking.replace(true) {
                let mut track = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: window,
                    dwHoverTime: 0,
                };
                // SAFETY: `track` sesuai `cbSize`.
                unsafe { TrackMouseEvent(&mut track) };
            }
            let held = if dragging { buttons(wparam) } else { 0 };
            pointer(window, state, action, 0, held, lparam);
            0
        }
        (WM_MOUSELEAVE, Some(state)) => {
            state.tracking.set(false);
            // Posisinya tidak ikut pesan; di luar view mana pun.
            pointer(window, state, PointerAction::Leave, 0, 0, -1);
            0
        }
        // Tombol samping: di Android menjadi tombol Back dan Forward.
        (WM_XBUTTONDOWN | WM_XBUTTONUP, Some(state)) => {
            let code = if (wparam >> 16) as u16 == XBUTTON1 {
                4
            } else {
                125
            };
            (state.on_input)(Input::Key {
                down: message == WM_XBUTTONDOWN,
                code,
                meta: meta_state(),
                scan: 0,
                repeat: false,
                typed: None,
            });
            1
        }
        (WM_MOUSEWHEEL | WM_MOUSEHWHEEL, Some(state)) => {
            // Posisi roda dalam koordinat layar, bukan client area.
            let mut point = POINT {
                x: i32::from(lparam as i16),
                y: i32::from((lparam >> 16) as i16),
            };
            // SAFETY: `point` tempat hasil yang sah.
            unsafe { ScreenToClient(window, &mut point) };
            let local = (point.y as isize) << 16 | (point.x as isize & 0xFFFF);
            let (x, y) = position(window, state, local);
            let delta = i32::from((wparam >> 16) as i16);
            (state.on_input)(Input::Scroll {
                x,
                y,
                delta,
                horizontal: message == WM_MOUSEHWHEEL,
                meta: meta_state(),
            });
            0
        }
        (WM_SETCURSOR, Some(state)) if (lparam as u32 & 0xFFFF) == HTCLIENT => {
            let name = cursor_name(state.cursor.load(Ordering::Relaxed));
            let cursor = match name {
                // SAFETY: kursor bawaan sistem.
                Some(name) => unsafe { LoadCursorW(null_mut(), name) },
                None => null_mut(),
            };
            // SAFETY: handle kursor bawaan, atau null yang menyembunyikannya.
            unsafe { SetCursor(cursor) };
            1
        }
        (WM_TEXT_INPUT, Some(state)) => {
            let mut caret = *state.caret.lock().unwrap_or_else(PoisonError::into_inner);
            // Piksel frame menjadi piksel client area.
            let client = client_area(window);
            let screen = lock(&state.screen);
            let scale = |value: i32, to: i32, from: i32| value * to / from.max(1);
            caret.x = scale(caret.x, client.right, screen.width);
            caret.y = scale(caret.y, client.bottom, screen.height);
            caret.height = scale(caret.height, client.bottom, screen.height);
            drop(screen);
            ime::apply(window, caret);
            0
        }
        (WM_SOFT_KEYBOARD, _) => {
            ime::soft_keyboard(window, wparam != 0);
            0
        }
        // SAFETY: argumen diteruskan, tanpa window komposisi bawaan.
        (WM_IME_SETCONTEXT, _) => unsafe {
            let lparam = lparam & !(ISC_SHOWUICOMPOSITIONWINDOW as i32 as isize);
            DefWindowProcW(window, message, wparam, lparam)
        },
        (WM_IME_STARTCOMPOSITION, _) => 0,
        (WM_IME_COMPOSITION, Some(state)) => {
            let changed = lparam as u32;
            if changed & GCS_RESULTSTR != 0 {
                state.composing.set(false);
                (state.on_input)(Input::Commit(ime::text(window, GCS_RESULTSTR)));
            }
            if changed & GCS_COMPSTR != 0 {
                let typed = ime::text(window, GCS_COMPSTR);
                if !typed.is_empty() || state.composing.get() {
                    state.composing.set(!typed.is_empty());
                    (state.on_input)(Input::Compose(typed));
                }
            }
            0
        }
        // Dibatalkan tanpa hasil: teks komposisinya dibuang.
        (WM_IME_ENDCOMPOSITION, Some(state)) => {
            if state.composing.replace(false) {
                (state.on_input)(Input::Compose(String::new()));
            }
            0
        }
        (WM_KEYDOWN, Some(state)) => {
            key(window, state, true, wparam, lparam);
            0
        }
        (WM_KEYUP, Some(state)) => {
            key(window, state, false, wparam, lparam);
            0
        }
        // Alt dan kombinasinya. Yang bawaan Windows (Alt+F4, Alt+Spasi) tetap diteruskan.
        (WM_SYSKEYDOWN | WM_SYSKEYUP, Some(state))
            if ![VK_F4, VK_SPACE].contains(&(wparam as u16)) =>
        {
            key(window, state, message == WM_SYSKEYDOWN, wparam, lparam);
            0
        }
        // Tanpa menu, Windows hanya berbunyi untuk Alt+huruf.
        (WM_SYSCHAR, _) if wparam != usize::from(b' ') => 0,
        (WM_CHAR, Some(state)) => {
            text(state, wparam as u16);
            0
        }
        (WM_SETFOCUS | WM_KILLFOCUS, Some(state)) => {
            (state.on_input)(Input::Focus(message == WM_SETFOCUS));
            0
        }
        (WM_ENTERSIZEMOVE, Some(state)) => {
            state.sizing.set(true);
            0
        }
        (WM_EXITSIZEMOVE, Some(state)) => {
            state.sizing.set(false);
            resized(window, state);
            0
        }
        // Maximize dan restore tidak lewat tarikan tepi.
        (WM_SIZE, Some(state)) => {
            // SAFETY: window milik thread ini.
            unsafe { InvalidateRect(window, null(), 0) };
            if !state.sizing.get() && wparam != SIZE_MINIMIZED as WPARAM {
                resized(window, state);
            }
            0
        }
        (WM_DROP, _) => {
            // SAFETY: window milik thread ini.
            unsafe { DestroyWindow(window) };
            0
        }
        (WM_DESTROY, _) => {
            // SAFETY: hanya menandai message loop thread ini.
            unsafe { PostQuitMessage(0) };
            0
        }
        // SAFETY: argumen diteruskan apa adanya.
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

/// `MotionEvent.BUTTON_*`.
const PRIMARY: i32 = 1;
const SECONDARY: i32 = 2;
const TERTIARY: i32 = 4;

/// Tombol yang ditekan menurut `wparam` pesan mouse (`MK_LBUTTON`, `MK_RBUTTON`,
/// `MK_MBUTTON`).
fn buttons(wparam: WPARAM) -> i32 {
    [(0x1, PRIMARY), (0x2, SECONDARY), (0x10, TERTIARY)]
        .into_iter()
        .filter(|(flag, _)| wparam & flag != 0)
        .fold(0, |held, (_, button)| held | button)
}

/// `PointerIcon.TYPE_*` menjadi kursor Windows. `None`: disembunyikan.
fn cursor_name(kind: u32) -> Option<PCWSTR> {
    Some(match kind {
        0 => return None,
        1002 | 1020 | 1021 => IDC_HAND,
        1003 => IDC_HELP,
        1004 => IDC_WAIT,
        1006 | 1007 => IDC_CROSS,
        1008 | 1009 => IDC_IBEAM,
        1012 => IDC_NO,
        1013 => IDC_SIZEALL,
        1014 => IDC_SIZEWE,
        1015 => IDC_SIZENS,
        1016 => IDC_SIZENESW,
        1017 => IDC_SIZENWSE,
        _ => IDC_ARROW,
    })
}

fn pointer(
    window: HWND,
    state: &State,
    action: PointerAction,
    button: i32,
    held: i32,
    lparam: LPARAM,
) {
    let (x, y) = position(window, state, lparam);
    (state.on_input)(Input::Pointer {
        action,
        x,
        y,
        button,
        buttons: held,
        meta: meta_state(),
    });
}

/// Melaporkan ukuran client area kalau tidak lagi cocok dengan gambar yang tampil.
fn resized(window: HWND, state: &State) {
    let client = client_area(window);
    // SAFETY: tanpa argumen.
    let dpi = unsafe { GetDpiForSystem() } as i32;
    let (width, height) = {
        let screen = lock(&state.screen);
        (screen.width, screen.height)
    };
    if (client.right, client.bottom) == (width * dpi / 96, height * dpi / 96) {
        return;
    }
    let side = |pixels: i32| (pixels * 96 / dpi).clamp(MIN_SIDE, crate::MAX_SIDE as i32) as u32;
    (state.on_input)(Input::Resize {
        width: side(client.right),
        height: side(client.bottom),
    });
}

fn client_area(window: HWND) -> RECT {
    // SAFETY: struktur C yang sah kalau semua byte-nya nol.
    let mut client: RECT = unsafe { std::mem::zeroed() };
    // SAFETY: `client` tempat hasil yang sah.
    unsafe { GetClientRect(window, &mut client) };
    client
}

/// Posisi di client area menjadi piksel frame.
fn position(window: HWND, state: &State, lparam: LPARAM) -> (i32, i32) {
    let client = client_area(window);
    let screen = lock(&state.screen);
    // Dua bagian bertanda 16 bit: negatif kalau di kiri atau di atas window.
    let scaled =
        |value: isize, size: i32, client: i32| i32::from(value as i16) * size / client.max(1);
    (
        scaled(lparam, screen.width, client.right),
        scaled(lparam >> 16, screen.height, client.bottom),
    )
}

fn key(window: HWND, state: &State, down: bool, virtual_key: WPARAM, lparam: LPARAM) {
    let scan = (lparam >> 16) as u16 & 0xFF;
    let extended = lparam & (1 << 24) != 0;
    let Some(code) = crate::keys::android(virtual_key as u16, scan, extended) else {
        return;
    };
    let mut meta = meta_state();
    let typed = if down { typed(window) } else { None };
    // AltGr datang sebagai Ctrl+Alt. Kalau menghasilkan huruf, ia bukan pintasan.
    if typed.is_some() && meta & 0x1000 != 0 && meta & 0x02 != 0 {
        meta &= !(0x7000 | 0x32);
    }
    (state.on_input)(Input::Key {
        down,
        code,
        meta,
        scan,
        // Bit 30: tombolnya sudah tertekan sebelum pesan ini.
        repeat: down && lparam & (1 << 30) != 0,
        typed,
    });
}

/// `KeyEvent.META_*` dari keadaan keyboard saat ini.
fn meta_state() -> i32 {
    // SAFETY: hanya membaca keadaan keyboard thread ini.
    let state = |key: u16| unsafe { GetKeyState(i32::from(key)) };
    let held = |key: u16| state(key) < 0;
    let mut meta = 0;
    // (tombol umum, kiri, kanan, bit umum, bit kiri, bit kanan)
    for (any, left, right, on, left_on, right_on) in [
        (VK_SHIFT, VK_LSHIFT, VK_RSHIFT, 0x1, 0x40, 0x80),
        (VK_CONTROL, VK_LCONTROL, VK_RCONTROL, 0x1000, 0x2000, 0x4000),
        (VK_MENU, VK_LMENU, VK_RMENU, 0x2, 0x10, 0x20),
        (VK_LWIN, VK_LWIN, VK_RWIN, 0x1_0000, 0x2_0000, 0x4_0000),
    ] {
        if held(any) || held(right) {
            meta |= on;
            meta |= if held(right) { right_on } else { 0 };
            meta |= if held(left) || !held(right) {
                left_on
            } else {
                0
            };
        }
    }
    for (key, on) in [
        (VK_CAPITAL, 0x10_0000),
        (VK_NUMLOCK, 0x20_0000),
        (VK_SCROLL, 0x40_0000),
    ] {
        // Bit terendah: kunci sedang menyala.
        if state(key) & 1 != 0 {
            meta |= on;
        }
    }
    meta
}

/// Huruf dari `WM_CHAR` yang dibuat `TranslateMessage` untuk tombol ini. Diambil dari antrean
/// supaya tidak sampai dua kali. Dead key menghasilkan `WM_DEADCHAR`, jadi `None`.
fn typed(window: HWND) -> Option<char> {
    // SAFETY: struktur C yang sah kalau semua byte-nya nol.
    let mut message: MSG = unsafe { std::mem::zeroed() };
    for range in [WM_CHAR, WM_SYSCHAR] {
        // SAFETY: `message` tempat hasil yang sah.
        if unsafe { PeekMessageW(&mut message, window, range, range, PM_NOREMOVE) } == 0 {
            continue;
        }
        // Surrogate dan karakter kontrol tetap di antrean, untuk `WM_CHAR`.
        let found = char::from_u32(message.wParam as u32).filter(|c| !c.is_control())?;
        // SAFETY: sama seperti di atas.
        unsafe { PeekMessageW(&mut message, window, range, range, PM_REMOVE) };
        return Some(found);
    }
    None
}

/// `WM_CHAR` berisi satu unit UTF-16. Karakter kontrol sudah dikirim sebagai tombol.
fn text(state: &State, unit: u16) {
    let high = state.surrogate.replace(0);
    if (0xD800..0xDC00).contains(&unit) {
        state.surrogate.set(unit);
        return;
    }
    let units = [high, unit];
    let units = &units[usize::from(high == 0)..];
    if let Some(Ok(typed)) = char::decode_utf16(units.iter().copied()).next()
        && !typed.is_control()
    {
        (state.on_input)(Input::Text(typed));
    }
}

fn paint(window: HWND, state: &State) {
    // SAFETY: struktur C yang sah kalau semua byte-nya nol.
    let mut painting: PAINTSTRUCT = unsafe { std::mem::zeroed() };
    // SAFETY: dipanggil dari `WM_PAINT` window ini.
    let context = unsafe { BeginPaint(window, &mut painting) };
    let client = client_area(window);
    // SAFETY: struktur C yang sah kalau semua byte-nya nol.
    let mut info: BITMAPINFO = unsafe { std::mem::zeroed() };
    let screen = lock(&state.screen);
    info.bmiHeader.biSize = size_of_val(&info.bmiHeader) as u32;
    info.bmiHeader.biWidth = screen.width;
    // Negatif: baris pertama di atas.
    info.bmiHeader.biHeight = -screen.height;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    info.bmiHeader.biCompression = BI_RGB;
    // SAFETY: `pixels` berisi `width * height` piksel 32 bit, sesuai `info`.
    unsafe {
        StretchDIBits(
            context,
            0,
            0,
            client.right,
            client.bottom,
            0,
            0,
            screen.width,
            screen.height,
            screen.pixels.as_ptr().cast(),
            &info,
            DIB_RGB_COLORS,
            SRCCOPY,
        )
    };
    // SAFETY: pasangan `BeginPaint`.
    unsafe { EndPaint(window, &painting) };
}
