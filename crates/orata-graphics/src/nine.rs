//! Nine-patch: chunk `npTc` di dalam PNG menandai bagian yang boleh melar.

/// Isi `Res_png_9patch` yang dipakai. Semua angka di chunk big-endian.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NinePatch {
    /// Pasangan awal dan akhir bagian yang melar, dalam piksel gambar.
    pub x_divs: Vec<i32>,
    pub y_divs: Vec<i32>,
    /// Kiri, atas, kanan, bawah.
    pub padding: [i32; 4],
}

impl NinePatch {
    /// `None` kalau chunk terpotong atau pembaginya tidak naik.
    pub fn parse(chunk: &[u8]) -> Option<Self> {
        let int = |at: usize| Some(i32::from_be_bytes(chunk.get(at..at + 4)?.try_into().ok()?));
        let (x, y) = (usize::from(*chunk.get(1)?), usize::from(*chunk.get(2)?));
        let divs = |from: usize, count: usize| {
            let divs: Vec<i32> = (0..count)
                .map(|at| int(from + at * 4))
                .collect::<Option<_>>()?;
            let rising = divs.windows(2).all(|pair| pair[0] < pair[1]);
            (rising && divs.first().is_none_or(|&first| first >= 0)).then_some(divs)
        };
        // Header 32 byte: offset di dalamnya baru diisi saat dimuat, jadi diabaikan.
        let (left, right, top, bottom) = (int(12)?, int(16)?, int(20)?, int(24)?);
        Some(Self {
            x_divs: divs(32, x)?,
            y_divs: divs(32 + x * 4, y)?,
            padding: [left, top, right, bottom],
        })
    }

    /// Isi chunk `npTc` di dalam berkas PNG.
    pub fn chunk(png: &[u8]) -> Option<&[u8]> {
        let mut rest = png.strip_prefix(b"\x89PNG\r\n\x1a\n")?;
        loop {
            let length = u32::from_be_bytes(rest.get(..4)?.try_into().ok()?) as usize;
            let data = rest.get(8..8_usize.checked_add(length)?)?;
            if &rest[4..8] == b"npTc" {
                return Some(data);
            }
            // CRC 4 byte sesudah data.
            rest = rest.get(12_usize.checked_add(length)?..)?;
        }
    }
}
