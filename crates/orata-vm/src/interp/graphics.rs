//! `Bitmap`, `Canvas`, dan `Paint` di atas `orata-graphics` (P2-08).
//!
//! shortcut: tidak ada yang pernah dibebaskan; finalizer native menunggu GC yang memanggilnya.

use orata_graphics::{Bitmap, Blend, Font, Op, State};

use super::Exec;
use super::thread::Cx;
use crate::heap::ObjRef;
use crate::vm::VmError;

/// `Paint.ANTI_ALIAS_FLAG`.
const ANTI_ALIAS: u32 = 1;
/// `Bitmap.Config.ARGB_8888.nativeInt`.
const ARGB_8888: u32 = 5;
/// Density bawaan; `createBitmap` menggantinya dengan milik layar.
const DENSITY: u32 = 160;

#[derive(Debug, Clone, Copy)]
pub(super) enum GraphicsCall {
    CreateBitmap,
    GetPixel,
    Config,
    CreateCanvas,
    DrawColor,
    DrawRect,
    PaintNew,
    PaintCopy,
    PaintReset,
    PaintSet,
    PaintColor,
    PaintAlpha,
    PaintAntiAlias,
    PaintFlags,
    PaintSetFlags,
    PaintTextSize,
    PaintSetTextSize,
    Ascent,
    Descent,
    TextAdvances,
    DrawText,
    DrawChars,
    Width,
    Height,
    Save,
    Restore,
    RestoreToCount,
    SaveCount,
    Translate,
    Scale,
    Rotate,
    Skew,
    ClipRect,
    QuickReject,
    FontMetricsInt,
    RunAdvance,
    FontMetricsForText,
    ClipBounds,
    DrawRoundRect,
    CreateColorFilter,
    PaintColorFilter,
}

macro_rules! graphics {
    ($($class:literal $method:literal => $call:ident,)+) => {
        &[$((concat!("Landroid/graphics/", $class, ";.", $method), GraphicsCall::$call),)+]
    };
}

pub(super) const NATIVES: &[(&str, GraphicsCall)] = graphics! {
    "Bitmap" "nativeCreate:([IIIIIIZJ)Landroid/graphics/Bitmap;" => CreateBitmap,
    "Bitmap" "nativeGetPixel:(JII)I" => GetPixel,
    "Bitmap" "nativeConfig:(J)I" => Config,
    "Canvas" "nInitRaster:(J)J" => CreateCanvas,
    "BaseCanvas" "nDrawColor:(JII)V" => DrawColor,
    "BaseCanvas" "nDrawRect:(JFFFFJ)V" => DrawRect,
    "Paint" "nInit:()J" => PaintNew,
    "Paint" "nInitWithPaint:(J)J" => PaintCopy,
    "Paint" "nReset:(J)V" => PaintReset,
    "Paint" "nSet:(JJ)V" => PaintSet,
    "Paint" "nSetColor:(JI)V" => PaintColor,
    "Paint" "nSetAlpha:(JI)V" => PaintAlpha,
    "Paint" "nSetAntiAlias:(JZ)V" => PaintAntiAlias,
    "Paint" "nGetFlags:(J)I" => PaintFlags,
    "Paint" "nSetFlags:(JI)V" => PaintSetFlags,
    "Paint" "nGetTextSize:(J)F" => PaintTextSize,
    "Paint" "nSetTextSize:(JF)V" => PaintSetTextSize,
    "Paint" "nAscent:(J)F" => Ascent,
    "Paint" "nDescent:(J)F" => Descent,
    "Paint" "nGetTextAdvances:(JLjava/lang/String;IIIII[FI)F" => TextAdvances,
    "BaseCanvas" "nDrawText:(JLjava/lang/String;IIFFIJ)V" => DrawText,
    "Canvas" "nGetWidth:(J)I" => Width,
    "Canvas" "nGetHeight:(J)I" => Height,
    "Canvas" "nSave:(JI)I" => Save,
    "Canvas" "nRestore:(J)Z" => Restore,
    "Canvas" "nRestoreToCount:(JI)V" => RestoreToCount,
    "Canvas" "nGetSaveCount:(J)I" => SaveCount,
    "Canvas" "nTranslate:(JFF)V" => Translate,
    "Canvas" "nScale:(JFF)V" => Scale,
    "Canvas" "nRotate:(JF)V" => Rotate,
    "Canvas" "nSkew:(JFF)V" => Skew,
    "Canvas" "nClipRect:(JFFFFI)Z" => ClipRect,
    "Canvas" "nQuickReject:(JFFFF)Z" => QuickReject,
    "Paint" "nGetRunCharacterAdvance:(J[CIIIIZI[FILandroid/graphics/RectF;Landroid/graphics/Paint$RunInfo;)F" => RunAdvance,
    "Paint" "nGetFontMetricsIntForText:(JLjava/lang/String;IIIIZLandroid/graphics/Paint$FontMetricsInt;)V" => FontMetricsForText,
    "Canvas" "nGetClipBounds:(JLandroid/graphics/Rect;)Z" => ClipBounds,
    "Paint" "nGetFontMetricsIntForText:(J[CIIIIZLandroid/graphics/Paint$FontMetricsInt;)V" => FontMetricsForText,
    "BaseCanvas" "nDrawRoundRect:(JFFFFFFJ)V" => DrawRoundRect,
    "BlendModeColorFilter" "native_CreateBlendModeFilter:(II)J" => CreateColorFilter,
    "PorterDuffColorFilter" "native_CreateBlendModeFilter:(II)J" => CreateColorFilter,
    "Paint" "nSetColorFilter:(JJ)J" => PaintColorFilter,
    "BaseCanvas" "nDrawText:(J[CIIFFIJ)V" => DrawChars,
    "Paint" "nGetFontMetricsInt:(JLandroid/graphics/Paint$FontMetricsInt;Z)I" => FontMetricsInt,
};

#[derive(Debug, Clone, Copy)]
struct Paint {
    color: u32,
    flags: u32,
    text_size: f32,
    /// Warna dan mode `ColorFilter`.
    filter: Option<(u32, u32)>,
}

impl Paint {
    /// Warna yang benar-benar digambar.
    fn shade(&self) -> u32 {
        self.filter
            .and_then(|(color, mode)| orata_graphics::filtered(self.color, color, mode))
            .unwrap_or(self.color)
    }
}

const BLACK: Paint = Paint {
    color: 0xFF00_0000,
    flags: 0,
    text_size: TEXT_SIZE,
    filter: None,
};

/// Font semua teks. shortcut: `Typeface` di `Paint` diabaikan, sampai `fonts.rs` membaca
/// berkas font.
const FONT: &str = "system/fonts/Roboto-Regular.ttf";
/// `Paint` yang belum diberi ukuran.
const TEXT_SIZE: f32 = 12.0;

struct Canvas {
    /// Bitmap yang digambari, kalau ada.
    bitmap: Option<usize>,
    state: State,
}

/// Handle adalah nomor urut mulai 1.
#[derive(Default)]
pub(crate) struct Graphics {
    bitmaps: Vec<Bitmap>,
    filters: Vec<(u32, u32)>,
    canvases: Vec<Canvas>,
    paints: Vec<Paint>,
    font: Option<Font>,
}

impl Cx<'_, '_, '_, '_> {
    /// Semua native ini static; `long` dan `float` mengisi kata argumen berurutan.
    pub(super) fn graphics_native(
        &mut self,
        native: GraphicsCall,
        arguments: &[(u32, ObjRef)],
    ) -> Exec<(u64, ObjRef)> {
        let word = |at: usize| arguments.get(at).map_or(0, |a| a.0);
        let long = |at: usize| u64::from(word(at)) | u64::from(word(at + 1)) << 32;
        let slot = |at: usize| (long(at) as usize).wrapping_sub(1);
        let number = |value: u64| Ok((value, ObjRef::NULL));
        match native {
            GraphicsCall::CreateBitmap => {
                let (width, height) = (word(3) as i32, word(4) as i32);
                if !arguments.first().is_none_or(|a| a.1.is_null()) || word(5) != ARGB_8888 {
                    return self.verify_error("hanya bitmap ARGB_8888 kosong yang didukung");
                }
                let Some(bitmap) = Bitmap::new(width, height) else {
                    return self.verify_error("ukuran bitmap ditolak");
                };
                let bitmaps = &mut self.vm().machine.graphics.bitmaps;
                bitmaps.push(bitmap);
                let handle = bitmaps.len() as u32;
                let class = self.boot_class("Landroid/graphics/Bitmap;")?;
                let values = [handle, 0, width as u32, height as u32, DENSITY, 1, 0, 0];
                let object = self.construct_class(
                    class,
                    "(JIIIZ[BLandroid/graphics/NinePatch$InsetStruct;)V",
                    &values.map(|value| (value, ObjRef::NULL)),
                )?;
                Ok((object.0.into(), object))
            }
            GraphicsCall::GetPixel => {
                let (bitmap, x, y) = (slot(0), word(2) as i32, word(3) as i32);
                let graphics = &mut self.vm().machine.graphics;
                let pixel = graphics.bitmaps.get_mut(bitmap).and_then(|b| b.pixel(x, y));
                match pixel {
                    Some(pixel) => number(pixel.into()),
                    None => self.verify_error("piksel di luar bitmap"),
                }
            }
            GraphicsCall::Config => number(ARGB_8888.into()),
            GraphicsCall::CreateCanvas => {
                let bitmap = (long(0) != 0).then(|| slot(0));
                let canvases = &mut self.vm().machine.graphics.canvases;
                canvases.push(Canvas {
                    bitmap,
                    state: State::default(),
                });
                number(canvases.len() as u64)
            }
            GraphicsCall::DrawColor => {
                let blend = match word(3) {
                    0 => Blend::Clear,
                    1 => Blend::Src,
                    3 => Blend::SrcOver,
                    _ => return self.verify_error("blend mode belum didukung"),
                };
                if let Some((state, bitmap)) = self.target(slot(0)) {
                    bitmap.draw_color(state, word(2), blend);
                }
                number(0)
            }
            GraphicsCall::DrawRect => {
                let rect = [2, 3, 4, 5].map(|at| f32::from_bits(word(at)));
                let paint = self.paint(slot(6))?;
                let paint = *paint;
                if let Some((state, bitmap)) = self.target(slot(0)) {
                    // shortcut: selalu diisi penuh; stroke dan shader belum.
                    bitmap.fill_rect(state, rect, paint.shade(), paint.flags & ANTI_ALIAS != 0);
                }
                number(0)
            }
            // `(canvas, kiri, atas, kanan, bawah, rx, ry, paint)`.
            GraphicsCall::DrawRoundRect => {
                let values = [2, 3, 4, 5, 6, 7].map(|at| f32::from_bits(word(at)));
                let [left, top, right, bottom, rx, ry] = values;
                let paint = *self.paint(slot(8))?;
                if let Some((state, bitmap)) = self.target(slot(0)) {
                    bitmap.fill_round_rect(
                        state,
                        [left, top, right, bottom],
                        (rx, ry),
                        paint.shade(),
                        paint.flags & ANTI_ALIAS != 0,
                    );
                }
                number(0)
            }
            GraphicsCall::CreateColorFilter => {
                let filter = (word(0), word(1));
                if orata_graphics::filtered(0, filter.0, filter.1).is_none() {
                    return self.verify_error("blend mode belum didukung");
                }
                let filters = &mut self.vm().machine.graphics.filters;
                filters.push(filter);
                number(filters.len() as u64)
            }
            GraphicsCall::PaintColorFilter => {
                let filter = match long(2) {
                    0 => None,
                    _ => self.vm().machine.graphics.filters.get(slot(2)).copied(),
                };
                self.paint(slot(0))?.filter = filter;
                number(0)
            }
            GraphicsCall::PaintNew => number(self.add_paint(BLACK)),
            GraphicsCall::PaintCopy => {
                let paint = *self.paint(slot(0))?;
                number(self.add_paint(paint))
            }
            GraphicsCall::PaintReset => {
                *self.paint(slot(0))? = BLACK;
                number(0)
            }
            GraphicsCall::PaintSet => {
                let source = *self.paint(slot(2))?;
                *self.paint(slot(0))? = source;
                number(0)
            }
            GraphicsCall::PaintColor => {
                self.paint(slot(0))?.color = word(2);
                number(0)
            }
            GraphicsCall::PaintAlpha => {
                let paint = self.paint(slot(0))?;
                paint.color = paint.color & 0x00FF_FFFF | (word(2) & 0xFF) << 24;
                number(0)
            }
            GraphicsCall::PaintAntiAlias => {
                let paint = self.paint(slot(0))?;
                paint.flags = paint.flags & !ANTI_ALIAS | u32::from(word(2) != 0);
                number(0)
            }
            GraphicsCall::PaintFlags => number(self.paint(slot(0))?.flags.into()),
            GraphicsCall::PaintSetFlags => {
                self.paint(slot(0))?.flags = word(2);
                number(0)
            }
            GraphicsCall::PaintTextSize => number(self.paint(slot(0))?.text_size.to_bits().into()),
            GraphicsCall::PaintSetTextSize => {
                self.paint(slot(0))?.text_size = f32::from_bits(word(2));
                number(0)
            }
            GraphicsCall::Ascent | GraphicsCall::Descent => {
                let size = self.paint(slot(0))?.text_size;
                let metrics = self.font()?.metrics(size);
                let value = match native {
                    GraphicsCall::Ascent => metrics.ascent,
                    _ => metrics.descent,
                };
                number(value.to_bits().into())
            }
            // `(paint, teks, awal, akhir, konteksAwal, konteksAkhir, bidi, advances, indeks)`.
            GraphicsCall::TextAdvances => {
                if !arguments.get(8).is_none_or(|a| a.1.is_null()) {
                    return self.verify_error("lebar per karakter belum didukung");
                }
                let text = self.substring(arguments, 2, word(3), word(4))?;
                let size = self.paint(slot(0))?.text_size;
                let advance = self.font()?.advance(&text, size);
                number(advance.to_bits().into())
            }
            // `(canvas, teks, awal, akhir, x, y, bidi, paint)`.
            // `String` memberi `(awal, akhir)`, `char[]` memberi `(indeks, jumlah)`.
            GraphicsCall::DrawText | GraphicsCall::DrawChars => {
                let text = match native {
                    GraphicsCall::DrawText => self.substring(arguments, 2, word(3), word(4))?,
                    _ => {
                        let array = arguments.get(2).map_or(ObjRef::NULL, |a| a.1);
                        let (from, count) = (word(3) as i32, word(4) as i32);
                        utf16(&self.array_values(array, from, Some(count))?)
                    }
                };
                let at = (f32::from_bits(word(5)), f32::from_bits(word(6)));
                let paint = *self.paint(slot(8))?;
                let canvas = slot(0);
                self.font()?;
                let graphics = &mut self.vm().machine.graphics;
                let found = graphics.canvases.get(canvas);
                let bitmap = found.and_then(|c| c.bitmap);
                let bitmap = bitmap.and_then(|at| graphics.bitmaps.get_mut(at));
                if let (Some(canvas), Some(bitmap), Some(font)) = (found, bitmap, &graphics.font) {
                    let size = paint.text_size;
                    bitmap.draw_text(&canvas.state, &text, at, font, size, paint.shade());
                }
                number(0)
            }
            GraphicsCall::Width | GraphicsCall::Height => {
                let (width, height) = self.target(slot(0)).map_or((0, 0), |(_, b)| b.size());
                let value = match native {
                    GraphicsCall::Width => width,
                    _ => height,
                };
                number(value as u64)
            }
            GraphicsCall::Save => number(self.canvas(slot(0))?.state.save() as u64),
            GraphicsCall::Restore => number(self.canvas(slot(0))?.state.restore().into()),
            GraphicsCall::RestoreToCount => {
                self.canvas(slot(0))?.state.restore_to(word(2) as usize);
                number(0)
            }
            GraphicsCall::SaveCount => number(self.canvas(slot(0))?.state.count() as u64),
            GraphicsCall::Translate | GraphicsCall::Scale | GraphicsCall::Skew => {
                let (x, y) = (f32::from_bits(word(2)), f32::from_bits(word(3)));
                let op = match native {
                    GraphicsCall::Translate => Op::Translate(x, y),
                    GraphicsCall::Scale => Op::Scale(x, y),
                    _ => Op::Skew(x, y),
                };
                self.canvas(slot(0))?.state.push(op);
                number(0)
            }
            GraphicsCall::Rotate => {
                let op = Op::Rotate(f32::from_bits(word(2)));
                self.canvas(slot(0))?.state.push(op);
                number(0)
            }
            // Operator terakhir: 0 `DIFFERENCE`, 1 `INTERSECT`.
            GraphicsCall::ClipRect => {
                let rect = [2, 3, 4, 5].map(|at| f32::from_bits(word(at)));
                let outside = word(6) == 0;
                self.canvas(slot(0))?.state.push(Op::Clip { rect, outside });
                let left = self
                    .target(slot(0))
                    .is_some_and(|(state, b)| b.has_clip(state));
                number(left.into())
            }
            // Canvas tanpa bitmap tidak menolak apa pun.
            GraphicsCall::QuickReject => {
                let rect = [2, 3, 4, 5].map(|at| f32::from_bits(word(at)));
                let outside = self
                    .target(slot(0))
                    .is_some_and(|(state, b)| b.rejects(state, rect));
                number(outside.into())
            }
            // Pembulatan seperti `GraphicsJNI::set_metrics_int`.
            GraphicsCall::ClipBounds => {
                let bounds = self
                    .target(slot(0))
                    .and_then(|(state, b)| b.clip_bounds(state));
                let into = arguments.get(2).map_or(ObjRef::NULL, |a| a.1);
                if into.is_null() {
                    return Err(self.raise(VmError::NullPointer));
                }
                let values = bounds.unwrap_or_default();
                for (name, value) in ["left", "top", "right", "bottom"].into_iter().zip(values) {
                    let offset = self.boot_field("Landroid/graphics/Rect;", name, "I")?;
                    self.vm().write_raw(into, offset, b'I', value as u32 as u64);
                }
                number(bounds.is_some().into())
            }
            // Hanya ada satu font, jadi metrik teks sama dengan metrik `Paint`.
            GraphicsCall::FontMetricsInt | GraphicsCall::FontMetricsForText => {
                let size = self.paint(slot(0))?.text_size;
                let metrics = self.font()?.metrics(size);
                let round = |value: f32| (value + 0.5).floor() as i32;
                let (ascent, descent) = (round(metrics.ascent), round(metrics.descent));
                let leading = round(metrics.leading);
                let at = match native {
                    GraphicsCall::FontMetricsForText => 8,
                    _ => 2,
                };
                let into = arguments.get(at).map_or(ObjRef::NULL, |a| a.1);
                if !into.is_null() {
                    let values = [
                        ("top", metrics.top.floor() as i32),
                        ("ascent", ascent),
                        ("descent", descent),
                        ("bottom", metrics.bottom.ceil() as i32),
                        ("leading", leading),
                    ];
                    for (name, value) in values {
                        let class = "Landroid/graphics/Paint$FontMetricsInt;";
                        let offset = self.boot_field(class, name, "I")?;
                        self.vm().write_raw(into, offset, b'I', value as u32 as u64);
                    }
                }
                number((descent - ascent + leading) as u32 as u64)
            }
            // `(paint, char[], awal, akhir, konteksAwal, konteksAkhir, rtl, offset, advances,
            // indeks, drawBounds, runInfo)`. Mengembalikan lebar dari awal sampai offset.
            GraphicsCall::RunAdvance => {
                let object = |at: usize| arguments.get(at).map_or(ObjRef::NULL, |a| a.1);
                let (start, end) = (word(3) as i32, word(4) as i32);
                let units = self.array_values(object(2), start, Some(end.saturating_sub(start)))?;
                let size = self.paint(slot(0))?.text_size;
                let advances = advances(self.font()?, &units, size);
                let until = (word(8) as i32).saturating_sub(start).max(0) as usize;
                let total: f32 = advances.iter().take(until).sum();
                if !object(9).is_null() {
                    let bits: Vec<u64> = advances.iter().map(|a| a.to_bits().into()).collect();
                    self.set_array_values(object(9), word(10) as i32, &bits)?;
                }
                if !object(11).is_null() {
                    let bounds = self.font()?.ink_bounds(&utf16(&units), size);
                    for (name, value) in ["left", "top", "right", "bottom"].into_iter().zip(bounds)
                    {
                        let offset = self.boot_field("Landroid/graphics/RectF;", name, "F")?;
                        self.vm()
                            .write_raw(object(11), offset, b'F', value.to_bits().into());
                    }
                }
                if !object(12).is_null() {
                    let class = "Landroid/graphics/Paint$RunInfo;";
                    let offset = self.boot_field(class, "mClusterCount", "I")?;
                    let clusters = advances.iter().filter(|&&a| a != 0.0).count();
                    self.vm()
                        .write_raw(object(12), offset, b'I', clusters as u64);
                }
                number(total.to_bits().into())
            }
        }
    }

    /// Potongan `[start, end)` satuan UTF-16 dari `String` di argumen ke-`at`.
    fn substring(
        &mut self,
        arguments: &[(u32, ObjRef)],
        at: usize,
        start: u32,
        end: u32,
    ) -> Exec<String> {
        let string = arguments.get(at).map_or(ObjRef::NULL, |a| a.1);
        let units = self.units(string)?;
        match units.get(start as usize..end as usize) {
            Some(part) => Ok(String::from_utf16_lossy(part)),
            None => self.verify_error("rentang teks di luar string"),
        }
    }

    /// Dibaca dari image pada pemakaian pertama.
    fn font(&mut self) -> Exec<&Font> {
        if self.vm().machine.graphics.font.is_none() {
            let folder = self.vm().machine.assets.system.clone();
            let font = folder
                .and_then(|folder| std::fs::read(folder.join(FONT)).ok())
                .and_then(Font::new);
            if font.is_none() {
                return self.verify_error("font sistem tidak terbaca dari --system");
            }
            self.vm().machine.graphics.font = font;
        }
        // Sudah diisi di atas.
        self.vm()
            .machine
            .graphics
            .font
            .as_ref()
            .map_or_else(|| unreachable!("font baru saja diisi"), Ok)
    }

    fn add_paint(&mut self, paint: Paint) -> u64 {
        let paints = &mut self.vm().machine.graphics.paints;
        paints.push(paint);
        paints.len() as u64
    }

    fn paint(&mut self, slot: usize) -> Exec<&mut Paint> {
        if slot >= self.vm().machine.graphics.paints.len() {
            return self.verify_error("handle Paint tidak dikenal");
        }
        Ok(&mut self.vm().machine.graphics.paints[slot])
    }

    fn canvas(&mut self, slot: usize) -> Exec<&mut Canvas> {
        if slot >= self.vm().machine.graphics.canvases.len() {
            return self.verify_error("handle Canvas tidak dikenal");
        }
        Ok(&mut self.vm().machine.graphics.canvases[slot])
    }

    /// Keadaan canvas dan bitmap miliknya, atau `None` kalau canvas tidak punya bitmap.
    fn target(&mut self, canvas: usize) -> Option<(&State, &mut Bitmap)> {
        let graphics = &mut self.vm().machine.graphics;
        let canvas = graphics.canvases.get(canvas)?;
        let bitmap = graphics.bitmaps.get_mut(canvas.bitmap?)?;
        Some((&canvas.state, bitmap))
    }
}

/// Isi `char[]` sebagai teks.
fn utf16(units: &[u64]) -> String {
    char::decode_utf16(units.iter().map(|&unit| unit as u16))
        .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

/// Lebar maju per satuan UTF-16. Separuh kedua pasangan surrogate bernilai 0.
///
/// shortcut: per karakter tanpa shaping, jadi tanpa kerning, ligatur, dan gabungan diakritik.
fn advances(font: &Font, units: &[u64], size: f32) -> Vec<f32> {
    let units = units.iter().map(|&unit| unit as u16);
    let mut advances = Vec::new();
    for decoded in char::decode_utf16(units) {
        let c = decoded.unwrap_or(char::REPLACEMENT_CHARACTER);
        advances.push(font.advance(c.encode_utf8(&mut [0; 4]), size));
        if c.len_utf16() == 2 && c != char::REPLACEMENT_CHARACTER {
            advances.push(0.0);
        }
    }
    advances
}
