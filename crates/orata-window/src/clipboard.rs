//! Teks di clipboard Windows (`CF_UNICODETEXT`). Dipakai broker, yang memutuskan siapa boleh.
//!
//! shortcut: hanya teks polos. `CF_HTML`, gambar, dan URI menunggu content provider.

use std::io;
use std::ptr::null_mut;
use std::time::Duration;

use orata_ipc::CLIPBOARD_LIMIT;
use windows_sys::Win32::Foundation::GlobalFree;
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber, OpenClipboard,
    SetClipboardData,
};
use windows_sys::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows_sys::Win32::System::Ole::CF_UNICODETEXT;

/// Nomor urut clipboard dan teksnya, kalau ada. Teks di atas [`CLIPBOARD_LIMIT`] ditolak.
///
/// shortcut: program pemilik yang menunda pembuatan datanya menahan pemanggil.
pub fn read() -> io::Result<(u32, Option<String>)> {
    let _open = Open::new()?;
    // SAFETY: tanpa argumen.
    let sequence = unsafe { GetClipboardSequenceNumber() };
    // SAFETY: clipboard sedang terbuka. Handle-nya milik clipboard.
    let data = unsafe { GetClipboardData(CF_UNICODETEXT.into()) };
    if data.is_null() {
        return Ok((sequence, None));
    }
    // SAFETY: handle memori global dari clipboard.
    let length = unsafe { GlobalSize(data) } / 2;
    // SAFETY: sama seperti di atas.
    let pointer = unsafe { GlobalLock(data) }.cast::<u16>();
    if pointer.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `length` unit ada di memori yang terkunci itu.
    let text = decode(unsafe { std::slice::from_raw_parts(pointer, length) });
    // SAFETY: pasangan `GlobalLock`.
    unsafe { GlobalUnlock(data) };
    Ok((sequence, Some(text?)))
}

/// Mengganti isi clipboard, `None` mengosongkannya. Mengembalikan nomor urut sesudahnya.
pub fn write(text: Option<&str>) -> io::Result<u32> {
    // Semua disiapkan dulu, supaya teks yang ditolak tidak mengosongkan clipboard.
    let units = text.map(encode).transpose()?;
    {
        let _open = Open::new()?;
        // SAFETY: clipboard sedang terbuka.
        if unsafe { EmptyClipboard() } == 0 {
            return Err(io::Error::last_os_error());
        }
        if let Some(units) = units {
            put(&units)?;
        }
    }
    // SAFETY: tanpa argumen.
    Ok(unsafe { GetClipboardSequenceNumber() })
}

fn put(units: &[u16]) -> io::Result<()> {
    // SAFETY: tanpa pointer.
    let data = unsafe { GlobalAlloc(GMEM_MOVEABLE, size_of_val(units)) };
    if data.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: handle yang baru dialokasikan.
    let pointer = unsafe { GlobalLock(data) }.cast::<u16>();
    if !pointer.is_null() {
        // SAFETY: alokasinya sepanjang `units`.
        unsafe { pointer.copy_from_nonoverlapping(units.as_ptr(), units.len()) };
        // SAFETY: pasangan `GlobalLock`.
        unsafe { GlobalUnlock(data) };
        // SAFETY: clipboard terbuka; kalau berhasil, memorinya menjadi milik sistem.
        if !unsafe { SetClipboardData(CF_UNICODETEXT.into(), data) }.is_null() {
            return Ok(());
        }
    }
    let error = io::Error::last_os_error();
    // SAFETY: masih milik kita.
    unsafe { GlobalFree(data) };
    Err(error)
}

fn too_large() -> io::Error {
    io::Error::other("teks clipboard terlalu besar")
}

/// Teks Android menjadi UTF-16 dengan akhir baris Windows dan nol penutup.
fn encode(text: &str) -> io::Result<Vec<u16>> {
    if text.len() > CLIPBOARD_LIMIT {
        return Err(too_large());
    }
    let text = text.replace("\r\n", "\n").replace('\n', "\r\n");
    Ok(text.encode_utf16().chain([0]).collect())
}

/// Kebalikan [`encode`]. Berhenti di nol pertama.
fn decode(units: &[u16]) -> io::Result<String> {
    let end = units.iter().position(|&unit| unit == 0);
    let units = &units[..end.unwrap_or(units.len())];
    // Tiap unit paling sedikit satu byte, dan CRLF dua unit: di atas ini pasti kebesaran.
    if units.len() > 2 * CLIPBOARD_LIMIT {
        return Err(too_large());
    }
    let text = String::from_utf16_lossy(units).replace("\r\n", "\n");
    if text.len() > CLIPBOARD_LIMIT {
        return Err(too_large());
    }
    Ok(text)
}

/// Clipboard yang sedang kita buka.
struct Open;

impl Open {
    fn new() -> io::Result<Self> {
        // Program lain bisa sedang membukanya sebentar.
        for _ in 0..10 {
            // SAFETY: tanpa window pemilik.
            if unsafe { OpenClipboard(null_mut()) } != 0 {
                return Ok(Self);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        Err(io::Error::last_os_error())
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: dibuka oleh `new`.
        unsafe { CloseClipboard() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limit_and_line_endings() {
        let full = "a".repeat(CLIPBOARD_LIMIT);
        assert_eq!(decode(&encode(&full).unwrap()).unwrap(), full);
        assert!(encode(&format!("{full}a")).is_err());
        let units: Vec<u16> = format!("{full}a").encode_utf16().collect();
        assert!(decode(&units).is_err());
        // Batas dihitung dalam byte UTF-8, bukan unit UTF-16.
        let wide: Vec<u16> = "é".repeat(CLIPBOARD_LIMIT / 2 + 1).encode_utf16().collect();
        assert!(decode(&wide).is_err());
        let units = encode("a\nb\r\nc").unwrap();
        assert_eq!(String::from_utf16_lossy(&units), "a\r\nb\r\nc\0");
        assert_eq!(decode(&units).unwrap(), "a\nb\nc");
    }
}
