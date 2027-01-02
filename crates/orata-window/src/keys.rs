//! Virtual-key Windows menjadi `KeyEvent.KEYCODE_*`.

/// `None` untuk tombol yang belum dipakai.
pub(crate) fn android(key: u16) -> Option<i32> {
    Some(match key {
        // A sampai Z, dan 0 sampai 9 di baris atas.
        0x41..=0x5A => i32::from(key) - 0x41 + 29,
        0x30..=0x39 => i32::from(key) - 0x30 + 7,
        // F1 sampai F12.
        0x70..=0x7B => i32::from(key) - 0x70 + 131,
        0x08 => 67,
        0x09 => 61,
        0x0D => 66,
        0x10 => 59,
        0x11 => 113,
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
        0x2E => 112,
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
            [0x41, 0x5A, 0x30, 0x7B, 0x08].map(android),
            [29, 54, 7, 142, 67].map(Some)
        );
        assert_eq!(android(0x5B), None);
    }
}
