//! Pembaca APK: arsip ZIP, binary XML, dan `resources.arsc` (P2-06). Isinya tidak tepercaya.
//!
//! Signature, split, dan ekstraksi ke disk ada di P3-01.

#![forbid(unsafe_code)]

use std::fmt;

pub mod config;
pub mod table;
pub mod xml;
pub mod zip;

/// Kenapa sebuah file ditolak.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(pub(crate) &'static str);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

const SHORT: Error = Error("data terpotong");

/// Angka little-endian di `offset`.
fn u16_at(data: &[u8], offset: usize) -> Result<u16> {
    let bytes = data.get(offset..).and_then(|rest| rest.first_chunk());
    bytes.copied().map(u16::from_le_bytes).ok_or(SHORT)
}

fn u32_at(data: &[u8], offset: usize) -> Result<u32> {
    let bytes = data.get(offset..).and_then(|rest| rest.first_chunk());
    bytes.copied().map(u32::from_le_bytes).ok_or(SHORT)
}

/// `length` byte mulai `offset`.
fn slice(data: &[u8], offset: usize, length: usize) -> Result<&[u8]> {
    let end = offset.checked_add(length).ok_or(SHORT)?;
    data.get(offset..end).ok_or(SHORT)
}
