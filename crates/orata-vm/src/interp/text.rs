//! Native `android.graphics.text`: `MeasuredText` dan `LineBreaker`, di balik `StaticLayout`.

use super::Exec;
use super::graphics::{GraphicsCall, advances};
use super::lines::break_lines;
use crate::heap::ObjRef;

/// Satu satuan UTF-16 yang sudah diukur.
#[derive(Clone, Copy, Default)]
struct Unit {
    width: f32,
    ascent: f32,
    descent: f32,
}

struct Run {
    start: usize,
    end: usize,
    size: f32,
    /// Lebar tetap untuk teks pengganti, misalnya gambar di dalam teks.
    replacement: Option<f32>,
}

struct Line {
    end: usize,
    width: f32,
    ascent: f32,
    descent: f32,
}

/// Handle adalah nomor urut mulai 1. shortcut: tidak pernah dibebaskan.
#[derive(Default)]
pub(crate) struct Texts {
    builders: Vec<Vec<Run>>,
    measured: Vec<Vec<Unit>>,
    breaks: Vec<Vec<Line>>,
}

impl super::thread::Cx<'_, '_, '_, '_> {
    pub(super) fn text_native(
        &mut self,
        native: GraphicsCall,
        arguments: &[(u32, ObjRef)],
    ) -> Exec<(u64, ObjRef)> {
        let word = |at: usize| arguments.get(at).map_or(0, |a| a.0);
        let object = |at: usize| arguments.get(at).map_or(ObjRef::NULL, |a| a.1);
        let long = |at: usize| u64::from(word(at)) | u64::from(word(at + 1)) << 32;
        let slot = |at: usize| (long(at) as usize).wrapping_sub(1);
        let number = |value: u64| Ok((value, ObjRef::NULL));
        match native {
            GraphicsCall::MeasureBuilder => {
                let builders = &mut self.vm().machine.texts.builders;
                builders.push(Vec::new());
                number(builders.len() as u64)
            }
            // `(builder, paint, gaya, gayaKata, hyphenation, awal, akhir, rtl)`.
            GraphicsCall::StyleRun => {
                let size = self.text_size(slot(2))?;
                let run = Run {
                    start: word(7) as usize,
                    end: word(8) as usize,
                    size,
                    replacement: None,
                };
                self.add_run(slot(0), run)?;
                number(0)
            }
            // `(builder, paint, awal, akhir, lebar)`.
            GraphicsCall::ReplacementRun => {
                let size = self.text_size(slot(2))?;
                let run = Run {
                    start: word(4) as usize,
                    end: word(5) as usize,
                    size,
                    replacement: Some(f32::from_bits(word(6))),
                };
                self.add_run(slot(0), run)?;
                number(0)
            }
            // `(builder, petunjuk, char[], ...)`.
            GraphicsCall::BuildMeasured => {
                let chars = self.array_values(object(4), 0, None)?;
                let runs = match self.vm().machine.texts.builders.get_mut(slot(0)) {
                    Some(runs) => std::mem::take(runs),
                    None => return self.verify_error("handle MeasuredText tidak dikenal"),
                };
                let mut units = vec![Unit::default(); chars.len()];
                for run in runs {
                    let (Some(into), Some(text)) = (
                        units.get_mut(run.start..run.end),
                        chars.get(run.start..run.end),
                    ) else {
                        return self.verify_error("rentang teks di luar array");
                    };
                    let font = self.font()?;
                    let metrics = font.metrics(run.size);
                    let widths = match run.replacement {
                        Some(width) => vec![width],
                        None => advances(font, text, run.size),
                    };
                    let widths = widths.into_iter().chain(std::iter::repeat(0.0));
                    for (unit, width) in into.iter_mut().zip(widths) {
                        *unit = Unit {
                            width,
                            ascent: metrics.ascent,
                            descent: metrics.descent,
                        };
                    }
                }
                let measured = &mut self.vm().machine.texts.measured;
                measured.push(units);
                number(measured.len() as u64)
            }
            // `(measured, awal, akhir)`.
            GraphicsCall::MeasuredWidth => {
                let units = self.vm().machine.texts.measured.get(slot(0));
                let range = units.and_then(|u| u.get(word(2) as usize..word(3) as usize));
                let Some(range) = range else {
                    return self.verify_error("rentang teks di luar MeasuredText");
                };
                number(range.iter().map(|u| u.width).sum::<f32>().to_bits().into())
            }
            GraphicsCall::MeasuredCharWidth => {
                let units = self.vm().machine.texts.measured.get(slot(0));
                let Some(unit) = units.and_then(|u| u.get(word(2) as usize)) else {
                    return self.verify_error("posisi di luar MeasuredText");
                };
                number(unit.width.to_bits().into())
            }
            // `(breaker, char[], measured, panjang, lebarPertama, jumlahBarisPertama, lebar, ...)`.
            GraphicsCall::BreakLines => {
                let length = word(5) as i32;
                let chars = self.array_values(object(2), 0, Some(length))?;
                let chars: Vec<u16> = chars.into_iter().map(|c| c as u16).collect();
                let (first, first_count) = (f32::from_bits(word(6)), word(7) as usize);
                let rest = f32::from_bits(word(8));
                let texts = &mut self.vm().machine.texts;
                let Some(units) = texts.measured.get(slot(3)) else {
                    return self.verify_error("handle MeasuredText tidak dikenal");
                };
                let widths: Vec<f32> = units.iter().map(|u| u.width).collect();
                let limit = |line| if line < first_count { first } else { rest };
                let mut start = 0;
                let lines = break_lines(&chars, &widths, limit)
                    .into_iter()
                    .map(|(end, width)| {
                        let line = units.get(start..end).unwrap_or_default();
                        start = end;
                        Line {
                            end,
                            width,
                            ascent: line.iter().map(|u| u.ascent).fold(0.0, f32::min),
                            descent: line.iter().map(|u| u.descent).fold(0.0, f32::max),
                        }
                    })
                    .collect();
                texts.breaks.push(lines);
                number(texts.breaks.len() as u64)
            }
            GraphicsCall::LineCount => {
                let lines = self.vm().machine.texts.breaks.get(slot(0));
                number(lines.map_or(0, Vec::len) as u64)
            }
            GraphicsCall::LineOffset
            | GraphicsCall::LineWidth
            | GraphicsCall::LineAscent
            | GraphicsCall::LineDescent => {
                let lines = self.vm().machine.texts.breaks.get(slot(0));
                let Some(line) = lines.and_then(|l| l.get(word(2) as usize)) else {
                    return self.verify_error("nomor baris di luar hasil");
                };
                number(match native {
                    GraphicsCall::LineOffset => line.end as u64,
                    GraphicsCall::LineWidth => line.width.to_bits().into(),
                    GraphicsCall::LineAscent => line.ascent.to_bits().into(),
                    _ => line.descent.to_bits().into(),
                })
            }
            _ => self.verify_error("native grafis belum ditangani"),
        }
    }

    fn add_run(&mut self, builder: usize, run: Run) -> Exec {
        match self.vm().machine.texts.builders.get_mut(builder) {
            Some(runs) => {
                runs.push(run);
                Ok(())
            }
            None => self.verify_error("handle MeasuredText tidak dikenal"),
        }
    }
}
