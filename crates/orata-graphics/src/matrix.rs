//! Matriks 3x3 `android.graphics.Matrix`, dengan hitungan Skia.

/// Sembilan nilai baris demi baris, urutan yang sama dengan `Matrix.getValues` Android.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matrix(pub [f32; 9]);

impl Default for Matrix {
    fn default() -> Self {
        Self([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0])
    }
}

impl Matrix {
    pub fn translate(x: f32, y: f32) -> Self {
        Self([1.0, 0.0, x, 0.0, 1.0, y, 0.0, 0.0, 1.0])
    }

    /// Skala `(x, y)` dengan titik `(px, py)` tetap di tempat.
    pub fn scale(x: f32, y: f32, px: f32, py: f32) -> Self {
        Self([x, 0.0, px - x * px, 0.0, y, py - y * py, 0.0, 0.0, 1.0])
    }

    /// Putaran searah jarum jam, dalam derajat, mengelilingi `(px, py)`.
    pub fn rotate(degrees: f32, px: f32, py: f32) -> Self {
        Self::from_skia(skia_safe::Matrix::rotate_deg_pivot(degrees, (px, py)))
    }

    /// `self * other`: `other` diterapkan lebih dulu pada titik.
    pub fn times(self, other: Self) -> Self {
        Self::from_skia(skia_safe::Matrix::concat(&self.skia(), &other.skia()))
    }

    /// Matriks yang memetakan `source` ke `target`, masing-masing kiri, atas, kanan, bawah.
    /// `fit`: 0 isi penuh, 1 awal, 2 tengah, 3 akhir. `None` kalau `source` kosong.
    pub fn rect_to_rect(source: [f32; 4], target: [f32; 4], fit: u32) -> Option<Self> {
        use skia_safe::matrix::ScaleToFit;
        let fit = match fit {
            0 => ScaleToFit::Fill,
            1 => ScaleToFit::Start,
            2 => ScaleToFit::Center,
            3 => ScaleToFit::End,
            _ => return None,
        };
        let rect = |[l, t, r, b]: [f32; 4]| skia_safe::Rect::new(l, t, r, b);
        skia_safe::Matrix::rect_2_rect(rect(source), rect(target), fit).map(Self::from_skia)
    }

    pub(crate) fn skia(self) -> skia_safe::Matrix {
        let [a, b, c, d, e, f, g, h, i] = self.0;
        skia_safe::Matrix::new_all(a, b, c, d, e, f, g, h, i)
    }

    fn from_skia(matrix: skia_safe::Matrix) -> Self {
        let mut values = [0.0; 9];
        matrix.get_9(&mut values);
        Self(values)
    }
}
