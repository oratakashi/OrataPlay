//! Pemotongan baris untuk `android.graphics.text.LineBreaker`.

use unicode_linebreak::{BreakOpportunity, linebreaks};

/// Memotong `text` menjadi baris, masing-masing `(akhir, lebar)`. `widths` berisi lebar tiap
/// satuan UTF-16, dan `limit` memberi lebar maksimum baris ke-n.
///
/// Spasi di ujung baris ikut barisnya tetapi tidak dihitung lebarnya. Kata yang lebih lebar dari
/// satu baris dipotong di tengah.
///
/// shortcut: greedy seperti `BREAK_STRATEGY_SIMPLE`; `HIGH_QUALITY` dan `BALANCED` belum,
/// jadi titik potong paragraf panjang bisa berbeda dari Android.
pub(super) fn break_lines(
    text: &[u16],
    widths: &[f32],
    limit: impl Fn(usize) -> f32,
) -> Vec<(usize, f32)> {
    let text = String::from_utf16_lossy(text);
    // Posisi boleh potong dalam satuan UTF-16.
    let mut units = 0;
    let mut bytes = 0;
    let breaks: Vec<(usize, bool)> = linebreaks(&text)
        .map(|(at, kind)| {
            units += text[bytes..at].encode_utf16().count();
            bytes = at;
            (units, kind == BreakOpportunity::Mandatory)
        })
        .collect();
    let utf16: Vec<u16> = text.encode_utf16().collect();
    let width = |from: usize, to: usize| widths.iter().take(to).skip(from).sum::<f32>();
    // Lebar tanpa spasi dan baris baru di ujung.
    let visible = |from: usize, mut to: usize| {
        while to > from && matches!(utf16[to - 1], 0x20 | 0x09 | 0x0A | 0x0D | 0x3000) {
            to -= 1;
        }
        width(from, to)
    };

    let mut lines = Vec::new();
    let mut start = 0;
    let mut fits = None;
    let mut next = 0;
    while let Some(&(end, mandatory)) = breaks.get(next) {
        let max = limit(lines.len());
        if visible(start, end) <= max {
            fits = Some(end);
            next += 1;
            if !mandatory {
                continue;
            }
        } else if fits.is_none() {
            // Satu kata melebihi baris: ambil karakter sebanyak yang muat, minimal satu.
            let mut cut = start + 1;
            while cut < end && visible(start, cut + 1) <= max {
                cut += 1;
            }
            // Jangan membelah pasangan surrogate.
            if utf16
                .get(cut)
                .is_some_and(|unit| (0xDC00..0xE000).contains(unit))
            {
                cut += 1;
            }
            fits = Some(cut);
            if cut >= end {
                next += 1;
            }
        }
        if let Some(cut) = fits.take() {
            lines.push((cut, visible(start, cut)));
            start = cut;
        }
    }
    if let Some(cut) = fits {
        lines.push((cut, visible(start, cut)));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::break_lines;

    /// Setiap satuan selebar 1.
    fn lines(text: &str, max: f32) -> Vec<(usize, f32)> {
        let units: Vec<u16> = text.encode_utf16().collect();
        break_lines(&units, &vec![1.0; units.len()], |_| max)
    }

    #[test]
    fn breaks_between_words_and_inside_long_ones() {
        assert_eq!(lines("satu dua tiga", 8.0), [(9, 8.0), (13, 4.0)]);
        assert_eq!(lines("a\nbb", 8.0), [(2, 1.0), (4, 2.0)]);
        assert_eq!(
            lines("abcdefg hi", 3.0),
            [(3, 3.0), (6, 3.0), (8, 1.0), (10, 2.0)]
        );
        assert_eq!(lines("", 3.0), []);
        assert_eq!(lines("ab", 0.0), [(1, 1.0), (2, 1.0)]);
    }
}
