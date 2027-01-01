use std::fmt;

use orata_dex::DexError;

/// Error Java yang dihasilkan linker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    AbstractMethod,
    ClassCircularity,
    ClassFormat,
    IllegalAccess,
    IncompatibleClassChange,
    Linkage,
    NoClassDefFound,
    NoSuchField,
    NoSuchMethod,
    UnsatisfiedLink,
    Verify,
}

impl ErrorKind {
    pub const ALL: [Self; 11] = [
        Self::AbstractMethod,
        Self::ClassCircularity,
        Self::ClassFormat,
        Self::IllegalAccess,
        Self::IncompatibleClassChange,
        Self::Linkage,
        Self::NoClassDefFound,
        Self::NoSuchField,
        Self::NoSuchMethod,
        Self::UnsatisfiedLink,
        Self::Verify,
    ];

    /// Descriptor kelas exception yang harus dilempar.
    pub fn descriptor(self) -> &'static str {
        match self {
            Self::AbstractMethod => "Ljava/lang/AbstractMethodError;",
            Self::ClassCircularity => "Ljava/lang/ClassCircularityError;",
            Self::ClassFormat => "Ljava/lang/ClassFormatError;",
            Self::IllegalAccess => "Ljava/lang/IllegalAccessError;",
            Self::IncompatibleClassChange => "Ljava/lang/IncompatibleClassChangeError;",
            Self::Linkage => "Ljava/lang/LinkageError;",
            Self::NoClassDefFound => "Ljava/lang/NoClassDefFoundError;",
            Self::NoSuchField => "Ljava/lang/NoSuchFieldError;",
            Self::NoSuchMethod => "Ljava/lang/NoSuchMethodError;",
            Self::UnsatisfiedLink => "Ljava/lang/UnsatisfiedLinkError;",
            Self::Verify => "Ljava/lang/VerifyError;",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkError {
    pub kind: ErrorKind,
    /// Kelas atau anggota yang bermasalah, untuk pesan exception.
    pub message: String,
}

impl LinkError {
    pub(crate) fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
}

impl fmt::Display for LinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = self.kind.descriptor();
        let name = name.trim_start_matches('L').trim_end_matches(';');
        write!(f, "{}: {}", name.replace('/', "."), self.message)
    }
}

impl std::error::Error for LinkError {}

impl From<DexError> for LinkError {
    fn from(error: DexError) -> Self {
        Self::new(ErrorKind::ClassFormat, error.to_string())
    }
}

pub type Result<T> = std::result::Result<T, LinkError>;
