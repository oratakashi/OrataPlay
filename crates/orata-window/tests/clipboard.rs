//! Clipboard sungguhan, di window station sendiri: tiap station punya clipboard terpisah,
//! jadi clipboard pengguna tidak tersentuh.

#![cfg(windows)]

use orata_window::clipboard;
use windows_sys::Win32::System::StationsAndDesktops::{
    CreateWindowStationW, SetProcessWindowStation,
};

#[test]
fn round_trip() {
    /// `WINSTA_ALL_ACCESS`.
    const ALL: u32 = 0x37F;
    // SAFETY: tanpa nama dan atribut keamanan.
    let station = unsafe { CreateWindowStationW(std::ptr::null(), 0, ALL, std::ptr::null()) };
    assert!(!station.is_null(), "{}", std::io::Error::last_os_error());
    // Wajib berhasil sebelum menulis apa pun.
    // SAFETY: handle station yang baru dibuat. Proses tes ini hanya berisi satu tes.
    assert_ne!(unsafe { SetProcessWindowStation(station) }, 0);

    let written = clipboard::write(Some("halo\ndunia é 🙂")).unwrap();
    let (sequence, text) = clipboard::read().unwrap();
    assert_eq!(sequence, written);
    assert_eq!(text.as_deref(), Some("halo\ndunia é 🙂"));

    // Teks yang ditolak tidak mengosongkan clipboard.
    let large = "a".repeat(orata_ipc::CLIPBOARD_LIMIT + 1);
    assert!(clipboard::write(Some(&large)).is_err());
    assert_eq!(clipboard::read().unwrap(), (sequence, text));

    let cleared = clipboard::write(None).unwrap();
    assert_ne!(cleared, written);
    assert_eq!(clipboard::read().unwrap(), (cleared, None));
}
