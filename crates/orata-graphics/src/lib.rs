//! Gambar 2D di balik tipe milik sendiri (PRD bagian 3): di luar crate ini tidak ada tipe Skia.

#![forbid(unsafe_code)]

mod matrix;
mod nine;
mod path;

use std::cell::RefCell;

pub use matrix::Matrix;
pub use nine::NinePatch;
pub use path::Path;

use skia_safe::QuickReject;
use skia_safe::{
    AlphaType, BlendMode, ClipOp, Color, ColorType, Data, FontHinting, FontMgr, ImageInfo, Paint,
    Rect, Typeface, surfaces,
};

/// Warna ARGB tanpa premultiply, seperti `android.graphics.Color`.
pub type Argb = u32;

/// Ukuran bitmap terbesar. Nilainya datang dari aplikasi.
const LIMIT: usize = 256 << 20;

#[derive(Debug, Clone, Copy, Default)]
pub struct Metrics {
    pub top: f32,
    pub ascent: f32,
    pub descent: f32,
    pub bottom: f32,
    pub leading: f32,
}

/// Isi satu berkas font. Skia memprosesnya sekali per thread.
pub struct Font {
    data: Vec<u8>,
    face: u64,
}

thread_local! {
    /// `Typeface` Skia tidak boleh pindah thread, jadi disimpan di sini menurut isi font.
    static FACES: RefCell<Vec<(u64, Typeface)>> = const { RefCell::new(Vec::new()) };
}

impl Font {
    /// `None` kalau berkasnya bukan font yang dikenal Skia.
    pub fn new(data: Vec<u8>) -> Option<Self> {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let face = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let font = Self { data, face };
        font.typeface().map(|_| font)
    }

    fn typeface(&self) -> Option<Typeface> {
        FACES.with_borrow_mut(|faces| {
            if let Some((_, face)) = faces.iter().find(|(id, _)| *id == self.face) {
                return Some(face.clone());
            }
            let face = FontMgr::new().new_from_data(Data::new_copy(&self.data), None)?;
            faces.push((self.face, face.clone()));
            Some(face)
        })
    }

    /// Ukuran seperti Android: tanpa hinting, metrik linear.
    fn sized(&self, size: f32) -> Option<skia_safe::Font> {
        let mut font = skia_safe::Font::from_typeface(self.typeface()?, size);
        font.set_subpixel(true)
            .set_linear_metrics(true)
            .set_hinting(FontHinting::None);
        Some(font)
    }

    /// Metrik vertikal untuk ukuran `size`, relatif terhadap garis dasar (ke atas negatif).
    ///
    /// Dari tabel `hhea` dan `head`, seperti Android. DirectWrite memberi `ascent` dan
    /// `descent` dari `OS/2`, yang lebih tinggi.
    pub fn metrics(&self, size: f32) -> Metrics {
        let read = || {
            let face = self.typeface()?;
            let per_em = f32::from(u16::try_from(face.units_per_em()?).ok()?);
            // `hhea`: ascender, descender, lineGap di offset 4. `head`: yMin di 38, yMax di 42.
            let mut hhea = [0; 10];
            let mut head = [0; 44];
            let table = |tag: &[u8; 4], into: &mut [u8]| {
                face.get_table_data(u32::from_be_bytes(*tag), into) == into.len()
            };
            if !table(b"hhea", &mut hhea) || !table(b"head", &mut head) {
                return None;
            }
            let scaled = |table: &[u8], at: usize| {
                f32::from(i16::from_be_bytes([table[at], table[at + 1]])) * size / per_em
            };
            Some(Metrics {
                top: -scaled(&head, 42),
                ascent: -scaled(&hhea, 4),
                descent: -scaled(&hhea, 6),
                bottom: -scaled(&head, 38),
                leading: scaled(&hhea, 8),
            })
        };
        read().unwrap_or_default()
    }

    /// Batas tinta `text` (kiri, atas, kanan, bawah) relatif terhadap titik awal di garis dasar.
    pub fn ink_bounds(&self, text: &str, size: f32) -> [f32; 4] {
        self.sized(size).map_or([0.0; 4], |font| {
            let bounds = font.measure_str(text, None).1;
            [bounds.left, bounds.top, bounds.right, bounds.bottom]
        })
    }

    /// Lebar maju `text`. shortcut: tanpa shaping, jadi tanpa kerning dan ligatur.
    pub fn advance(&self, text: &str, size: f32) -> f32 {
        self.sized(size)
            .map_or(0.0, |font| font.measure_str(text, None).0)
    }
}

/// Cara sebuah bitmap digambar, dari `Paint`.
#[derive(Debug, Clone, Copy)]
pub struct Brush {
    pub alpha: u8,
    /// Warna dan mode `ColorFilter`.
    pub filter: Option<(Argb, u32)>,
    /// Interpolasi saat diperbesar atau diperkecil.
    pub smooth: bool,
}

/// Gambar, `Paint`, dan interpolasi Skia untuk menggambar `bitmap`.
fn prepare(
    bitmap: &Bitmap,
    brush: Brush,
) -> Option<(skia_safe::Image, Paint, skia_safe::FilterMode)> {
    let data = Data::new_copy(&bitmap.pixels);
    let info = info(
        (bitmap.width, bitmap.height),
        ColorType::RGBA8888,
        AlphaType::Premul,
    );
    let row = info.min_row_bytes();
    let image = skia_safe::images::raster_from_data(&info, data, row)?;
    let mut paint = Paint::default();
    paint.set_alpha(brush.alpha);
    if let Some((color, mode)) = brush.filter
        && let Some(mode) = blend_mode(mode)
    {
        let color = skia_safe::Color::new(color);
        paint.set_color_filter(skia_safe::color_filters::blend(color, mode));
    }
    let sampling = if brush.smooth {
        skia_safe::FilterMode::Linear
    } else {
        skia_safe::FilterMode::Nearest
    };
    Some((image, paint, sampling))
}

fn blend_mode(mode: u32) -> Option<BlendMode> {
    use BlendMode::*;
    const MODES: [BlendMode; 29] = [
        Clear, Src, Dst, SrcOver, DstOver, SrcIn, DstIn, SrcOut, DstOut, SrcATop, DstATop, Xor,
        Plus, Modulate, Screen, Overlay, Darken, Lighten, ColorDodge, ColorBurn, HardLight,
        SoftLight, Difference, Exclusion, Multiply, Hue, Saturation, Color, Luminosity,
    ];
    MODES.get(mode as usize).copied()
}

/// `color` sesudah `ColorFilter` berwarna `filter`, atau `None` kalau `mode` tidak dikenal.
///
/// `mode` mengikuti urutan `android.graphics.BlendMode`, sama dengan urutan Skia.
pub fn filtered(color: Argb, filter: Argb, mode: u32) -> Option<Argb> {
    let mode = blend_mode(mode)?;
    let filter = skia_safe::color_filters::blend(skia_safe::Color::new(filter), mode);
    // Tanpa filter berarti mode ini tidak mengubah apa pun, misalnya `DST`.
    Some(filter.map_or(color, |filter| {
        let input = skia_safe::Color4f::from(skia_safe::Color::new(color));
        let space = skia_safe::ColorSpace::new_srgb();
        let output = filter
            .filter_color4f(input, Some(&space), Some(&space))
            .to_color();
        u32::from_be_bytes([output.a(), output.r(), output.g(), output.b()])
    }))
}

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

/// Satu perubahan transformasi atau clip pada canvas.
#[derive(Debug, Clone, Copy)]
pub enum Op {
    Translate(f32, f32),
    Scale(f32, f32),
    /// Derajat, searah jarum jam.
    Rotate(f32),
    Skew(f32, f32),
    Concat(Matrix),
    /// `rect` berurutan kiri, atas, kanan, bawah. `outside` menyisakan bagian di luarnya.
    Clip {
        rect: [f32; 4],
        outside: bool,
    },
}

/// Transformasi dan clip sebuah canvas, berupa urutan operasi yang diputar ulang ke Skia
/// setiap menggambar.
#[derive(Debug, Default)]
pub struct State {
    ops: Vec<Op>,
    /// Panjang `ops` saat tiap `save`.
    saves: Vec<usize>,
}

impl State {
    pub fn push(&mut self, op: Op) {
        self.ops.push(op);
    }

    /// Jumlah tingkat, mulai 1, seperti `Canvas.getSaveCount`.
    pub fn count(&self) -> usize {
        self.saves.len() + 1
    }

    /// Mengembalikan jumlah sebelum `save`.
    pub fn save(&mut self) -> usize {
        self.saves.push(self.ops.len());
        self.saves.len()
    }

    /// `false` kalau tidak ada yang bisa dipulihkan.
    pub fn restore(&mut self) -> bool {
        let saved = self.saves.pop();
        if let Some(length) = saved {
            self.ops.truncate(length);
        }
        saved.is_some()
    }

    pub fn restore_to(&mut self, count: usize) {
        while self.count() > count.max(1) && self.restore() {}
    }

    fn apply(&self, canvas: &skia_safe::Canvas) {
        for &op in &self.ops {
            match op {
                Op::Translate(x, y) => {
                    canvas.translate((x, y));
                }
                Op::Scale(x, y) => {
                    canvas.scale((x, y));
                }
                Op::Rotate(degrees) => {
                    canvas.rotate(degrees, None);
                }
                Op::Skew(x, y) => {
                    canvas.skew((x, y));
                }
                Op::Concat(matrix) => {
                    canvas.concat(&matrix.skia());
                }
                Op::Clip {
                    rect: [left, top, right, bottom],
                    outside,
                } => {
                    let how = if outside {
                        ClipOp::Difference
                    } else {
                        ClipOp::Intersect
                    };
                    canvas.clip_rect(Rect::new(left, top, right, bottom), how, false);
                }
            }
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

    /// Men-decode gambar (PNG, JPEG, WebP, dan lainnya yang dikenal Skia). `None` kalau
    /// formatnya tidak dikenal, datanya rusak, atau ukurannya melewati batas bitmap.
    pub fn decode(data: &[u8]) -> Option<Self> {
        let image = skia_safe::Image::from_encoded(Data::new_copy(data))?;
        // Ukuran diperiksa sebelum piksel dialokasikan.
        let mut bitmap = Self::new(image.width(), image.height())?;
        let info = info(
            (bitmap.width, bitmap.height),
            ColorType::RGBA8888,
            AlphaType::Premul,
        );
        let row = info.min_row_bytes();
        image
            .read_pixels(
                &info,
                &mut bitmap.pixels,
                row,
                (0, 0),
                skia_safe::image::CachingHint::Disallow,
            )
            .then_some(bitmap)
    }

    /// Menumpuk `layer` di atas bitmap ini dengan pojok kirinya di `(x, y)`; bagian yang di
    /// luar dibuang. Keduanya premultiplied.
    pub fn compose(&mut self, layer: &Bitmap, x: i32, y: i32) {
        let (width, height) = (i64::from(self.width), i64::from(self.height));
        for row in 0..i64::from(layer.height) {
            for column in 0..i64::from(layer.width) {
                let (to_x, to_y) = (column + i64::from(x), row + i64::from(y));
                if to_x < 0 || to_y < 0 || to_x >= width || to_y >= height {
                    continue;
                }
                let from = ((row * i64::from(layer.width) + column) * 4) as usize;
                let to = ((to_y * width + to_x) * 4) as usize;
                let rest = 255 - u32::from(layer.pixels[from + 3]);
                for channel in 0..4 {
                    let below = u32::from(self.pixels[to + channel]) * rest / 255;
                    let above = u32::from(layer.pixels[from + channel]);
                    self.pixels[to + channel] = (above + below).min(255) as u8;
                }
            }
        }
    }

    /// Menggambar bagian `source` dari `bitmap` ke `target`, keduanya kiri, atas, kanan, bawah.
    pub fn draw_bitmap(
        &mut self,
        state: &State,
        bitmap: &Bitmap,
        source: [f32; 4],
        target: [f32; 4],
        brush: Brush,
    ) {
        let Some((image, paint, sampling)) = prepare(bitmap, brush) else {
            return;
        };
        let [left, top, right, bottom] = source;
        let source = Rect::new(left, top, right, bottom);
        let [left, top, right, bottom] = target;
        let target = Rect::new(left, top, right, bottom);
        self.draw(state, |canvas| {
            canvas.draw_image_rect_with_sampling_options(
                &image,
                Some((&source, skia_safe::canvas::SrcRectConstraint::Strict)),
                target,
                sampling,
                &paint,
            );
        });
    }

    /// Menggambar `bitmap` ke `target` dengan hanya bagian di antara pembagi `patch` yang melar.
    pub fn draw_nine(
        &mut self,
        state: &State,
        bitmap: &Bitmap,
        patch: &NinePatch,
        target: [f32; 4],
        brush: Brush,
    ) {
        let Some((image, paint, filter)) = prepare(bitmap, brush) else {
            return;
        };
        let lattice = skia_safe::canvas::lattice::Lattice {
            x_divs: &patch.x_divs,
            y_divs: &patch.y_divs,
            rect_types: None,
            bounds: None,
            colors: None,
        };
        let [left, top, right, bottom] = target;
        let target = Rect::new(left, top, right, bottom);
        self.draw(state, |canvas| {
            canvas.draw_image_lattice(&image, &lattice, target, filter, Some(&paint));
        });
    }

    /// Salinan berukuran `width` x `height`, dengan interpolasi linear.
    pub fn scaled(&self, width: i32, height: i32) -> Option<Self> {
        let mut into = Self::new(width, height)?;
        let all = |(w, h): (i32, i32)| [0.0, 0.0, w as f32, h as f32];
        let brush = Brush {
            alpha: 0xFF,
            filter: None,
            smooth: true,
        };
        into.draw_bitmap(
            &State::default(),
            self,
            all(self.size()),
            all((width, height)),
            brush,
        );
        Some(into)
    }

    pub fn size(&self) -> (i32, i32) {
        (self.width, self.height)
    }

    /// RGBA premultiplied, baris demi baris.
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// `false` kalau clip sudah tidak menyisakan apa pun.
    pub fn has_clip(&mut self, state: &State) -> bool {
        let mut left = false;
        self.draw(state, |canvas| left = !canvas.is_clip_empty());
        left
    }

    /// Batas clip dalam koordinat lokal, dibulatkan, atau `None` kalau kosong.
    pub fn clip_bounds(&mut self, state: &State) -> Option<[i32; 4]> {
        let mut found = None;
        self.draw(state, |canvas| {
            found = canvas.local_clip_bounds().map(|bounds| {
                let rounded = bounds.round();
                [rounded.left, rounded.top, rounded.right, rounded.bottom]
            });
        });
        found
    }

    /// `true` kalau `rect` seluruhnya di luar clip, jadi tidak perlu digambar.
    pub fn rejects(&mut self, state: &State, [left, top, right, bottom]: [f32; 4]) -> bool {
        let rect = Rect::new(left, top, right, bottom);
        let mut outside = true;
        self.draw(state, |canvas| outside = canvas.quick_reject(&rect));
        outside
    }

    fn draw(&mut self, state: &State, draw: impl FnOnce(&skia_safe::Canvas)) {
        let info = info(
            (self.width, self.height),
            ColorType::RGBA8888,
            AlphaType::Premul,
        );
        let row = self.width as usize * 4;
        if let Some(mut surface) = surfaces::wrap_pixels(&info, &mut self.pixels, row, None) {
            let canvas = surface.canvas();
            state.apply(canvas);
            draw(canvas);
        }
    }

    /// Mengisi seluruh bitmap.
    pub fn draw_color(&mut self, state: &State, color: Argb, blend: Blend) {
        let mut paint = Paint::default();
        paint
            .set_color(Color::new(color))
            .set_blend_mode(blend.skia());
        self.draw(state, |canvas| {
            canvas.draw_paint(&paint);
        });
    }

    /// `rect` berurutan kiri, atas, kanan, bawah.
    pub fn fill_rect(
        &mut self,
        state: &State,
        [left, top, right, bottom]: [f32; 4],
        color: Argb,
        smooth: bool,
    ) {
        let mut paint = Paint::default();
        paint.set_color(Color::new(color)).set_anti_alias(smooth);
        let rect = Rect::new(left, top, right, bottom);
        self.draw(state, |canvas| {
            canvas.draw_rect(rect, &paint);
        });
    }

    /// Mengisi `path`, misalnya sorotan seleksi teks.
    pub fn fill_path(&mut self, state: &State, path: &Path, color: Argb, smooth: bool) {
        let mut paint = Paint::default();
        paint.set_color(Color::new(color)).set_anti_alias(smooth);
        let path = path.0.snapshot();
        self.draw(state, |canvas| {
            canvas.draw_path(&path, &paint);
        });
    }

    /// Persegi bersudut bulat dengan jari-jari `(rx, ry)`.
    pub fn fill_round_rect(
        &mut self,
        state: &State,
        [left, top, right, bottom]: [f32; 4],
        (rx, ry): (f32, f32),
        color: Argb,
        smooth: bool,
    ) {
        let mut paint = Paint::default();
        paint
            .set_color(skia_safe::Color::new(color))
            .set_anti_alias(smooth);
        let rect = Rect::new(left, top, right, bottom);
        self.draw(state, |canvas| {
            canvas.draw_round_rect(rect, rx, ry, &paint);
        });
    }

    /// Menggambar `text` dengan garis dasar mulai di `(x, y)`.
    pub fn draw_text(
        &mut self,
        state: &State,
        text: &str,
        (x, y): (f32, f32),
        font: &Font,
        size: f32,
        color: Argb,
    ) {
        let Some(font) = font.sized(size) else {
            return;
        };
        let mut paint = Paint::default();
        paint.set_color(Color::new(color)).set_anti_alias(true);
        self.draw(state, |canvas| {
            canvas.draw_str(text, (x, y), &font, &paint);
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
    #[test]
    fn a_filled_path_covers_its_rectangle() {
        let mut bitmap = super::Bitmap::new(4, 4).unwrap();
        let mut path = super::Path::default();
        path.add_rect([1.0, 1.0, 3.0, 3.0]);
        bitmap.fill_path(&super::State::default(), &path, 0xFFFF_FFFF, false);
        assert_eq!(
            (bitmap.pixel(2, 2), bitmap.pixel(0, 0)),
            (Some(0xFFFF_FFFF), Some(0))
        );
    }

    use super::*;

    #[test]
    fn a_rect_covers_only_its_area() {
        let mut bitmap = Bitmap::new(4, 4).unwrap();
        let state = State::default();
        bitmap.draw_color(&state, 0xFF00_00FF, Blend::SrcOver);
        bitmap.fill_rect(&state, [1.0, 1.0, 3.0, 3.0], 0x80FF_0000, true);
        assert_eq!(bitmap.pixel(0, 0), Some(0xFF00_00FF));
        assert_eq!(bitmap.pixel(2, 2), Some(0xFF80_007F));
        assert_eq!(bitmap.pixel(4, 0), None);
        bitmap.draw_color(&state, 0, Blend::Clear);
        assert_eq!(bitmap.pixel(2, 2), Some(0));
        assert!(Bitmap::new(0, 1).is_none());
        assert!(Bitmap::new(1 << 20, 1 << 20).is_none());
    }

    #[test]
    fn a_nine_patch_keeps_its_corners() {
        // Chunk 3x3 dengan hanya baris dan kolom tengah yang melar, padding 1.
        let mut chunk = vec![0, 2, 2, 0];
        for value in [0, 0, 1, 1, 1, 1, 0, 1, 2, 1, 2] {
            chunk.extend(i32::to_be_bytes(value));
        }
        let patch = NinePatch::parse(&chunk).unwrap();
        assert_eq!((patch.padding, &patch.x_divs[..]), ([1; 4], &[1, 2][..]));
        assert_eq!(NinePatch::parse(&chunk[..chunk.len() - 1]), None);

        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.extend(u32::to_be_bytes(chunk.len() as u32));
        png.extend(b"npTc");
        png.extend(&chunk);
        assert_eq!(NinePatch::chunk(&png), Some(&chunk[..]));
        assert_eq!(NinePatch::chunk(&png[..20]), None);

        let state = State::default();
        let mut source = Bitmap::new(3, 3).unwrap();
        source.draw_color(&state, 0xFF00_00FF, Blend::SrcOver);
        source.fill_rect(&state, [1.0, 1.0, 2.0, 2.0], 0xFFFF_0000, false);
        let mut into = Bitmap::new(9, 9).unwrap();
        let brush = Brush {
            alpha: 0xFF,
            filter: None,
            smooth: false,
        };
        into.draw_nine(&state, &source, &patch, [0.0, 0.0, 9.0, 9.0], brush);
        // Sudutnya tetap 1 piksel, tengahnya melar sampai 7.
        assert_eq!(into.pixel(0, 0), Some(0xFF00_00FF));
        assert_eq!(into.pixel(1, 1), Some(0xFFFF_0000));
        assert_eq!(into.pixel(7, 7), Some(0xFFFF_0000));
        assert_eq!(into.pixel(8, 8), Some(0xFF00_00FF));
    }
}
