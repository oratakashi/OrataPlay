//! Gambar 2D di balik tipe milik sendiri (PRD bagian 3): di luar crate ini tidak ada tipe Skia.

#![forbid(unsafe_code)]

use skia_safe::{AlphaType, BlendMode, Color, ColorType, ImageInfo, Paint, Rect, surfaces};

/// Warna ARGB tanpa premultiply, seperti `android.graphics.Color`.
pub type Argb = u32;

/// Ukuran bitmap terbesar. Nilainya datang dari aplikasi.
const LIMIT: usize = 256 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blend {
    Clear,
    Src,
    SrcOver,
}

impl Blend {
    fn skia(self) -> BlendMode {
        match self {
            Self::Clear => BlendMode::Clear,
            Self::Src => BlendMode::Src,
            Self::SrcOver => BlendMode::SrcOver,
        }
    }
}

/// Bitmap RGBA premultiplied di memori, seperti `ARGB_8888` Android. Skia hanya meminjam
/// piksel selama menggambar, jadi nilainya bisa dipindah antar thread.
pub struct Bitmap {
    width: i32,
    height: i32,
    pixels: Vec<u8>,
}

impl Bitmap {
    /// `None` kalau ukurannya nol, negatif, atau terlalu besar.
    pub fn new(width: i32, height: i32) -> Option<Self> {
        if width <= 0 || height <= 0 {
            return None;
        }
        let size = (width as usize)
            .checked_mul(height as usize)?
            .checked_mul(4)
            .filter(|&size| size <= LIMIT)?;
        let mut pixels = Vec::new();
        pixels.try_reserve_exact(size).ok()?;
        pixels.resize(size, 0);
        Some(Self {
            width,
            height,
            pixels,
        })
    }

    fn draw(&mut self, draw: impl FnOnce(&skia_safe::Canvas)) {
        let info = info(
            (self.width, self.height),
            ColorType::RGBA8888,
            AlphaType::Premul,
        );
        let row = self.width as usize * 4;
        if let Some(mut surface) = surfaces::wrap_pixels(&info, &mut self.pixels, row, None) {
            draw(surface.canvas());
        }
    }

    /// Mengisi seluruh bitmap.
    pub fn draw_color(&mut self, color: Argb, blend: Blend) {
        let mut paint = Paint::default();
        paint
            .set_color(Color::new(color))
            .set_blend_mode(blend.skia());
        self.draw(|canvas| {
            canvas.draw_paint(&paint);
        });
    }

    /// `rect` berurutan kiri, atas, kanan, bawah.
    pub fn fill_rect(&mut self, [left, top, right, bottom]: [f32; 4], color: Argb, smooth: bool) {
        let mut paint = Paint::default();
        paint.set_color(Color::new(color)).set_anti_alias(smooth);
        let rect = Rect::new(left, top, right, bottom);
        self.draw(|canvas| {
            canvas.draw_rect(rect, &paint);
        });
    }

    /// Warna satu titik, tanpa premultiply. `None` kalau di luar bitmap.
    pub fn pixel(&mut self, x: i32, y: i32) -> Option<Argb> {
        let info = info(
            (self.width, self.height),
            ColorType::RGBA8888,
            AlphaType::Premul,
        );
        let one = self::info((1, 1), ColorType::BGRA8888, AlphaType::Unpremul);
        let row = self.width as usize * 4;
        let mut surface = surfaces::wrap_pixels(&info, &mut self.pixels, row, None)?;
        let mut bytes = [0; 4];
        surface
            .read_pixels(&one, &mut bytes, 4, (x, y))
            .then(|| u32::from_le_bytes(bytes))
    }
}

fn info(size: (i32, i32), color: ColorType, alpha: AlphaType) -> ImageInfo {
    ImageInfo::new(size, color, alpha, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rect_covers_only_its_area() {
        let mut bitmap = Bitmap::new(4, 4).unwrap();
        bitmap.draw_color(0xFF00_00FF, Blend::SrcOver);
        bitmap.fill_rect([1.0, 1.0, 3.0, 3.0], 0x80FF_0000, true);
        assert_eq!(bitmap.pixel(0, 0), Some(0xFF00_00FF));
        assert_eq!(bitmap.pixel(2, 2), Some(0xFF80_007F));
        assert_eq!(bitmap.pixel(4, 0), None);
        bitmap.draw_color(0, Blend::Clear);
        assert_eq!(bitmap.pixel(2, 2), Some(0));
        assert!(Bitmap::new(0, 1).is_none());
        assert!(Bitmap::new(1 << 20, 1 << 20).is_none());
    }
}
