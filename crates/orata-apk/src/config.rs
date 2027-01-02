//! `ResTable_config`: konfigurasi sebuah resource, dan aturan memilih yang paling cocok.
//! Urutan aturannya mengikuti `match` dan `isBetterThan` di `ResourceTypes.cpp` (AOSP).
//!
//! shortcut: tanpa data CLDR. Script hanya dibandingkan kalau tertulis di kedua sisi, dan
//! urutan region adalah sama persis, tanpa region, lalu region lain.

const DENSITY_MEDIUM: u16 = 160;
const DENSITY_ANY: u16 = 0xfffe;

const MASK_SIZE: u8 = 0x0f;
const SIZE_NORMAL: u8 = 2;
const MASK_LONG: u8 = 0x30;
const MASK_LAYOUT_DIRECTION: u8 = 0xc0;
const MASK_UI_TYPE: u8 = 0x0f;
const MASK_NIGHT: u8 = 0x30;
const MASK_ROUND: u8 = 0x03;
const MASK_GAMUT: u8 = 0x03;
const MASK_HDR: u8 = 0x0c;
const MASK_KEYS_HIDDEN: u8 = 0x03;
const MASK_NAV_HIDDEN: u8 = 0x0c;
const KEYS_HIDDEN_NO: u8 = 1;
const KEYS_HIDDEN_SOFT: u8 = 3;

/// Nol berarti "apa saja". Dipakai untuk resource maupun perangkat.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Config {
    pub mcc: u16,
    pub mnc: u16,
    /// Dua huruf ISO 639, atau bentuk padat untuk tiga huruf.
    pub language: [u8; 2],
    pub country: [u8; 2],
    pub orientation: u8,
    pub touchscreen: u8,
    pub density: u16,
    pub keyboard: u8,
    pub navigation: u8,
    pub input_flags: u8,
    pub grammatical_gender: u8,
    pub screen_width: u16,
    pub screen_height: u16,
    pub sdk: u16,
    pub minor: u16,
    pub screen_layout: u8,
    pub ui_mode: u8,
    pub smallest_width_dp: u16,
    pub width_dp: u16,
    pub height_dp: u16,
    pub script: [u8; 4],
    pub variant: [u8; 8],
    pub screen_layout2: u8,
    pub color_mode: u8,
}

/// Nilai field yang dibatasi `mask` harus kosong atau sama.
fn same(mine: u8, theirs: u8, mask: u8) -> bool {
    mine & mask == 0 || mine & mask == theirs & mask
}

fn same_or_any<T: PartialEq + Default>(mine: T, theirs: T) -> bool {
    mine == T::default() || mine == theirs
}

impl Config {
    /// Struktur yang lebih pendek dari versi lama diisi nol.
    pub(crate) fn parse(data: &[u8]) -> Self {
        let mut raw = [0u8; 52];
        let length = data.len().min(raw.len());
        raw[..length].copy_from_slice(&data[..length]);
        let half = |at: usize| u16::from_le_bytes([raw[at], raw[at + 1]]);
        let mut config = Self {
            mcc: half(4),
            mnc: half(6),
            language: [raw[8], raw[9]],
            country: [raw[10], raw[11]],
            orientation: raw[12],
            touchscreen: raw[13],
            density: half(14),
            keyboard: raw[16],
            navigation: raw[17],
            input_flags: raw[18],
            grammatical_gender: raw[19],
            screen_width: half(20),
            screen_height: half(22),
            sdk: half(24),
            minor: half(26),
            screen_layout: raw[28],
            ui_mode: raw[29],
            smallest_width_dp: half(30),
            width_dp: half(32),
            height_dp: half(34),
            screen_layout2: raw[48],
            color_mode: raw[49],
            ..Self::default()
        };
        config.script.copy_from_slice(&raw[36..40]);
        config.variant.copy_from_slice(&raw[40..48]);
        config
    }

    fn has_locale(&self) -> bool {
        self.language != [0; 2] || self.country != [0; 2]
    }

    /// Apakah resource dengan konfigurasi ini boleh dipakai di `device`.
    pub fn matches(&self, device: &Config) -> bool {
        let language = self.language == device.language
            || matches!(
                (&self.language, &device.language),
                (b"tl", &[0xad, 0x05]) | (&[0xad, 0x05], b"tl")
            );
        let script =
            self.script == [0; 4] || device.script == [0; 4] || self.script == device.script;
        let keys = self.input_flags & MASK_KEYS_HIDDEN;
        let device_keys = device.input_flags & MASK_KEYS_HIDDEN;
        same_or_any(self.mcc, device.mcc)
            && same_or_any(self.mnc, device.mnc)
            && (!self.has_locale() || language && script)
            && same_or_any(self.grammatical_gender, device.grammatical_gender)
            && same(self.screen_layout, device.screen_layout, MASK_LAYOUT_DIRECTION)
            && self.screen_layout & MASK_SIZE <= device.screen_layout & MASK_SIZE
            && same(self.screen_layout, device.screen_layout, MASK_LONG)
            && same(self.ui_mode, device.ui_mode, MASK_UI_TYPE)
            && same(self.ui_mode, device.ui_mode, MASK_NIGHT)
            && self.smallest_width_dp <= device.smallest_width_dp
            && same(self.screen_layout2, device.screen_layout2, MASK_ROUND)
            && same(self.color_mode, device.color_mode, MASK_HDR)
            && same(self.color_mode, device.color_mode, MASK_GAMUT)
            && self.width_dp <= device.width_dp
            && self.height_dp <= device.height_dp
            && same_or_any(self.orientation, device.orientation)
            && same_or_any(self.touchscreen, device.touchscreen)
            // `keysNo` juga cocok dengan perangkat yang hanya punya keyboard layar.
            && (keys == 0
                || keys == device_keys
                || keys == KEYS_HIDDEN_NO && device_keys == KEYS_HIDDEN_SOFT)
            && same(self.input_flags, device.input_flags, MASK_NAV_HIDDEN)
            && same_or_any(self.keyboard, device.keyboard)
            && same_or_any(self.navigation, device.navigation)
            && self.screen_width <= device.screen_width
            && self.screen_height <= device.screen_height
            && self.sdk <= device.sdk
            && same_or_any(self.minor, device.minor)
    }

    /// Apakah `self` lebih cocok daripada `other`. Keduanya sudah lolos [`Config::matches`].
    pub fn is_better_than(&self, other: &Config, device: &Config) -> bool {
        // Field yang membedakan keduanya dan diminta perangkat: yang terisi menang.
        macro_rules! prefer {
            ($field:ident) => {
                if self.$field != other.$field && device.$field != Default::default() {
                    return self.$field > other.$field;
                }
            };
            ($field:ident, $mask:expr) => {
                if (self.$field ^ other.$field) & $mask != 0 && device.$field & $mask != 0 {
                    return self.$field & $mask > other.$field & $mask;
                }
            };
        }
        prefer!(mcc);
        prefer!(mnc);
        if device.has_locale() && self.locale_is_better(other, device) {
            return true;
        }
        prefer!(grammatical_gender);
        prefer!(screen_layout, MASK_LAYOUT_DIRECTION);
        if self.smallest_width_dp != other.smallest_width_dp {
            return self.smallest_width_dp > other.smallest_width_dp;
        }
        // Selisih terkecil terhadap perangkat; yang tidak mengisi selisihnya paling besar.
        let distance = |wanted: u16, have: u16| {
            if wanted == 0 {
                0
            } else {
                i32::from(wanted) - i32::from(have)
            }
        };
        let dp = |c: &Config| {
            distance(device.width_dp, c.width_dp) + distance(device.height_dp, c.height_dp)
        };
        if dp(self) != dp(other) {
            return dp(self) < dp(other);
        }
        if (self.screen_layout ^ other.screen_layout) & MASK_SIZE != 0
            && device.screen_layout & MASK_SIZE != 0
        {
            let mine = self.screen_layout & MASK_SIZE;
            let mut fixed = (mine, other.screen_layout & MASK_SIZE);
            // Tanpa ukuran dianggap `normal`, kalau perangkatnya minimal `normal`.
            if device.screen_layout & MASK_SIZE >= SIZE_NORMAL {
                let normal = |v| if v == 0 { SIZE_NORMAL } else { v };
                fixed = (normal(fixed.0), normal(fixed.1));
            }
            return if fixed.0 == fixed.1 {
                mine != 0
            } else {
                fixed.0 > fixed.1
            };
        }
        prefer!(screen_layout, MASK_LONG);
        prefer!(screen_layout2, MASK_ROUND);
        prefer!(color_mode, MASK_GAMUT);
        prefer!(color_mode, MASK_HDR);
        prefer!(orientation);
        prefer!(ui_mode, MASK_UI_TYPE);
        prefer!(ui_mode, MASK_NIGHT);
        if self.density != other.density {
            return density_is_better(self.density, other.density, device.density);
        }
        prefer!(touchscreen);
        let keys = self.input_flags & MASK_KEYS_HIDDEN;
        let other_keys = other.input_flags & MASK_KEYS_HIDDEN;
        let wanted = device.input_flags & MASK_KEYS_HIDDEN;
        if keys != other_keys && wanted != 0 {
            if keys == 0 || other_keys == 0 {
                return other_keys == 0;
            }
            if wanted == keys || wanted == other_keys {
                return wanted == keys;
            }
        }
        prefer!(input_flags, MASK_NAV_HIDDEN);
        prefer!(keyboard);
        prefer!(navigation);
        let pixels = |c: &Config| {
            distance(device.screen_width, c.screen_width)
                + distance(device.screen_height, c.screen_height)
        };
        if pixels(self) != pixels(other) {
            return pixels(self) < pixels(other);
        }
        if device.sdk != 0 && self.sdk != other.sdk {
            return self.sdk > other.sdk;
        }
        device.sdk != 0 && self.minor > other.minor
    }

    fn locale_is_better(&self, other: &Config, device: &Config) -> bool {
        if !self.has_locale() && !other.has_locale() {
            return false;
        }
        if self.language != other.language {
            // Hanya salah satu yang berbahasa. Untuk en-US, resource tanpa bahasa adalah
            // tempat teks Amerika biasanya ditaruh.
            if &device.language == b"en" && &device.country == b"US" {
                let american = |c: &Config| c.country == [0; 2] || &c.country == b"US";
                return if self.language != [0; 2] {
                    american(self)
                } else {
                    !american(other)
                };
            }
            return self.language != [0; 2];
        }
        let region = |c: &Config| match c.country {
            country if country == device.country => 2,
            [0, 0] => 1,
            _ => 0,
        };
        if region(self) != region(other) {
            return region(self) > region(other);
        }
        self.variant == device.variant && other.variant != device.variant
    }
}

/// Memperkecil lebih baik daripada memperbesar.
fn density_is_better(mine: u16, theirs: u16, wanted: u16) -> bool {
    let bucket = |d| if d == 0 { DENSITY_MEDIUM } else { d };
    let (mine, theirs) = (bucket(mine), bucket(theirs));
    if mine == DENSITY_ANY || theirs == DENSITY_ANY {
        return mine == DENSITY_ANY;
    }
    let wanted = match wanted {
        0 | DENSITY_ANY => DENSITY_MEDIUM,
        other => other,
    };
    let (low, high) = (mine.min(theirs), mine.max(theirs));
    let pick_high = high == wanted || low < wanted;
    (mine == high) == pick_high
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn density_prefers_scaling_down() {
        let density = |density| Config {
            density,
            ..Config::default()
        };
        let best = |wanted: u16| {
            let device = density(wanted);
            [0, 240, 480]
                .map(density)
                .into_iter()
                .reduce(|best, next| {
                    if next.is_better_than(&best, &device) {
                        next
                    } else {
                        best
                    }
                })
                .unwrap()
                .density
        };
        assert_eq!(best(160), 0);
        assert_eq!(best(320), 480);
        assert_eq!(best(640), 480);
    }

    #[test]
    fn american_english_prefers_the_default_over_british() {
        let locale = |language: &[u8; 2], country: &[u8; 2]| Config {
            language: *language,
            country: *country,
            ..Config::default()
        };
        let device = locale(b"en", b"US");
        let british = locale(b"en", b"GB");
        let default = Config::default();
        assert!(british.matches(&device));
        assert!(default.is_better_than(&british, &device));
        assert!(!british.is_better_than(&default, &device));
    }
}
