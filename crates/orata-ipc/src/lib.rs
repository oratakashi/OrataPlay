//! Protokol IPC antara broker dan proses lain (docs/adr/0008-protokol-ipc.md).
//!
//! Crate ini hanya butuh `Read` dan `Write`. Pipe Win32 ada di `orata-sandbox`.
//! Semua yang dibaca dari lawan dianggap tak tepercaya.

#![forbid(unsafe_code)]

use std::fmt;
use std::io::{self, Read};

use serde::{Serialize, de::DeserializeOwned};

mod app;
mod peer;

pub use app::{
    ActivityState, AppRequest, BrokerEvent, CLIPBOARD_LIMIT, Input, OpenMode, PointerAction,
};
pub use peer::{Call, Message, Peer, Request};

/// Versi protokol. Naikkan setiap kali arti frame atau isinya berubah.
pub const VERSION: u16 = 11;
/// Nilai terbesar field panjang. Data yang lebih besar lewat shared memory atau handle.
pub const MAX_FRAME: usize = 1 << 20;
/// Permintaan dari satu lawan yang boleh belum dibalas.
pub const MAX_PENDING: usize = 32;
/// Versi, tipe, dan ID. Susunan ini tidak boleh berubah antar versi.
const HEADER: usize = 7;

/// Arti sebuah frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Hello = 1,
    Welcome = 2,
    Request = 3,
    Reply = 4,
    Error = 5,
    Event = 6,
    Cancel = 7,
}

/// Satu frame yang versi dan panjangnya sudah diperiksa.
#[derive(Debug)]
pub struct Frame {
    pub kind: Kind,
    pub id: u32,
    pub body: Vec<u8>,
}

#[derive(Debug)]
pub enum IpcError {
    /// Lawan menutup sambungan.
    Closed,
    Io(io::Error),
    TooLarge(usize),
    Malformed(&'static str),
    /// Versi protokol lawan.
    Version(u16),
    Codec(postcard::Error),
    Timeout,
    /// Lawan tidak membaca, jadi antrean kirim penuh.
    Busy,
    /// Lawan menolak permintaan, beserta alasannya.
    Rejected(String),
}

impl fmt::Display for IpcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Closed => write!(f, "sambungan IPC ditutup"),
            Self::Io(error) => write!(f, "I/O IPC: {error}"),
            Self::TooLarge(size) => write!(f, "frame {size} byte melebihi {MAX_FRAME}"),
            Self::Malformed(reason) => write!(f, "frame IPC rusak: {reason}"),
            Self::Version(theirs) => write!(f, "versi IPC lawan {theirs}, di sini {VERSION}"),
            Self::Codec(error) => write!(f, "isi pesan IPC: {error}"),
            Self::Timeout => write!(f, "batas waktu IPC habis"),
            Self::Busy => write!(f, "antrean kirim IPC penuh"),
            Self::Rejected(reason) => write!(f, "permintaan ditolak: {reason}"),
        }
    }
}

impl std::error::Error for IpcError {}

/// Membaca satu frame. Panjang diperiksa sebelum ada alokasi.
pub fn read_frame(input: &mut impl Read) -> Result<Frame, IpcError> {
    let mut length = [0; 4];
    fill(input, &mut length)?;
    let length = u32::from_le_bytes(length) as usize;
    if length > MAX_FRAME {
        return Err(IpcError::TooLarge(length));
    }
    let Some(size) = length.checked_sub(HEADER) else {
        return Err(IpcError::Malformed("lebih pendek dari header"));
    };
    let mut header = [0; HEADER];
    fill(input, &mut header)?;
    let [v0, v1, kind, i0, i1, i2, i3] = header;
    let version = u16::from_le_bytes([v0, v1]);
    if version != VERSION {
        return Err(IpcError::Version(version));
    }
    let kind = match kind {
        1 => Kind::Hello,
        2 => Kind::Welcome,
        3 => Kind::Request,
        4 => Kind::Reply,
        5 => Kind::Error,
        6 => Kind::Event,
        7 => Kind::Cancel,
        _ => return Err(IpcError::Malformed("tipe tidak dikenal")),
    };
    let mut body = vec![0; size];
    fill(input, &mut body)?;
    let id = u32::from_le_bytes([i0, i1, i2, i3]);
    Ok(Frame { kind, id, body })
}

fn fill(input: &mut impl Read, buffer: &mut [u8]) -> Result<(), IpcError> {
    input
        .read_exact(buffer)
        .map_err(|error| match error.kind() {
            io::ErrorKind::UnexpectedEof | io::ErrorKind::BrokenPipe => IpcError::Closed,
            _ => IpcError::Io(error),
        })
}

/// Satu frame utuh, untuk sambungan yang tidak memakai [`Peer`].
pub fn encode_frame(kind: Kind, id: u32, body: &[u8]) -> Result<Vec<u8>, IpcError> {
    let length = HEADER + body.len();
    if length > MAX_FRAME {
        return Err(IpcError::TooLarge(length));
    }
    let mut frame = Vec::with_capacity(4 + length);
    frame.extend_from_slice(&(length as u32).to_le_bytes());
    frame.extend_from_slice(&VERSION.to_le_bytes());
    frame.push(kind as u8);
    frame.extend_from_slice(&id.to_le_bytes());
    frame.extend_from_slice(body);
    Ok(frame)
}

/// Isi pesan dalam format `postcard`.
pub fn encode<T: Serialize + ?Sized>(value: &T) -> Result<Vec<u8>, IpcError> {
    postcard::to_stdvec(value).map_err(IpcError::Codec)
}

/// Kebalikan [`encode`]. Byte sisa dianggap rusak.
pub fn decode<T: DeserializeOwned>(body: &[u8]) -> Result<T, IpcError> {
    let (value, rest) = postcard::take_from_bytes(body).map_err(IpcError::Codec)?;
    if rest.is_empty() {
        Ok(value)
    } else {
        Err(IpcError::Malformed("ada byte sisa"))
    }
}
