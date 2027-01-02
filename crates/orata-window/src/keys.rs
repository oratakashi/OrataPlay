//! Virtual-key Windows menjadi `KeyEvent.KEYCODE_*`.

/// `None` untuk tombol yang dibiarkan ke Windows, misalnya volume. `scan` dan `extended`
/// membedakan sisi kiri dan kanan, serta Enter numpad.
pub(crate) fn android(key: u16, scan: u16, extended: bool) -> Option<i32> {
    // Scan code Shift kanan.
    const RIGHT_SHIFT: u16 = 0x36;
    Some(match key {
        // A sampai Z, dan 0 sampai 9 di baris atas.
        0x41..=0x5A => i32::from(key) - 0x41 + 29,
        0x30..=0x39 => i32::from(key) - 0x30 + 7,
        // F1 sampai F12.
        0x70..=0x7B => i32::from(key) - 0x70 + 131,
        0x08 => 67,
        0x09 => 61,
        0x0D if extended => 160,
        0x0D => 66,
        0x10 if scan == RIGHT_SHIFT => 60,
        0x10 => 59,
        0x11 if extended => 114,
        0x11 => 113,
        0x12 if extended => 58,
        0x12 => 57,
        0x13 => 121,
        0x14 => 115,
        0x1B => 111,
        0x20 => 62,
        0x21 => 92,
        0x22 => 93,
        0x23 => 123,
        0x24 => 122,
        0x25 => 21,
        0x26 => 19,
        0x27 => 22,
        0x28 => 20,
        0x2C => 120,
        0x2D => 124,
        0x2E => 112,
        // Tombol Windows kiri dan kanan, lalu tombol menu.
        0x5B => 117,
        0x5C => 118,
        0x5D => 82,
        // Numpad 0 sampai 9, lalu operatornya.
        0x60..=0x69 => i32::from(key) - 0x60 + 144,
        0x6A => 155,
        0x6B => 157,
        0x6D => 156,
        0x6E => 158,
        0x6F => 154,
        0x90 => 143,
        0x91 => 116,
        // Back di browser, dan tombol media.
        0xA6 => 4,
        0xB0 => 87,
        0xB1 => 88,
        0xB2 => 86,
        0xB3 => 85,
        // Tanda baca, menurut posisinya di layout US.
        0xBA => 74,
        0xBB => 70,
        0xBC => 55,
        0xBD => 69,
        0xBE => 56,
        0xBF => 76,
        0xC0 => 68,
        0xDB => 71,
        0xDC => 73,
        0xDD => 72,
        0xDE => 75,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::android;

    #[test]
    fn virtual_keys_map_to_android_codes() {
        // `KEYCODE_A`, `KEYCODE_Z`, `KEYCODE_0`, `KEYCODE_F12`, `KEYCODE_DEL`.
        assert_eq!(
            [0x41, 0x5A, 0x30, 0x7B, 0x08, 0xBA, 0x69].map(|key| android(key, 0, false)),
            [29, 54, 7, 142, 67, 74, 153].map(Some)
        );
        assert_eq!(android(0x10, 0x36, false), Some(60));
        assert_eq!(android(0x0D, 0x1C, true), Some(160));
        // Volume naik tetap milik Windows.
        assert_eq!(android(0xAF, 0, true), None);
    }
}
