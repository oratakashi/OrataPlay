//! Susunan field di dalam objek, sesuai ADR 0001.

use crate::error::{ErrorKind, LinkError, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FieldType {
    pub size: u32,
    pub is_reference: bool,
}

impl FieldType {
    pub(crate) fn of(descriptor: &[u8]) -> Self {
        let (size, is_reference) = match descriptor.first() {
            Some(b'J' | b'D') => (8, false),
            Some(b'I' | b'F') => (4, false),
            Some(b'S' | b'C') => (2, false),
            Some(b'B' | b'Z') => (1, false),
            _ => (4, true),
        };
        Self { size, is_reference }
    }
}

pub(crate) struct Layout {
    /// Offset sesuai urutan masukan.
    pub offsets: Vec<u32>,
    pub reference_offsets: Vec<u32>,
    pub end: u32,
}

/// Menempatkan field mulai dari `start`: referensi dulu, lalu primitif dari yang
/// terbesar. Celah alignment diisi field yang muat.
pub(crate) fn lay_out(start: u32, fields: &[FieldType]) -> Result<Layout> {
    let mut order: Vec<usize> = (0..fields.len()).collect();
    // Urutan sort ini stabil, jadi field sejenis tetap sesuai urutan di DEX.
    order.sort_by_key(|&index| {
        let field = fields[index];
        (!field.is_reference, std::cmp::Reverse(field.size))
    });

    let mut offsets = vec![0; fields.len()];
    let mut reference_offsets = Vec::new();
    // Celah yang masih kosong. Paling banyak beberapa byte, karena field sesudahnya
    // lebih kecil atau sama besar.
    let mut gaps: Vec<(u32, u32)> = Vec::new();
    let mut end = start;
    for index in order {
        let field = fields[index];
        let fits = |&(from, to): &(u32, u32)| from.next_multiple_of(field.size) + field.size <= to;
        // Celah dengan alamat terkecil diisi lebih dulu.
        let position = (0..gaps.len())
            .filter(|&position| fits(&gaps[position]))
            .min_by_key(|&position| gaps[position].0);
        let offset = if let Some(position) = position {
            let (from, to) = gaps.swap_remove(position);
            let offset = from.next_multiple_of(field.size);
            gaps.extend(
                [(from, offset), (offset + field.size, to)]
                    .into_iter()
                    .filter(|(from, to)| from < to),
            );
            offset
        } else {
            let too_big = || LinkError::new(ErrorKind::ClassFormat, "objek terlalu besar");
            let offset = end
                .checked_next_multiple_of(field.size)
                .ok_or_else(too_big)?;
            if offset > end {
                gaps.push((end, offset));
            }
            end = offset.checked_add(field.size).ok_or_else(too_big)?;
            offset
        };
        offsets[index] = offset;
        if field.is_reference {
            reference_offsets.push(offset);
        }
    }
    Ok(Layout {
        offsets,
        reference_offsets,
        end,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(start: u32, descriptors: &str) -> (Vec<u32>, u32) {
        let fields: Vec<_> = descriptors
            .bytes()
            .map(|byte| FieldType::of(&[byte]))
            .collect();
        let layout = lay_out(start, &fields).unwrap();
        (layout.offsets, layout.end)
    }

    #[test]
    fn references_first_then_largest_and_gaps_are_filled() {
        // Referensi di 8, long harus di 16, int mengisi celah 12.
        assert_eq!(layout(8, "IJL"), (vec![12, 16, 8], 24));
        assert_eq!(layout(8, "BJSC"), (vec![20, 8, 16, 18], 21));
        // Superclass berakhir di 9: short mengisi setelah padding, byte mengisi padding.
        assert_eq!(layout(9, "BS"), (vec![9, 10], 12));
        assert_eq!(layout(0, "LI"), (vec![0, 4], 8));
    }

    #[test]
    fn overflow_is_an_error() {
        assert!(lay_out(u32::MAX - 2, &[FieldType::of(b"J")]).is_err());
    }
}
