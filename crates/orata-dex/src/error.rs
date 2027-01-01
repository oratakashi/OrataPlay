use std::fmt;

/// Alasan sebuah DEX ditolak. `offset` selalu dihitung dari awal data yang diberikan.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum DexError {
    /// Data habis sebelum item selesai dibaca.
    Truncated { offset: usize },
    /// Bukan file DEX.
    BadMagic { offset: usize },
    /// Versi DEX di luar yang didukung (035, 037 sampai 041).
    UnsupportedVersion { version: [u8; 3] },
    /// Field header bernilai tidak masuk akal.
    BadHeader { field: &'static str, value: u32 },
    /// Isi file tidak cocok dengan checksum di header.
    BadChecksum { stored: u32, computed: u32 },
    /// Angka LEB128 lebih panjang dari 32 bit.
    BadLeb128 { offset: usize },
    /// Index menunjuk ke luar tabelnya.
    IndexOutOfRange {
        kind: &'static str,
        index: u32,
        limit: u32,
    },
    /// Offset ke sebuah item berada di luar data atau tidak selaras.
    BadOffset { kind: &'static str, offset: u32 },
    /// Tabel tidak terurut atau berisi duplikat pada `index`.
    NotSorted { kind: &'static str, index: u32 },
    /// Item terbaca, tetapi isinya melanggar format.
    Malformed {
        item: &'static str,
        offset: u32,
        reason: &'static str,
    },
    /// Kode sebuah method tidak bisa dijalankan. `pc` dalam code unit.
    BadInstruction { pc: u32, reason: &'static str },
    /// Item yang saling tumpang tindih membuat validasi jauh lebih mahal dari ukuran file.
    TooComplex,
}

impl fmt::Display for DexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated { offset } => write!(f, "data terpotong di {offset:#x}"),
            Self::BadMagic { offset } => write!(f, "bukan file DEX di {offset:#x}"),
            Self::UnsupportedVersion { version } => {
                write!(f, "versi DEX tidak didukung: {}", version.escape_ascii())
            }
            Self::BadHeader { field, value } => {
                write!(f, "field header {field} tidak valid: {value:#x}")
            }
            Self::BadChecksum { stored, computed } => {
                write!(
                    f,
                    "checksum tidak cocok: header {stored:#010x}, isi {computed:#010x}"
                )
            }
            Self::BadLeb128 { offset } => write!(f, "LEB128 tidak valid di {offset:#x}"),
            Self::IndexOutOfRange { kind, index, limit } => {
                write!(f, "index {kind} {index} di luar batas {limit}")
            }
            Self::BadOffset { kind, offset } => {
                write!(f, "offset {kind} tidak valid: {offset:#x}")
            }
            Self::NotSorted { kind, index } => {
                write!(f, "tabel {kind} tidak terurut di index {index}")
            }
            Self::Malformed {
                item,
                offset,
                reason,
            } => write!(f, "{item} di {offset:#x}: {reason}"),
            Self::BadInstruction { pc, reason } => write!(f, "instruksi di {pc:04x}: {reason}"),
            Self::TooComplex => f.write_str("item saling tumpang tindih terlalu banyak"),
        }
    }
}

impl std::error::Error for DexError {}

pub type Result<T> = std::result::Result<T, DexError>;
