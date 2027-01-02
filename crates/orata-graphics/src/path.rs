//! `android.graphics.Path` di atas Skia.

use skia_safe::{PathBuilder, Point, Rect};

#[derive(Clone, Default)]
pub struct Path(pub(crate) PathBuilder);

impl Path {
    /// Dari data path SVG, seperti `android:pathData`. `None` kalau tidak bisa dibaca.
    pub fn from_svg(data: &str) -> Option<Self> {
        let path = skia_safe::Path::from_svg(data)?;
        Some(Self(PathBuilder::new_path(&path)))
    }

    /// Kotak pembatas: kiri, atas, kanan, bawah.
    pub fn bounds(&self) -> [f32; 4] {
        let bounds = *self.0.snapshot().bounds();
        [bounds.left, bounds.top, bounds.right, bounds.bottom]
    }

    pub fn reset(&mut self) {
        self.0 = PathBuilder::default();
    }

    pub fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to((x, y));
    }

    pub fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to((x, y));
    }

    pub fn quad_to(&mut self, [x1, y1, x2, y2]: [f32; 4]) {
        self.0.quad_to(Point::new(x1, y1), Point::new(x2, y2));
    }

    pub fn cubic_to(&mut self, [x1, y1, x2, y2, x3, y3]: [f32; 6]) {
        self.0
            .cubic_to(Point::new(x1, y1), Point::new(x2, y2), Point::new(x3, y3));
    }

    pub fn close(&mut self) {
        self.0.close();
    }

    pub fn add_rect(&mut self, [left, top, right, bottom]: [f32; 4]) {
        self.0
            .add_rect(Rect::new(left, top, right, bottom), None, None);
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
