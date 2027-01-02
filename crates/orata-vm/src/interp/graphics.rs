//! `Bitmap`, `Canvas`, dan `Paint` di atas `orata-graphics` (P2-08).
//!
//! shortcut: tidak ada yang pernah dibebaskan; finalizer native menunggu GC yang memanggilnya.

use orata_graphics::{Bitmap, Blend, Font};

use super::Exec;
use super::thread::Cx;
use crate::heap::ObjRef;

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
};

#[derive(Debug, Clone, Copy)]
struct Paint {
    color: u32,
    flags: u32,
    text_size: f32,
}

const BLACK: Paint = Paint {
    color: 0xFF00_0000,
    flags: 0,
    text_size: TEXT_SIZE,
};

/// Font semua teks. shortcut: `Typeface` di `Paint` diabaikan, sampai `fonts.rs` membaca
/// berkas font.
const FONT: &str = "system/fonts/Roboto-Regular.ttf";
/// `Paint` yang belum diberi ukuran.
const TEXT_SIZE: f32 = 12.0;

/// Handle adalah nomor urut mulai 1.
#[derive(Default)]
pub(crate) struct Graphics {
    bitmaps: Vec<Bitmap>,
    /// Bitmap yang digambari tiap canvas, kalau ada.
    canvases: Vec<Option<usize>>,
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
                canvases.push(bitmap);
                number(canvases.len() as u64)
            }
            GraphicsCall::DrawColor => {
                let blend = match word(3) {
                    0 => Blend::Clear,
                    1 => Blend::Src,
                    3 => Blend::SrcOver,
                    _ => return self.verify_error("blend mode belum didukung"),
                };
                if let Some(bitmap) = self.target(slot(0)) {
                    bitmap.draw_color(word(2), blend);
                }
                number(0)
            }
            GraphicsCall::DrawRect => {
                let rect = [2, 3, 4, 5].map(|at| f32::from_bits(word(at)));
                let paint = self.paint(slot(6))?;
                let paint = *paint;
                if let Some(bitmap) = self.target(slot(0)) {
                    // shortcut: selalu diisi penuh; stroke, shader, dan transformasi belum.
                    bitmap.fill_rect(rect, paint.color, paint.flags & ANTI_ALIAS != 0);
                }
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
                let (ascent, descent) = self.font()?.ascent_descent(size);
                let value = match native {
                    GraphicsCall::Ascent => ascent,
                    _ => descent,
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
            GraphicsCall::DrawText => {
                let text = self.substring(arguments, 2, word(3), word(4))?;
                let at = (f32::from_bits(word(5)), f32::from_bits(word(6)));
                let paint = *self.paint(slot(8))?;
                let canvas = slot(0);
                self.font()?;
                let graphics = &mut self.vm().machine.graphics;
                let target = graphics.canvases.get(canvas).copied().flatten();
                if let (Some(bitmap), Some(font)) = (
                    target.and_then(|at| graphics.bitmaps.get_mut(at)),
                    &graphics.font,
                ) {
                    bitmap.draw_text(&text, at, font, paint.text_size, paint.color);
                }
                number(0)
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

    /// Bitmap milik canvas, atau `None` kalau canvas tidak punya.
    fn target(&mut self, canvas: usize) -> Option<&mut Bitmap> {
        let graphics = &mut self.vm().machine.graphics;
        let bitmap = (*graphics.canvases.get(canvas)?)?;
        graphics.bitmaps.get_mut(bitmap)
    }
}
