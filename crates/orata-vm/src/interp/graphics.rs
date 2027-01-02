//! `Bitmap`, `Canvas`, dan `Paint` di atas `orata-graphics` (P2-08).
//!
//! shortcut: tidak ada yang pernah dibebaskan; finalizer native menunggu GC yang memanggilnya.

use orata_graphics::{Bitmap, Blend, Brush, Font, NinePatch, Op, Path, State};

use super::Exec;
use super::matrix::{How, MatrixCall, Shape};
use super::thread::Cx;
use crate::heap::ObjRef;
use crate::vm::VmError;

/// `Paint.ANTI_ALIAS_FLAG`.
const ANTI_ALIAS: u32 = 1;
/// `Bitmap.Config.ARGB_8888.nativeInt`.
const ARGB_8888: u32 = 5;
/// Density bawaan; `createBitmap` menggantinya dengan milik layar.
const DENSITY: u32 = 160;
const ASSET_STREAM: &str = "Landroid/content/res/AssetManager$AssetInputStream;";

/// Isi satu `ImageDecoder`.
struct Decoder {
    bitmap: Bitmap,
    mime: &'static str,
    /// Chunk `npTc`, kalau gambarnya nine-patch.
    chunk: Option<Vec<u8>>,
}
/// shortcut: disimpan sebagai RGBA juga; hanya dipakai mask `RippleDrawable`.
const ALPHA_8: u32 = 1;

#[derive(Debug, Clone, Copy)]
pub(super) enum GraphicsCall {
    CreateBitmap,
    GetPixel,
    Erase,
    Recycle,
    SurfaceSize,
    LockCanvas,
    PostCanvas,
    Config,
    CreateCanvas,
    CanvasBitmap,
    DrawColor,
    DrawRect,
    DrawPath,
    DrawCircle,
    PathNew,
    PathBounds,
    PathParse,
    PathCopy,
    PathReset,
    PathMoveTo,
    PathLineTo,
    PathQuadTo,
    PathCubicTo,
    PathClose,
    PathAddRect,
    PathIsEmpty,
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
    /// Posisi kursor berikutnya di teks, dipakai saat mengetuk atau menekan panah.
    TextCursor,
    TextCursorChars,
    DrawText,
    DrawChars,
    /// `drawTextRun`: teks editable (`Layout` dengan span) digambar lewat sini.
    DrawRun,
    DrawRunChars,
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
    FontMetrics,
    RunAdvance,
    FontMetricsForText,
    ClipBounds,
    Decode,
    DrawBitmap,
    DrawBitmapRect,
    DecoderCreate,
    DecoderDecode,
    DecoderClose,
    DecoderMimeType,
    /// `ImageDecoder` di atas `InputStream` aset: gambar latar nine-patch.
    DecoderStream,
    DecoderPadding,
    PatchCheck,
    PatchNew,
    PatchDraw,
    Matrix(MatrixCall),
    MeasureBuilder,
    StyleRun,
    ReplacementRun,
    BuildMeasured,
    MeasuredWidth,
    MeasuredCharWidth,
    BreakLines,
    LineCount,
    LineOffset,
    LineWidth,
    LineAscent,
    LineDescent,
    DrawRoundRect,
    CreateColorFilter,
    PaintColorFilter,
}

macro_rules! graphics {
    ($($class:literal $method:literal => $call:expr,)+) => {
        &[
            // Surface milik window: satu per proses.
            ("Landroid/graphics/BLASTBufferQueue;.nativeUpdate:(JJJJI)V", GraphicsCall::SurfaceSize),
            ("Landroid/util/PathParser;.nParseStringForPath:(JLjava/lang/String;I)V", GraphicsCall::PathParse),
            ("Landroid/view/Surface;.nativeLockCanvas:(JLandroid/graphics/Canvas;Landroid/graphics/Rect;)J", GraphicsCall::LockCanvas),
            ("Landroid/view/Surface;.nativeUnlockCanvasAndPost:(JLandroid/graphics/Canvas;)V", GraphicsCall::PostCanvas),
            $((concat!("Landroid/graphics/", $class, ";.", $method), $call),)+
        ]
    };
}

pub(super) const NATIVES: &[(&str, GraphicsCall)] = graphics! {
    "Bitmap" "nativeCreate:([IIIIIIZJ)Landroid/graphics/Bitmap;" => GraphicsCall::CreateBitmap,
    "Bitmap" "nativeGetPixel:(JII)I" => GraphicsCall::GetPixel,
    "Bitmap" "nativeErase:(JI)V" => GraphicsCall::Erase,
    "Bitmap" "nativeRecycle:(J)V" => GraphicsCall::Recycle,
    "Bitmap" "nativeConfig:(J)I" => GraphicsCall::Config,
    "Canvas" "nInitRaster:(J)J" => GraphicsCall::CreateCanvas,
    "Canvas" "nSetBitmap:(JJ)V" => GraphicsCall::CanvasBitmap,
    "BaseCanvas" "nDrawColor:(JII)V" => GraphicsCall::DrawColor,
    "BaseCanvas" "nDrawRect:(JFFFFJ)V" => GraphicsCall::DrawRect,
    "BaseCanvas" "nDrawPath:(JJJ)V" => GraphicsCall::DrawPath,
    "BaseCanvas" "nDrawCircle:(JFFFJ)V" => GraphicsCall::DrawCircle,
    "Path" "nInit:()J" => GraphicsCall::PathNew,
    "Path" "nComputeBounds:(JLandroid/graphics/RectF;)V" => GraphicsCall::PathBounds,
    "Path" "nInit:(J)J" => GraphicsCall::PathCopy,
    "Path" "nReset:(J)V" => GraphicsCall::PathReset,
    "Path" "nRewind:(J)V" => GraphicsCall::PathReset,
    "Path" "nMoveTo:(JFF)V" => GraphicsCall::PathMoveTo,
    "Path" "nLineTo:(JFF)V" => GraphicsCall::PathLineTo,
    "Path" "nQuadTo:(JFFFF)V" => GraphicsCall::PathQuadTo,
    "Path" "nCubicTo:(JFFFFFF)V" => GraphicsCall::PathCubicTo,
    "Path" "nClose:(J)V" => GraphicsCall::PathClose,
    "Path" "nAddRect:(JFFFFI)V" => GraphicsCall::PathAddRect,
    "Path" "nIsEmpty:(J)Z" => GraphicsCall::PathIsEmpty,
    "Paint" "nInit:()J" => GraphicsCall::PaintNew,
    "Paint" "nInitWithPaint:(J)J" => GraphicsCall::PaintCopy,
    "Paint" "nReset:(J)V" => GraphicsCall::PaintReset,
    "Paint" "nSet:(JJ)V" => GraphicsCall::PaintSet,
    "Paint" "nSetColor:(JI)V" => GraphicsCall::PaintColor,
    "Paint" "nSetAlpha:(JI)V" => GraphicsCall::PaintAlpha,
    "Paint" "nSetAntiAlias:(JZ)V" => GraphicsCall::PaintAntiAlias,
    "Paint" "nGetFlags:(J)I" => GraphicsCall::PaintFlags,
    "Paint" "nSetFlags:(JI)V" => GraphicsCall::PaintSetFlags,
    "Paint" "nGetTextSize:(J)F" => GraphicsCall::PaintTextSize,
    "Paint" "nSetTextSize:(JF)V" => GraphicsCall::PaintSetTextSize,
    "Paint" "nAscent:(J)F" => GraphicsCall::Ascent,
    "Paint" "nDescent:(J)F" => GraphicsCall::Descent,
    "Paint" "nGetTextRunCursor:(JLjava/lang/String;IIIII)I" => GraphicsCall::TextCursor,
    "Paint" "nGetTextRunCursor:(J[CIIIII)I" => GraphicsCall::TextCursorChars,
    "Paint" "nGetTextAdvances:(JLjava/lang/String;IIIII[FI)F" => GraphicsCall::TextAdvances,
    "BaseCanvas" "nDrawText:(JLjava/lang/String;IIFFIJ)V" => GraphicsCall::DrawText,
    "Canvas" "nGetWidth:(J)I" => GraphicsCall::Width,
    "Canvas" "nGetHeight:(J)I" => GraphicsCall::Height,
    "Canvas" "nSave:(JI)I" => GraphicsCall::Save,
    // shortcut: layer digambar langsung, tanpa alpha-nya; menu tidak memudar saat muncul.
    "Canvas" "nSaveLayer:(JFFFFJ)I" => GraphicsCall::Save,
    "Canvas" "nSaveLayerAlpha:(JFFFFI)I" => GraphicsCall::Save,
    "Canvas" "nRestore:(J)Z" => GraphicsCall::Restore,
    "Canvas" "nRestoreToCount:(JI)V" => GraphicsCall::RestoreToCount,
    "Canvas" "nGetSaveCount:(J)I" => GraphicsCall::SaveCount,
    "Canvas" "nTranslate:(JFF)V" => GraphicsCall::Translate,
    "Canvas" "nScale:(JFF)V" => GraphicsCall::Scale,
    "Canvas" "nRotate:(JF)V" => GraphicsCall::Rotate,
    "Canvas" "nSkew:(JFF)V" => GraphicsCall::Skew,
    "Canvas" "nClipRect:(JFFFFI)Z" => GraphicsCall::ClipRect,
    "Canvas" "nQuickReject:(JFFFF)Z" => GraphicsCall::QuickReject,
    "Paint" "nGetRunCharacterAdvance:(J[CIIIIZI[FILandroid/graphics/RectF;Landroid/graphics/Paint$RunInfo;)F" => GraphicsCall::RunAdvance,
    "Paint" "nGetFontMetricsIntForText:(JLjava/lang/String;IIIIZLandroid/graphics/Paint$FontMetricsInt;)V" => GraphicsCall::FontMetricsForText,
    "Canvas" "nGetClipBounds:(JLandroid/graphics/Rect;)Z" => GraphicsCall::ClipBounds,
    "Paint" "nGetFontMetricsIntForText:(J[CIIIIZLandroid/graphics/Paint$FontMetricsInt;)V" => GraphicsCall::FontMetricsForText,
    "BaseCanvas" "nDrawRoundRect:(JFFFFFFJ)V" => GraphicsCall::DrawRoundRect,
    "BlendModeColorFilter" "native_CreateBlendModeFilter:(II)J" => GraphicsCall::CreateColorFilter,
    "PorterDuffColorFilter" "native_CreateBlendModeFilter:(II)J" => GraphicsCall::CreateColorFilter,
    "Paint" "nSetColorFilter:(JJ)J" => GraphicsCall::PaintColorFilter,
    "BaseCanvas" "nDrawText:(J[CIIFFIJ)V" => GraphicsCall::DrawChars,
    "BaseCanvas" "nDrawTextRun:(JLjava/lang/String;IIIIFFZJ)V" => GraphicsCall::DrawRun,
    "BaseCanvas" "nDrawTextRun:(J[CIIIIFFZJJ)V" => GraphicsCall::DrawRunChars,
    "BitmapFactory" "nativeDecodeByteArray:([BIILandroid/graphics/BitmapFactory$Options;JJ)Landroid/graphics/Bitmap;" => GraphicsCall::Decode,
    "BaseCanvas" "nDrawBitmap:(JJFFJIII)V" => GraphicsCall::DrawBitmap,
    "BaseCanvas" "nDrawBitmap:(JJFFFFFFFFJII)V" => GraphicsCall::DrawBitmapRect,
    "ImageDecoder" "nCreate:(JZLandroid/graphics/ImageDecoder$Source;)Landroid/graphics/ImageDecoder;" => GraphicsCall::DecoderCreate,
    "ImageDecoder" "nDecodeBitmap:(JLandroid/graphics/ImageDecoder;ZIILandroid/graphics/Rect;ZIZZZJZJ)Landroid/graphics/Bitmap;" => GraphicsCall::DecoderDecode,
    "ImageDecoder" "nClose:(J)V" => GraphicsCall::DecoderClose,
    "ImageDecoder" "nCreate:(Ljava/io/InputStream;[BZLandroid/graphics/ImageDecoder$Source;)Landroid/graphics/ImageDecoder;" => GraphicsCall::DecoderStream,
    "ImageDecoder" "nGetPadding:(JLandroid/graphics/Rect;)V" => GraphicsCall::DecoderPadding,
    "NinePatch" "isNinePatchChunk:([B)Z" => GraphicsCall::PatchCheck,
    "NinePatch" "validateNinePatchChunk:([B)J" => GraphicsCall::PatchNew,
    "BaseCanvas" "nDrawNinePatch:(JJJFFFFJII)V" => GraphicsCall::PatchDraw,
    "ImageDecoder" "nGetMimeType:(J)Ljava/lang/String;" => GraphicsCall::DecoderMimeType,
    "text/MeasuredText$Builder" "nInitBuilder:()J" => GraphicsCall::MeasureBuilder,
    "text/MeasuredText$Builder" "nAddStyleRun:(JJIIZIIZ)V" => GraphicsCall::StyleRun,
    "text/MeasuredText$Builder" "nAddReplacementRun:(JJIIF)V" => GraphicsCall::ReplacementRun,
    "text/MeasuredText$Builder" "nBuildMeasuredText:(JJ[CZZZZ)J" => GraphicsCall::BuildMeasured,
    "text/MeasuredText" "nGetWidth:(JII)F" => GraphicsCall::MeasuredWidth,
    "text/MeasuredText" "nGetCharWidthAt:(JI)F" => GraphicsCall::MeasuredCharWidth,
    "text/LineBreaker" "nComputeLineBreaks:(J[CJIFIF[FFI)J" => GraphicsCall::BreakLines,
    "text/LineBreaker" "nGetLineCount:(J)I" => GraphicsCall::LineCount,
    "text/LineBreaker" "nGetLineBreakOffset:(JI)I" => GraphicsCall::LineOffset,
    "text/LineBreaker" "nGetLineWidth:(JI)F" => GraphicsCall::LineWidth,
    "text/LineBreaker" "nGetLineAscent:(JI)F" => GraphicsCall::LineAscent,
    "text/LineBreaker" "nGetLineDescent:(JI)F" => GraphicsCall::LineDescent,
    "Paint" "nGetFontMetricsInt:(JLandroid/graphics/Paint$FontMetricsInt;Z)I" => GraphicsCall::FontMetricsInt,
    "Paint" "nGetFontMetrics:(JLandroid/graphics/Paint$FontMetrics;Z)F" => GraphicsCall::FontMetrics,
    "Matrix$ExtraNatives" "nCreate:(J)J" => GraphicsCall::Matrix(MatrixCall::Create),
    "Matrix" "nReset:(J)V" => GraphicsCall::Matrix(MatrixCall::Reset),
    "Matrix" "nSetConcat:(JJJ)V" => GraphicsCall::Matrix(MatrixCall::SetConcat),
    "Matrix" "nIsIdentity:(J)Z" => GraphicsCall::Matrix(MatrixCall::IsIdentity),
    "Matrix" "nGetValues:(J[F)V" => GraphicsCall::Matrix(MatrixCall::GetValues),
    "Matrix" "nSetValues:(J[F)V" => GraphicsCall::Matrix(MatrixCall::SetValues),
    "Matrix" "nSetRectToRect:(JLandroid/graphics/RectF;Landroid/graphics/RectF;I)Z" => GraphicsCall::Matrix(MatrixCall::RectToRect),
    "Canvas" "nConcat:(JJ)V" => GraphicsCall::Matrix(MatrixCall::CanvasConcat),
    "Matrix" "nSet:(JJ)V" => GraphicsCall::Matrix(MatrixCall::Apply(How::Set, Shape::Other)),
    "Matrix" "nPreConcat:(JJ)V" => GraphicsCall::Matrix(MatrixCall::Apply(How::Pre, Shape::Other)),
    "Matrix" "nPostConcat:(JJ)V" => GraphicsCall::Matrix(MatrixCall::Apply(How::Post, Shape::Other)),
    "Matrix" "nSetTranslate:(JFF)V" => GraphicsCall::Matrix(MatrixCall::Apply(How::Set, Shape::Translate)),
    "Matrix" "nSetScale:(JFF)V" => GraphicsCall::Matrix(MatrixCall::Apply(How::Set, Shape::Scale)),
    "Matrix" "nSetScale:(JFFFF)V" => GraphicsCall::Matrix(MatrixCall::Apply(How::Set, Shape::ScaleAround)),
    "Matrix" "nSetRotate:(JF)V" => GraphicsCall::Matrix(MatrixCall::Apply(How::Set, Shape::Rotate)),
    "Matrix" "nSetRotate:(JFFF)V" => GraphicsCall::Matrix(MatrixCall::Apply(How::Set, Shape::RotateAround)),
    "Matrix" "nPreTranslate:(JFF)V" => GraphicsCall::Matrix(MatrixCall::Apply(How::Pre, Shape::Translate)),
    "Matrix" "nPreScale:(JFF)V" => GraphicsCall::Matrix(MatrixCall::Apply(How::Pre, Shape::Scale)),
    "Matrix" "nPreScale:(JFFFF)V" => GraphicsCall::Matrix(MatrixCall::Apply(How::Pre, Shape::ScaleAround)),
    "Matrix" "nPreRotate:(JF)V" => GraphicsCall::Matrix(MatrixCall::Apply(How::Pre, Shape::Rotate)),
    "Matrix" "nPreRotate:(JFFF)V" => GraphicsCall::Matrix(MatrixCall::Apply(How::Pre, Shape::RotateAround)),
    "Matrix" "nPostTranslate:(JFF)V" => GraphicsCall::Matrix(MatrixCall::Apply(How::Post, Shape::Translate)),
    "Matrix" "nPostScale:(JFF)V" => GraphicsCall::Matrix(MatrixCall::Apply(How::Post, Shape::Scale)),
    "Matrix" "nPostScale:(JFFFF)V" => GraphicsCall::Matrix(MatrixCall::Apply(How::Post, Shape::ScaleAround)),
    "Matrix" "nPostRotate:(JF)V" => GraphicsCall::Matrix(MatrixCall::Apply(How::Post, Shape::Rotate)),
    "Matrix" "nPostRotate:(JFFF)V" => GraphicsCall::Matrix(MatrixCall::Apply(How::Post, Shape::RotateAround)),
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
/// `Paint.FILTER_BITMAP_FLAG`.
const FILTER_BITMAP: u32 = 2;
/// `Paint` yang belum diberi ukuran.
const TEXT_SIZE: f32 = 12.0;

pub(super) struct Canvas {
    /// Bitmap yang digambari, kalau ada.
    bitmap: Option<usize>,
    pub(super) state: State,
}

/// Handle adalah nomor urut mulai 1.
#[derive(Default)]
pub(crate) struct Graphics {
    /// Bitmap yang menjadi buffer window.
    /// Bitmap tiap `Surface`, menurut nomor `BLASTBufferQueue`-nya.
    surfaces: std::collections::HashMap<u32, usize>,
    /// Nomor `BLASTBufferQueue` terakhir.
    pub(super) queues: u32,
    pub(super) matrices: Vec<orata_graphics::Matrix>,
    bitmaps: Vec<Bitmap>,
    /// Gambar milik tiap `ImageDecoder`, sampai ditutup.
    decoders: Vec<Option<Decoder>>,
    /// Nine-patch yang sudah divalidasi, tidak pernah dibuang.
    patches: Vec<NinePatch>,
    filters: Vec<(u32, u32)>,
    canvases: Vec<Canvas>,
    paints: Vec<Paint>,
    /// shortcut: tidak pernah dibuang, seperti `paints`.
    paths: Vec<Path>,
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
                if !arguments.first().is_none_or(|a| a.1.is_null())
                    || ![ALPHA_8, ARGB_8888].contains(&word(5))
                {
                    return self.verify_error("hanya bitmap ARGB_8888 kosong yang didukung");
                }
                let Some(bitmap) = Bitmap::new(width, height) else {
                    return self.verify_error("ukuran bitmap ditolak");
                };
                self.java_bitmap(bitmap, ObjRef::NULL)
            }
            // `(data, offset, panjang, options, ...)`. Gambar yang tidak dikenal memberi `null`.
            GraphicsCall::Decode => {
                if !arguments.get(3).is_none_or(|a| a.1.is_null()) {
                    return self.verify_error("BitmapFactory.Options belum didukung");
                }
                let array = arguments.first().map_or(ObjRef::NULL, |a| a.1);
                let (offset, length) = (word(1) as i32, word(2) as i32);
                let values = self.array_values(array, offset, Some(length))?;
                let data: Vec<u8> = values.into_iter().map(|value| value as u8).collect();
                match Bitmap::decode(&data) {
                    Some(bitmap) => self.java_bitmap(bitmap, ObjRef::NULL),
                    None => number(0),
                }
            }
            // `(asset, animasi, source)`.
            GraphicsCall::DecoderCreate => self.decoder(slot(0)),
            // `(stream, penyangga, animasi, source)`.
            GraphicsCall::DecoderStream => {
                // shortcut: hanya aliran aset (`Resources.openRawResource`); yang lain
                // perlu membaca `InputStream` lewat Java.
                let stream = arguments.first().map_or(ObjRef::NULL, |a| a.1);
                let class = self.boot_class(ASSET_STREAM)?;
                if stream.is_null() || self.class_of(stream) != class {
                    return self.verify_error("ImageDecoder dari InputStream ini belum didukung");
                }
                let field = self.boot_field(ASSET_STREAM, "mAssetNativePtr", "J")?;
                let pointer = self.vm().read_raw(stream, field, b'J') as usize;
                self.decoder(pointer.wrapping_sub(1))
            }
            GraphicsCall::DecoderPadding => {
                let decoders = &self.vm().machine.graphics.decoders;
                let Some(decoder) = decoders.get(slot(0)).and_then(Option::as_ref) else {
                    return self.verify_error("handle ImageDecoder tidak dikenal");
                };
                let patch = decoder.chunk.as_deref().and_then(NinePatch::parse);
                // -1 berarti gambar ini tidak punya padding sendiri.
                let padding = patch.map_or([-1; 4], |patch| patch.padding);
                let into = arguments.get(2).map_or(ObjRef::NULL, |a| a.1);
                if into.is_null() {
                    return Err(self.raise(VmError::NullPointer));
                }
                for (name, value) in ["left", "top", "right", "bottom"].into_iter().zip(padding) {
                    let offset = self.boot_field("Landroid/graphics/Rect;", name, "I")?;
                    self.vm().write_raw(into, offset, b'I', value as u32 as u64);
                }
                number(0)
            }
            GraphicsCall::PatchCheck | GraphicsCall::PatchNew => {
                let array = arguments.first().map_or(ObjRef::NULL, |a| a.1);
                let values = self.array_values(array, 0, None)?;
                let bytes: Vec<u8> = values.into_iter().map(|byte| byte as u8).collect();
                let patch = NinePatch::parse(&bytes);
                if matches!(native, GraphicsCall::PatchCheck) {
                    return number(patch.is_some().into());
                }
                let Some(patch) = patch else {
                    return self.verify_error("chunk nine-patch rusak");
                };
                let patches = &mut self.vm().machine.graphics.patches;
                // `NinePatchDrawable` yang sama memvalidasi chunk yang sama berulang kali.
                let at = patches.iter().position(|known| *known == patch);
                let at = at.unwrap_or_else(|| {
                    patches.push(patch);
                    patches.len() - 1
                });
                number(at as u64 + 1)
            }
            // `(canvas, bitmap, chunk, kiri, atas, kanan, bawah, paint, ...)`.
            GraphicsCall::PatchDraw => {
                let target = [6, 7, 8, 9].map(|at| f32::from_bits(word(at)));
                let brush = self.brush(long(10))?;
                let graphics = &mut self.vm().machine.graphics;
                let found = graphics.canvases.get(slot(0));
                let into = found.and_then(|c| c.bitmap);
                let patch = graphics.patches.get(slot(4));
                let pair = into.map(|into| graphics.bitmaps.get_disjoint_mut([into, slot(2)]));
                if let (Some(canvas), Some(patch), Some(Ok([into, source]))) = (found, patch, pair)
                {
                    into.draw_nine(&canvas.state, source, patch, target, brush);
                }
                number(0)
            }
            // `(decoder, objek, postProcess, lebar, tinggi, crop, ...)`.
            GraphicsCall::DecoderDecode => {
                let crop = arguments.get(6).is_some_and(|a| !a.1.is_null());
                if crop || word(3) != 0 {
                    return self.verify_error("crop dan post processor belum didukung");
                }
                let (width, height) = (word(4) as i32, word(5) as i32);
                let decoders = &self.vm().machine.graphics.decoders;
                let Some(decoder) = decoders.get(slot(0)).and_then(Option::as_ref) else {
                    return self.verify_error("handle ImageDecoder tidak dikenal");
                };
                let chunk = decoder.chunk.clone();
                // shortcut: pembagi nine-patch tidak ikut diskala; layar dan resource-nya
                // sama-sama 160 dpi.
                if chunk.is_some() && decoder.bitmap.size() != (width, height) {
                    return self.verify_error("nine-patch yang diskala belum didukung");
                }
                let Some(bitmap) = decoder.bitmap.scaled(width, height) else {
                    return self.verify_error("ukuran bitmap ditolak");
                };
                let chunk = match chunk {
                    Some(chunk) => self.new_bytes(&chunk)?.1,
                    None => ObjRef::NULL,
                };
                self.java_bitmap(bitmap, chunk)
            }
            GraphicsCall::DecoderMimeType => {
                let decoders = &self.vm().machine.graphics.decoders;
                let Some(Decoder { mime, .. }) = decoders.get(slot(0)).and_then(Option::as_ref)
                else {
                    return self.verify_error("handle ImageDecoder tidak dikenal");
                };
                let units: Vec<u16> = mime.encode_utf16().collect();
                self.string_result(&units)
            }
            GraphicsCall::DecoderClose => {
                if let Some(decoder) = self.vm().machine.graphics.decoders.get_mut(slot(0)) {
                    *decoder = None;
                }
                number(0)
            }
            GraphicsCall::MeasureBuilder
            | GraphicsCall::StyleRun
            | GraphicsCall::ReplacementRun
            | GraphicsCall::BuildMeasured
            | GraphicsCall::MeasuredWidth
            | GraphicsCall::MeasuredCharWidth
            | GraphicsCall::BreakLines
            | GraphicsCall::LineCount
            | GraphicsCall::LineOffset
            | GraphicsCall::LineWidth
            | GraphicsCall::LineAscent
            | GraphicsCall::LineDescent => self.text_native(native, arguments),
            GraphicsCall::Matrix(call) => self.matrix_native(call, arguments),
            // `(canvas, bitmap, kiri, atas, paint, ...)` dalam ukuran asli.
            GraphicsCall::DrawBitmap => {
                let (left, top) = (f32::from_bits(word(4)), f32::from_bits(word(5)));
                let size = self
                    .vm()
                    .machine
                    .graphics
                    .bitmaps
                    .get(slot(2))
                    .map(|b| b.size());
                let Some((width, height)) = size else {
                    return self.verify_error("handle Bitmap tidak dikenal");
                };
                let (width, height) = (width as f32, height as f32);
                let source = [0.0, 0.0, width, height];
                let target = [left, top, left + width, top + height];
                self.draw_bitmap(slot(0), slot(2), source, target, long(6))?;
                number(0)
            }
            // `(canvas, bitmap, asal[4], tujuan[4], paint, ...)`.
            GraphicsCall::DrawBitmapRect => {
                let source = [4, 5, 6, 7].map(|at| f32::from_bits(word(at)));
                let target = [8, 9, 10, 11].map(|at| f32::from_bits(word(at)));
                self.draw_bitmap(slot(0), slot(2), source, target, long(12))?;
                number(0)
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
            // `(ptr, surfaceControl, lebar, tinggi, format)`: semuanya `long` kecuali format.
            GraphicsCall::SurfaceSize => {
                let (queue, width, height) = (long(0) as u32, long(4) as i32, long(6) as i32);
                let graphics = &mut self.vm().machine.graphics;
                let current = graphics.surfaces.get(&queue);
                let current = current.and_then(|&at| graphics.bitmaps.get(at));
                if current.is_none_or(|bitmap| bitmap.size() != (width, height))
                    && let Some(bitmap) = Bitmap::new(width, height)
                {
                    // shortcut: bitmap lama tidak dibebaskan; terjadi lagi saat resize dan saat
                    // window baru (menu, dialog) dibuka.
                    graphics.surfaces.insert(queue, graphics.bitmaps.len());
                    graphics.bitmaps.push(bitmap);
                }
                number(0)
            }
            // `Canvas` milik `Surface` diarahkan ke bitmap window. Isinya dipertahankan.
            GraphicsCall::LockCanvas => {
                let field =
                    self.boot_field("Landroid/graphics/BaseCanvas;", "mNativeCanvasWrapper", "J")?;
                let canvas = self.vm().read_raw(arguments[2].1, field, b'J') as usize;
                let surface = self
                    .vm()
                    .machine
                    .graphics
                    .surfaces
                    .get(&(long(0) as u32))
                    .copied();
                let canvas = self.canvas(canvas.wrapping_sub(1))?;
                canvas.bitmap = surface;
                canvas.state = State::default();
                number(long(0))
            }
            // `orata.Input` tahu letak tiap window; ia memanggil balik `layers`.
            GraphicsCall::PostCanvas => {
                self.vm().machine.presented = true;
                let class = self.boot_class("Lorata/Input;")?;
                let found = self.vm().linker.find_method(
                    class,
                    class,
                    "compose",
                    "()V",
                    crate::InvokeKind::Static,
                );
                let method = self.check(found)?;
                self.call(method, &[])?;
                number(0)
            }
            GraphicsCall::Erase => {
                let (bitmap, color) = (slot(0), word(2));
                let bitmaps = &mut self.vm().machine.graphics.bitmaps;
                let Some(bitmap) = bitmaps.get_mut(bitmap) else {
                    return self.verify_error("handle Bitmap tidak dikenal");
                };
                bitmap.draw_color(&State::default(), color, Blend::Src);
                number(0)
            }
            // shortcut: piksel bitmap belum pernah dibebaskan.
            GraphicsCall::Recycle => number(0),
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
            // Gambar cache `View`, dipakai animasi menu.
            GraphicsCall::CanvasBitmap => {
                let bitmap = (long(2) != 0).then(|| slot(2));
                let canvas = self.canvas(slot(0))?;
                canvas.bitmap = bitmap;
                canvas.state = State::default();
                number(0)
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
            // `(canvas, path, paint)`.
            GraphicsCall::DrawPath => {
                let path = self.path(slot(2))?.clone();
                let paint = *self.paint(slot(4))?;
                if let Some((state, bitmap)) = self.target(slot(0)) {
                    // shortcut: selalu diisi; stroke belum.
                    bitmap.fill_path(state, &path, paint.shade(), paint.flags & ANTI_ALIAS != 0);
                }
                number(0)
            }
            // `(canvas, x, y, jari-jari, paint)`: persegi yang sudutnya membulat penuh.
            GraphicsCall::DrawCircle => {
                let [x, y, radius] = [2, 3, 4].map(|at| f32::from_bits(word(at)));
                let paint = *self.paint(slot(5))?;
                if let Some((state, bitmap)) = self.target(slot(0)) {
                    bitmap.fill_round_rect(
                        state,
                        [x - radius, y - radius, x + radius, y + radius],
                        (radius, radius),
                        paint.shade(),
                        paint.flags & ANTI_ALIAS != 0,
                    );
                }
                number(0)
            }
            GraphicsCall::PathParse => {
                let data = String::from_utf16_lossy(&self.units(arguments[2].1)?);
                let Some(path) = Path::from_svg(&data) else {
                    return self.verify_error("data path tidak sah");
                };
                *self.path(slot(0))? = path;
                number(0)
            }
            GraphicsCall::PathBounds => {
                let bounds = self.path(slot(0))?.bounds();
                for (name, value) in ["left", "top", "right", "bottom"].into_iter().zip(bounds) {
                    let field = self.boot_field("Landroid/graphics/RectF;", name, "F")?;
                    self.vm()
                        .write_raw(arguments[2].1, field, b'F', value.to_bits().into());
                }
                number(0)
            }
            GraphicsCall::PathNew => number(self.add_path(Path::default())),
            GraphicsCall::PathCopy => {
                let path = match long(0) {
                    0 => Path::default(),
                    _ => self.path(slot(0))?.clone(),
                };
                number(self.add_path(path))
            }
            GraphicsCall::PathReset => {
                self.path(slot(0))?.reset();
                number(0)
            }
            GraphicsCall::PathClose => {
                self.path(slot(0))?.close();
                number(0)
            }
            GraphicsCall::PathIsEmpty => number(self.path(slot(0))?.is_empty().into()),
            GraphicsCall::PathMoveTo
            | GraphicsCall::PathLineTo
            | GraphicsCall::PathQuadTo
            | GraphicsCall::PathCubicTo
            | GraphicsCall::PathAddRect => {
                let value = |at: usize| f32::from_bits(word(at));
                let points = [2, 3, 4, 5, 6, 7].map(value);
                let [a, b, c, d, ..] = points;
                let path = self.path(slot(0))?;
                match native {
                    GraphicsCall::PathMoveTo => path.move_to(a, b),
                    GraphicsCall::PathLineTo => path.line_to(a, b),
                    GraphicsCall::PathQuadTo => path.quad_to([a, b, c, d]),
                    GraphicsCall::PathCubicTo => path.cubic_to(points),
                    // shortcut: arah putarnya diabaikan.
                    _ => path.add_rect([a, b, c, d]),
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
            // Tidak `static`: `(this, paint, teks, awalKonteks, akhir atau jumlah, arah, offset, pilihan)`.
            GraphicsCall::TextCursor | GraphicsCall::TextCursorChars => {
                let text = arguments.get(3).map_or(ObjRef::NULL, |a| a.1);
                let (start, second) = (word(4) as i32, word(5) as i32);
                let (units, end): (Vec<u16>, i32) = if matches!(native, GraphicsCall::TextCursor) {
                    (self.units(text)?, second)
                } else {
                    let array = self.array_values(text, 0, None)?;
                    let units = array.into_iter().map(|unit| unit as u16).collect();
                    (units, start.saturating_add(second))
                };
                number((cursor(&units, start, end, word(7) as i32, word(8)) as u32).into())
            }
            // `(canvas, teks, awal, akhir, x, y, bidi, paint)`.
            // `String` memberi `(awal, akhir)`, `char[]` memberi `(indeks, jumlah)`.
            GraphicsCall::DrawText
            | GraphicsCall::DrawChars
            | GraphicsCall::DrawRun
            | GraphicsCall::DrawRunChars => {
                let text = match native {
                    GraphicsCall::DrawText | GraphicsCall::DrawRun => {
                        self.substring(arguments, 2, word(3), word(4))?
                    }
                    _ => {
                        let array = arguments.get(2).map_or(ObjRef::NULL, |a| a.1);
                        let (from, count) = (word(3) as i32, word(4) as i32);
                        utf16(&self.array_values(array, from, Some(count))?)
                    }
                };
                // Bentuk "run" membawa rentang konteks sebelum posisinya.
                let (x, paint) = match native {
                    GraphicsCall::DrawText | GraphicsCall::DrawChars => (5, 8),
                    _ => (7, 10),
                };
                let at = (f32::from_bits(word(x)), f32::from_bits(word(x + 1)));
                let paint = *self.paint(slot(paint))?;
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
            GraphicsCall::FontMetrics => {
                let size = self.paint(slot(0))?.text_size;
                let metrics = self.font()?.metrics(size);
                let into = arguments.get(2).map_or(ObjRef::NULL, |a| a.1);
                if !into.is_null() {
                    let values = [
                        ("top", metrics.top),
                        ("ascent", metrics.ascent),
                        ("descent", metrics.descent),
                        ("bottom", metrics.bottom),
                        ("leading", metrics.leading),
                    ];
                    for (name, value) in values {
                        let class = "Landroid/graphics/Paint$FontMetrics;";
                        let offset = self.boot_field(class, name, "F")?;
                        self.vm()
                            .write_raw(into, offset, b'F', value.to_bits().into());
                    }
                }
                let spacing = metrics.descent - metrics.ascent + metrics.leading;
                number(spacing.to_bits().into())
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
    pub(super) fn font(&mut self) -> Exec<&Font> {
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

    fn add_path(&mut self, path: Path) -> u64 {
        let paths = &mut self.vm().machine.graphics.paths;
        paths.push(path);
        paths.len() as u64
    }

    fn path(&mut self, slot: usize) -> Exec<&mut Path> {
        if slot >= self.vm().machine.graphics.paths.len() {
            return self.verify_error("handle Path tidak dikenal");
        }
        Ok(&mut self.vm().machine.graphics.paths[slot])
    }

    fn paint(&mut self, slot: usize) -> Exec<&mut Paint> {
        if slot >= self.vm().machine.graphics.paints.len() {
            return self.verify_error("handle Paint tidak dikenal");
        }
        Ok(&mut self.vm().machine.graphics.paints[slot])
    }

    /// `ImageDecoder` di atas aset yang sedang terbuka.
    fn decoder(&mut self, asset: usize) -> Exec<(u64, ObjRef)> {
        let files = &self.vm().machine.assets.files;
        let Some(file) = files.get(asset).and_then(Option::as_ref) else {
            return self.verify_error("handle aset tidak dikenal");
        };
        let chunk = NinePatch::chunk(file.rest()).map(<[u8]>::to_vec);
        let Some(bitmap) = Bitmap::decode(file.rest()) else {
            let message = "format gambar tidak dikenal".to_string();
            return Err(self.throw("Ljava/io/IOException;", Some(message)));
        };
        let (width, height) = bitmap.size();
        let mime = mime_type(file.rest());
        let decoders = &mut self.vm().machine.graphics.decoders;
        decoders.push(Some(Decoder {
            bitmap,
            mime,
            chunk,
        }));
        let handle = decoders.len() as u32;
        let class = self.boot_class("Landroid/graphics/ImageDecoder;")?;
        let values = [handle, 0, width as u32, height as u32, 0, 0];
        let object = self.construct_class(
            class,
            "(JIIZZ)V",
            &values.map(|value| (value, ObjRef::NULL)),
        )?;
        Ok((object.0.into(), object))
    }

    /// Mendaftarkan `bitmap` dan membuat objek `android.graphics.Bitmap` untuknya; `chunk`
    /// `byte[]` nine-patch atau null.
    fn java_bitmap(&mut self, bitmap: Bitmap, chunk: ObjRef) -> Exec<(u64, ObjRef)> {
        let (width, height) = bitmap.size();
        let bitmaps = &mut self.vm().machine.graphics.bitmaps;
        bitmaps.push(bitmap);
        let handle = bitmaps.len() as u32;
        let class = self.boot_class("Landroid/graphics/Bitmap;")?;
        let values = [handle, 0, width as u32, height as u32, DENSITY, 1, 0, 0];
        let mut values = values.map(|value| (value, ObjRef::NULL));
        values[6] = (chunk.0, chunk);
        let object = self.construct_class(
            class,
            "(JIIIZ[BLandroid/graphics/NinePatch$InsetStruct;)V",
            &values,
        )?;
        Ok((object.0.into(), object))
    }

    /// `paint` 0 berarti tanpa `Paint`.
    fn brush(&mut self, paint: u64) -> Exec<Brush> {
        if paint == 0 {
            return Ok(Brush {
                alpha: 0xFF,
                filter: None,
                smooth: false,
            });
        }
        let paint = self.paint((paint as usize).wrapping_sub(1))?;
        Ok(Brush {
            alpha: (paint.color >> 24) as u8,
            filter: paint.filter,
            smooth: paint.flags & FILTER_BITMAP != 0,
        })
    }

    /// `paint` 0 berarti tanpa `Paint`.
    fn draw_bitmap(
        &mut self,
        canvas: usize,
        bitmap: usize,
        source: [f32; 4],
        target: [f32; 4],
        paint: u64,
    ) -> Exec {
        let brush = self.brush(paint)?;
        let graphics = &mut self.vm().machine.graphics;
        let Some(canvas) = graphics.canvases.get(canvas) else {
            return self.verify_error("handle Canvas tidak dikenal");
        };
        let Some(into) = canvas.bitmap else {
            return Ok(());
        };
        let Ok([into, from]) = graphics.bitmaps.get_disjoint_mut([into, bitmap]) else {
            return self.verify_error("Bitmap tidak dikenal atau digambar ke dirinya sendiri");
        };
        into.draw_bitmap(&canvas.state, from, source, target, brush);
        Ok(())
    }

    pub(super) fn text_size(&mut self, paint: usize) -> Exec<f32> {
        Ok(self.paint(paint)?.text_size)
    }

    pub(super) fn canvas(&mut self, slot: usize) -> Exec<&mut Canvas> {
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

/// Tipe gambar dari byte pembukanya. Hanya dipanggil untuk data yang berhasil di-decode.
fn mime_type(data: &[u8]) -> &'static str {
    match data {
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [0xFF, 0xD8, ..] => "image/jpeg",
        [b'G', b'I', b'F', ..] => "image/gif",
        [b'R', b'I', b'F', b'F', ..] => "image/webp",
        [b'B', b'M', ..] => "image/bmp",
        _ => "image/*",
    }
}

/// Isi `char[]` sebagai teks.
/// `Paint.getTextRunCursor`: batas karakter di `[start, end]` menurut pilihan `CURSOR_*`.
///
/// shortcut: hanya pasangan surrogate yang dianggap satu karakter. Gabungan seperti emoji
/// ber-ZWJ butuh pemecahan grapheme penuh.
fn cursor(units: &[u16], start: i32, end: i32, offset: i32, option: u32) -> i32 {
    let boundary = |at: &i32| {
        *at == start
            || *at == end
            || !units
                .get(*at as usize)
                .is_some_and(|unit| (0xDC00..=0xDFFF).contains(unit))
    };
    match option {
        // AFTER, AT_OR_AFTER
        0 => (offset.saturating_add(1)..end)
            .find(boundary)
            .unwrap_or(end),
        1 => (offset..end).find(boundary).unwrap_or(end),
        // BEFORE, AT_OR_BEFORE
        2 => (start..offset).rev().find(boundary).unwrap_or(start),
        3 => (start..=offset).rev().find(boundary).unwrap_or(start),
        // AT
        _ if boundary(&offset) => offset,
        _ => -1,
    }
}

fn utf16(units: &[u64]) -> String {
    char::decode_utf16(units.iter().map(|&unit| unit as u16))
        .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

/// Lebar maju per satuan UTF-16. Separuh kedua pasangan surrogate bernilai 0.
///
/// shortcut: per karakter tanpa shaping, jadi tanpa kerning, ligatur, dan gabungan diakritik.
pub(super) fn advances(font: &Font, units: &[u64], size: f32) -> Vec<f32> {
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

impl Cx<'_, '_, '_, '_> {
    /// `orata.Input.layers`: `count` triple (nomor surface, x, y), window terbawah dulu.
    /// Yang pertama menentukan ukuran frame.
    pub(super) fn present_layers(&mut self, array: ObjRef, count: usize) -> Exec<()> {
        let mut values = Vec::with_capacity(count * 3);
        for index in 0..count * 3 {
            let slot = self.vm().element(array, index as i32);
            let (at, ty) = self.check(slot)?;
            values.push(self.vm().read_raw(array, at, ty) as u32 as i32);
        }
        let machine = &mut self.vm().machine;
        let graphics = &machine.graphics;
        let layers: Vec<(&Bitmap, i32, i32)> = values
            .as_chunks::<3>()
            .0
            .iter()
            .filter_map(|layer| {
                let at = graphics.surfaces.get(&(layer[0] as u32))?;
                Some((graphics.bitmaps.get(*at)?, layer[1], layer[2]))
            })
            .collect();
        let (Some(&(base, ..)), Some(present)) = (layers.first(), &mut machine.present) else {
            return Ok(());
        };
        let (width, height) = base.size();
        let composed = (layers.len() > 1).then(|| {
            let mut frame = Bitmap::new(width, height)?;
            for &(layer, x, y) in &layers {
                frame.compose(layer, x, y);
            }
            Some(frame)
        });
        let pixels = match &composed {
            Some(Some(frame)) => frame.pixels(),
            _ => base.pixels(),
        };
        // Kegagalan window tidak menghentikan aplikasinya.
        if let Err(error) = present(width as u32, height as u32, pixels) {
            eprintln!("orata-vm: tampilkan window: {error}");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_cursor_steps_over_a_surrogate_pair() {
        let units: Vec<u16> = "a\u{1F600}b".encode_utf16().collect();
        assert_eq!(super::cursor(&units, 0, 4, 1, 0), 3);
        assert_eq!(super::cursor(&units, 0, 4, 3, 2), 1);
        assert_eq!(super::cursor(&units, 0, 4, 2, 4), -1);
    }
}
