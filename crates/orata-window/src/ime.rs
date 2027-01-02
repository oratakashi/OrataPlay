//! IME Windows dan keyboard layar (IN-4). Semuanya dipanggil di thread window.
//!
//! Komposisi tidak digambar Windows: teksnya dikirim ke aplikasi, yang menggambarnya di
//! kolom teks. Hanya daftar kandidat yang milik IME, diletakkan di dekat kursor.

use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::UI::Input::Ime::{
    CANDIDATEFORM, CFS_EXCLUDE, CFS_POINT, COMPOSITIONFORM, IACE_DEFAULT, ImmAssociateContext,
    ImmAssociateContextEx, ImmGetCompositionStringW, ImmGetContext, ImmReleaseContext,
    ImmSetCandidateWindow, ImmSetCompositionWindow,
};
use windows_sys::core::GUID;

/// Kolom teks yang sedang diisi, dalam piksel client area.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Caret {
    /// `false`: tidak ada kolom teks, atau isinya sandi dan angka. Tombol sampai apa adanya.
    pub(crate) ime: bool,
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) height: i32,
}

pub(crate) fn apply(window: HWND, caret: Caret) {
    if !caret.ime {
        // SAFETY: konteks null melepas IME dari window.
        unsafe { ImmAssociateContext(window, null_mut()) };
        return;
    }
    // SAFETY: mengembalikan konteks bawaan window.
    unsafe { ImmAssociateContextEx(window, null_mut(), IACE_DEFAULT) };
    // SAFETY: window milik thread ini.
    let context = unsafe { ImmGetContext(window) };
    if context.is_null() {
        return;
    }
    let point = POINT {
        x: caret.x,
        y: caret.y,
    };
    let composition = COMPOSITIONFORM {
        dwStyle: CFS_POINT,
        ptCurrentPos: point,
        // SAFETY: struktur C yang sah kalau semua byte-nya nol.
        rcArea: unsafe { std::mem::zeroed() },
    };
    let candidate = CANDIDATEFORM {
        dwIndex: 0,
        dwStyle: CFS_EXCLUDE,
        ptCurrentPos: POINT {
            x: caret.x,
            y: caret.y + caret.height,
        },
        // Daftarnya tidak boleh menutupi barisnya.
        rcArea: RECT {
            left: caret.x,
            top: caret.y,
            right: caret.x + 1,
            bottom: caret.y + caret.height,
        },
    };
    // SAFETY: konteks dari `ImmGetContext`, dan struktur yang hidup selama panggilan.
    unsafe { ImmSetCompositionWindow(context, &composition) };
    // SAFETY: sama seperti di atas.
    unsafe { ImmSetCandidateWindow(context, &candidate) };
    // SAFETY: pasangan `ImmGetContext`.
    unsafe { ImmReleaseContext(window, context) };
}

/// Teks komposisi jenis `which` (`GCS_COMPSTR` atau `GCS_RESULTSTR`).
pub(crate) fn text(window: HWND, which: u32) -> String {
    // SAFETY: window milik thread ini.
    let context = unsafe { ImmGetContext(window) };
    if context.is_null() {
        return String::new();
    }
    // SAFETY: tanpa buffer, hasilnya panjang dalam byte.
    let bytes = unsafe { ImmGetCompositionStringW(context, which, null_mut(), 0) };
    let mut units = vec![0_u16; usize::try_from(bytes).unwrap_or(0) / 2];
    if !units.is_empty() {
        // SAFETY: buffer sepanjang `bytes`.
        unsafe {
            ImmGetCompositionStringW(context, which, units.as_mut_ptr().cast(), bytes as u32)
        };
    }
    // SAFETY: pasangan `ImmGetContext`.
    unsafe { ImmReleaseContext(window, context) };
    String::from_utf16_lossy(&units)
}

// `windows-sys` tidak memuat WinRT.
#[link(name = "runtimeobject")]
unsafe extern "system" {
    fn RoGetActivationFactory(class: *mut u8, iid: *const GUID, factory: *mut Object) -> i32;
    fn WindowsCreateString(text: *const u16, len: u32, string: *mut *mut u8) -> i32;
    fn WindowsDeleteString(string: *mut u8) -> i32;
}

const IID_INPUT_PANE_INTEROP: GUID = GUID::from_u128(0x75cf2c57_9195_4931_8332_f0b409e916af);
const IID_INPUT_PANE_2: GUID = GUID::from_u128(0x8a6b3f26_7090_4793_944c_c3f2cde26276);

/// Metode pertama sesudah `IInspectable`.
const FIRST_METHOD: usize = 6;

type Object = *mut *const usize;
type Release = unsafe extern "system" fn(Object) -> u32;
type GetForWindow = unsafe extern "system" fn(Object, HWND, *const GUID, *mut Object) -> i32;
type TryToggle = unsafe extern "system" fn(Object, *mut bool) -> i32;

/// Alamat metode ke-`index` di vtable `object`.
///
/// # Safety
/// `object` objek COM yang hidup dengan minimal `index + 1` metode.
unsafe fn method(object: Object, index: usize) -> *const () {
    // SAFETY: dijamin pemanggil.
    let table = unsafe { *object };
    // SAFETY: sama.
    let entry = unsafe { table.add(index) };
    // SAFETY: sama.
    let address = unsafe { *entry };
    address as *const ()
}

/// Menampilkan atau menyembunyikan keyboard layar Windows (`InputPane` WinRT). Windows
/// sendiri menolak kalau tidak ada layar sentuh.
pub(crate) fn soft_keyboard(window: HWND, show: bool) {
    let name: Vec<u16> = "Windows.UI.ViewManagement.InputPane"
        .encode_utf16()
        .collect();
    let mut class = null_mut();
    // SAFETY: `name` sepanjang yang disebut.
    if unsafe { WindowsCreateString(name.as_ptr(), name.len() as u32, &mut class) } < 0 {
        return;
    }
    let mut factory: Object = null_mut();
    // SAFETY: `factory` tempat hasil untuk interface yang diminta.
    let found = unsafe { RoGetActivationFactory(class, &IID_INPUT_PANE_INTEROP, &mut factory) };
    // SAFETY: string dari `WindowsCreateString`.
    unsafe { WindowsDeleteString(class) };
    if found < 0 || factory.is_null() {
        return;
    }
    let mut pane: Object = null_mut();
    // SAFETY: `IInputPaneInterop::GetForWindow` ada di posisi itu.
    let address = unsafe { method(factory, FIRST_METHOD) };
    // SAFETY: signaturenya sesuai `IInputPaneInterop`.
    let get: GetForWindow = unsafe { std::mem::transmute(address) };
    // SAFETY: argumen sesuai signaturenya.
    let got = unsafe { get(factory, window, &IID_INPUT_PANE_2, &mut pane) };
    if got >= 0 && !pane.is_null() {
        let index = FIRST_METHOD + usize::from(!show);
        // SAFETY: `IInputPane2`: `TryShow`, lalu `TryHide`.
        let address = unsafe { method(pane, index) };
        // SAFETY: signaturenya sesuai `IInputPane2`.
        let toggle: TryToggle = unsafe { std::mem::transmute(address) };
        let mut done = false;
        // SAFETY: `done` tempat hasil.
        unsafe { toggle(pane, &mut done) };
        // SAFETY: `Release` metode ketiga `IUnknown`.
        let address = unsafe { method(pane, 2) };
        // SAFETY: signaturenya sesuai `IUnknown`.
        let release: Release = unsafe { std::mem::transmute(address) };
        // SAFETY: referensi milik kita.
        unsafe { release(pane) };
    }
    // SAFETY: `Release` metode ketiga `IUnknown`.
    let address = unsafe { method(factory, 2) };
    // SAFETY: signaturenya sesuai `IUnknown`.
    let release: Release = unsafe { std::mem::transmute(address) };
    // SAFETY: referensi milik kita.
    unsafe { release(factory) };
}
