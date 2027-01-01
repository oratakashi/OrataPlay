use crate::error::{DexError, Result};

/// Pembaca little-endian yang memeriksa batas di setiap langkah.
#[derive(Debug, Clone)]
pub(crate) struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(data: &'a [u8], pos: usize) -> Self {
        Self { data, pos }
    }

    pub(crate) fn pos(&self) -> usize {
        self.pos
    }

    fn truncated(&self) -> DexError {
        DexError::Truncated { offset: self.pos }
    }

    pub(crate) fn bytes(&mut self, len: usize) -> Result<&'a [u8]> {
        let end = self.pos.checked_add(len).ok_or(self.truncated())?;
        let bytes = self.data.get(self.pos..end).ok_or(self.truncated())?;
        self.pos = end;
        Ok(bytes)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        let error = self.truncated();
        self.bytes(N)?.try_into().map_err(|_| error)
    }

    pub(crate) fn u8(&mut self) -> Result<u8> {
        self.array::<1>().map(|[byte]| byte)
    }

    pub(crate) fn u16(&mut self) -> Result<u16> {
        self.array().map(u16::from_le_bytes)
    }

    pub(crate) fn u32(&mut self) -> Result<u32> {
        self.array().map(u32::from_le_bytes)
    }

    /// Lima byte mentah LEB128, beserta jumlah bit yang terisi.
    fn leb128(&mut self) -> Result<(u64, u32)> {
        let start = self.pos;
        let mut value = 0u64;
        for shift in [0u32, 7, 14, 21, 28] {
            let byte = self.u8()?;
            value |= u64::from(byte & 0x7f).wrapping_shl(shift);
            if byte & 0x80 == 0 {
                return Ok((value, shift.saturating_add(7)));
            }
        }
        Err(DexError::BadLeb128 { offset: start })
    }

    pub(crate) fn uleb128(&mut self) -> Result<u32> {
        let offset = self.pos;
        let (value, _) = self.leb128()?;
        u32::try_from(value).map_err(|_| DexError::BadLeb128 { offset })
    }

    /// ULEB128 yang digeser satu. `None` mewakili -1, artinya tidak ada.
    pub(crate) fn uleb128p1(&mut self) -> Result<Option<u32>> {
        self.uleb128().map(|value| value.checked_sub(1))
    }

    pub(crate) fn sleb128(&mut self) -> Result<i32> {
        let offset = self.pos;
        let (value, bits) = self.leb128()?;
        let unused = 64u32.saturating_sub(bits);
        let value = value
            .wrapping_shl(unused)
            .cast_signed()
            .wrapping_shr(unused);
        i32::try_from(value).map_err(|_| DexError::BadLeb128 { offset })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uleb(bytes: &[u8]) -> Result<u32> {
        Reader::new(bytes, 0).uleb128()
    }

    fn sleb(bytes: &[u8]) -> Result<i32> {
        Reader::new(bytes, 0).sleb128()
    }

    #[test]
    fn leb128_examples_from_the_specification() {
        assert_eq!(uleb(&[0]), Ok(0));
        assert_eq!(uleb(&[0x7f]), Ok(127));
        assert_eq!(uleb(&[0x80, 0x7f]), Ok(16256));
        assert_eq!(sleb(&[0]), Ok(0));
        assert_eq!(sleb(&[1]), Ok(1));
        assert_eq!(sleb(&[0x7f]), Ok(-1));
        assert_eq!(sleb(&[0x80, 0x7f]), Ok(-128));
        assert_eq!(Reader::new(&[0], 0).uleb128p1(), Ok(None));
        assert_eq!(Reader::new(&[1], 0).uleb128p1(), Ok(Some(0)));
    }

    #[test]
    fn leb128_limits() {
        assert_eq!(uleb(&[0xff, 0xff, 0xff, 0xff, 0x0f]), Ok(u32::MAX));
        assert_eq!(sleb(&[0xff, 0xff, 0xff, 0xff, 0x07]), Ok(i32::MAX));
        assert_eq!(sleb(&[0x80, 0x80, 0x80, 0x80, 0x78]), Ok(i32::MIN));
        let bad = Err(DexError::BadLeb128 { offset: 0 });
        assert_eq!(uleb(&[0xff, 0xff, 0xff, 0xff, 0x1f]), bad);
        assert_eq!(uleb(&[0x80, 0x80, 0x80, 0x80, 0x80, 0]), bad);
        assert!(sleb(&[0xff, 0xff, 0xff, 0xff, 0x0f]).is_err());
        assert_eq!(uleb(&[0x80]), Err(DexError::Truncated { offset: 1 }));
    }

    #[test]
    fn reads_never_pass_the_end() {
        let mut reader = Reader::new(&[1, 2, 3], 0);
        assert_eq!(reader.u16(), Ok(0x0201));
        assert_eq!(reader.u16(), Err(DexError::Truncated { offset: 2 }));
        assert_eq!(reader.pos(), 2);
        assert!(Reader::new(&[1], usize::MAX).u8().is_err());
        assert!(Reader::new(&[1], 1).bytes(usize::MAX).is_err());
    }
}
