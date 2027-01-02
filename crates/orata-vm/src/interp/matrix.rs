//! Native `android.graphics.Matrix`.

use orata_graphics::{Matrix, Op};

use super::Exec;
use super::thread::Cx;
use crate::heap::ObjRef;
use crate::vm::VmError;

/// Matriks yang dibentuk dari argumen sebuah native.
#[derive(Debug, Clone, Copy)]
pub(super) enum Shape {
    Translate,
    Scale,
    ScaleAround,
    Rotate,
    RotateAround,
    Other,
}

/// Cara matriks itu digabung dengan yang lama.
#[derive(Debug, Clone, Copy)]
pub(super) enum How {
    Set,
    Pre,
    Post,
}

#[derive(Debug, Clone, Copy)]
pub(super) enum MatrixCall {
    Create,
    Apply(How, Shape),
    Reset,
    SetConcat,
    IsIdentity,
    GetValues,
    SetValues,
    RectToRect,
    CanvasConcat,
}

impl Cx<'_, '_, '_, '_> {
    pub(super) fn matrix_native(
        &mut self,
        call: MatrixCall,
        arguments: &[(u32, ObjRef)],
    ) -> Exec<(u64, ObjRef)> {
        let word = |at: usize| arguments.get(at).map_or(0, |a| a.0);
        let object = |at: usize| arguments.get(at).map_or(ObjRef::NULL, |a| a.1);
        let float = |at: usize| f32::from_bits(word(at));
        let long = |at: usize| u64::from(word(at)) | u64::from(word(at + 1)) << 32;
        let number = |value: u64| Ok((value, ObjRef::NULL));
        match call {
            // Argumen: matriks yang disalin, atau 0.
            MatrixCall::Create => {
                let matrix = match long(0) {
                    0 => Matrix::default(),
                    source => self.matrix(source)?,
                };
                let matrices = &mut self.vm().machine.graphics.matrices;
                matrices.push(matrix);
                number(matrices.len() as u64)
            }
            MatrixCall::Reset => {
                self.set_matrix(long(0), Matrix::default())?;
                number(0)
            }
            MatrixCall::Apply(how, shape) => {
                let new = match shape {
                    Shape::Translate => Matrix::translate(float(2), float(3)),
                    Shape::Scale => Matrix::scale(float(2), float(3), 0.0, 0.0),
                    Shape::ScaleAround => Matrix::scale(float(2), float(3), float(4), float(5)),
                    Shape::Rotate => Matrix::rotate(float(2), 0.0, 0.0),
                    Shape::RotateAround => Matrix::rotate(float(2), float(3), float(4)),
                    Shape::Other => self.matrix(long(2))?,
                };
                let old = self.matrix(long(0))?;
                let result = match how {
                    How::Set => new,
                    How::Pre => old.times(new),
                    How::Post => new.times(old),
                };
                self.set_matrix(long(0), result)?;
                number(0)
            }
            MatrixCall::SetConcat => {
                let result = self.matrix(long(2))?.times(self.matrix(long(4))?);
                self.set_matrix(long(0), result)?;
                number(0)
            }
            MatrixCall::IsIdentity => {
                let identity = self.matrix(long(0))? == Matrix::default();
                number(identity.into())
            }
            MatrixCall::GetValues => {
                let values = self.matrix(long(0))?.0;
                let bits: Vec<u64> = values.iter().map(|v| v.to_bits().into()).collect();
                self.set_array_values(object(2), 0, &bits)?;
                number(0)
            }
            MatrixCall::SetValues => {
                let values = self.array_values(object(2), 0, Some(9))?;
                let mut matrix = Matrix::default();
                for (into, value) in matrix.0.iter_mut().zip(values) {
                    *into = f32::from_bits(value as u32);
                }
                self.set_matrix(long(0), matrix)?;
                number(0)
            }
            // `(matrix, asal, tujuan, cara)`.
            MatrixCall::RectToRect => {
                let source = self.rect_f(object(2))?;
                let target = self.rect_f(object(3))?;
                let result = Matrix::rect_to_rect(source, target, word(4));
                // Seperti Android: gagal berarti matriksnya menjadi identitas.
                self.set_matrix(long(0), result.unwrap_or_default())?;
                number(result.is_some().into())
            }
            // `(canvas, matrix)`.
            MatrixCall::CanvasConcat => {
                let matrix = self.matrix(long(2))?;
                let canvas = (long(0) as usize).wrapping_sub(1);
                self.canvas(canvas)?.state.push(Op::Concat(matrix));
                number(0)
            }
        }
    }

    pub(super) fn matrix(&mut self, handle: u64) -> Exec<Matrix> {
        let at = (handle as usize).wrapping_sub(1);
        match self.vm().machine.graphics.matrices.get(at) {
            Some(&matrix) => Ok(matrix),
            None => self.verify_error("handle Matrix tidak dikenal"),
        }
    }

    fn set_matrix(&mut self, handle: u64, matrix: Matrix) -> Exec {
        let at = (handle as usize).wrapping_sub(1);
        match self.vm().machine.graphics.matrices.get_mut(at) {
            Some(into) => {
                *into = matrix;
                Ok(())
            }
            None => self.verify_error("handle Matrix tidak dikenal"),
        }
    }

    fn rect_f(&mut self, rect: ObjRef) -> Exec<[f32; 4]> {
        if rect.is_null() {
            return Err(self.raise(VmError::NullPointer));
        }
        let mut values = [0.0; 4];
        for (into, name) in values.iter_mut().zip(["left", "top", "right", "bottom"]) {
            let offset = self.boot_field("Landroid/graphics/RectF;", name, "F")?;
            *into = f32::from_bits(self.vm().read_raw(rect, offset, b'F') as u32);
        }
        Ok(values)
    }
}
