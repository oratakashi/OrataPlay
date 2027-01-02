//! Satu window per `Window`, dengan thread dan message loop sendiri.
//!
//! shortcut: digambar GDI dari salinan frame. P4-01 menggantinya dengan DirectComposition.

use std::io;
use std::os::windows::ffi::OsStrExt;
use std::ptr::{null, null_mut};
use std::sync::mpsc::sync_channel;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;

use orata_ipc::{Pointer, PointerAction};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BeginPaint, DIB_RGB_COLORS, EndPaint, InvalidateRect, PAINTSTRUCT, SRCCOPY,
    StretchDIBits,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem,
    SetThreadDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetCapture, ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWLP_USERDATA,
    GetClientRect, GetMessageW, GetWindowLongPtrW, IDC_ARROW, LoadCursorW, MSG, PostMessageW,
    PostQuitMessage, RegisterClassW, SW_SHOWNORMAL, SetWindowLongPtrW, ShowWindow,
    TranslateMessage, WM_APP, WM_CLOSE, WM_DESTROY, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_PAINT, WNDCLASSW, WS_CAPTION, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU,
};

use crate::Frame;

/// Diminta pemilik `Window`: tutup tanpa memanggil `on_close`.
const WM_DROP: u32 = WM_APP + 1;
/// Ukuran tetap dulu; resize butuh configuration change (irisan berikutnya).
const STYLE: u32 = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;

struct State {
    /// Piksel BGRA yang terakhir ditampilkan.
    pixels: Arc<Mutex<Vec<u8>>>,
    width: i32,
    height: i32,
    on_close: Box<dyn Fn() + Send>,
    on_pointer: Box<dyn Fn(Pointer) + Send>,
}

pub struct Window {
    frame: Frame,
    pixels: Arc<Mutex<Vec<u8>>>,
    /// `HWND` sebagai angka, supaya bisa dipakai dari thread lain.
    handle: usize,
    thread: Option<JoinHandle<()>>,
}

impl Window {
    /// Window yang menampilkan `frame`, satu piksel frame selebar satu piksel pada skala 100%.
    /// `on_close` dipanggil di thread window kalau pengguna menutupnya, `on_pointer` untuk
    /// mouse kiri, dalam piksel frame.
    pub fn open(
        title: &str,
        frame: Frame,
        on_close: impl Fn() + Send + 'static,
        on_pointer: impl Fn(Pointer) + Send + 'static,
    ) -> io::Result<Self> {
        let title: Vec<u16> = std::ffi::OsStr::new(title)
            .encode_wide()
            .filter(|&unit| unit != 0)
            .chain([0])
            .collect();
        let (width, height) = frame.size();
        let pixels = Arc::new(Mutex::new(vec![0; width as usize * height as usize * 4]));
        let state = State {
            pixels: pixels.clone(),
            width: width as i32,
            height: height as i32,
            on_close: Box::new(on_close),
            on_pointer: Box::new(on_pointer),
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
            pixels,
            handle,
            thread: Some(thread),
        })
    }

    /// Menampilkan isi frame saat ini.
    pub fn present(&self) {
        let mut pixels = self.frame.read();
        // RGBA menjadi BGRA.
        for pixel in pixels.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        *self.pixels.lock().unwrap_or_else(PoisonError::into_inner) = pixels;
        // SAFETY: `InvalidateRect` boleh dari thread mana pun; handle yang sudah mati ditolak.
        unsafe { InvalidateRect(self.handle as HWND, null(), 0) };
    }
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
    let mut bounds = RECT {
        left: 0,
        top: 0,
        right: scaled(state.width),
        bottom: scaled(state.height),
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
        (WM_LBUTTONDOWN, Some(state)) => {
            // Lepas di luar window tetap sampai.
            // SAFETY: window milik thread ini.
            unsafe { SetCapture(window) };
            pointer(window, state, PointerAction::Down, lparam);
            0
        }
        // SAFETY: tanpa argumen.
        (WM_MOUSEMOVE, Some(state)) if unsafe { GetCapture() } == window => {
            pointer(window, state, PointerAction::Move, lparam);
            0
        }
        // SAFETY: tanpa argumen.
        (WM_LBUTTONUP, Some(state)) if unsafe { GetCapture() } == window => {
            pointer(window, state, PointerAction::Up, lparam);
            // SAFETY: capture milik window ini.
            unsafe { ReleaseCapture() };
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

/// Posisi di client area menjadi piksel frame.
fn pointer(window: HWND, state: &State, action: PointerAction, lparam: LPARAM) {
    // SAFETY: struktur C yang sah kalau semua byte-nya nol.
    let mut client: RECT = unsafe { std::mem::zeroed() };
    // SAFETY: `client` tempat hasil yang sah.
    unsafe { GetClientRect(window, &mut client) };
    // Dua bagian bertanda 16 bit: negatif kalau di kiri atau di atas window.
    let scaled =
        |value: isize, size: i32, client: i32| i32::from(value as i16) * size / client.max(1);
    (state.on_pointer)(Pointer {
        action,
        x: scaled(lparam, state.width, client.right),
        y: scaled(lparam >> 16, state.height, client.bottom),
    });
}

fn paint(window: HWND, state: &State) {
    // SAFETY: struktur C yang sah kalau semua byte-nya nol.
    let mut painting: PAINTSTRUCT = unsafe { std::mem::zeroed() };
    // SAFETY: dipanggil dari `WM_PAINT` window ini.
    let context = unsafe { BeginPaint(window, &mut painting) };
    // SAFETY: struktur C yang sah kalau semua byte-nya nol.
    let mut client: RECT = unsafe { std::mem::zeroed() };
    // SAFETY: `client` tempat hasil yang sah.
    unsafe { GetClientRect(window, &mut client) };
    // SAFETY: struktur C yang sah kalau semua byte-nya nol.
    let mut info: BITMAPINFO = unsafe { std::mem::zeroed() };
    info.bmiHeader.biSize = size_of_val(&info.bmiHeader) as u32;
    info.bmiHeader.biWidth = state.width;
    // Negatif: baris pertama di atas.
    info.bmiHeader.biHeight = -state.height;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    info.bmiHeader.biCompression = BI_RGB;
    let pixels = state.pixels.lock().unwrap_or_else(PoisonError::into_inner);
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
            state.width,
            state.height,
            pixels.as_ptr().cast(),
            &info,
            DIB_RGB_COLORS,
            SRCCOPY,
        )
    };
    // SAFETY: pasangan `BeginPaint`.
    unsafe { EndPaint(window, &painting) };
}
