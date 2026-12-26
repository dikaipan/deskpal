use std::fmt;

/// Kesalahan keamanan/penyimpanan.
#[derive(Debug)]
pub enum SecurityError {
    Io(std::io::Error),
    /// Pemanggilan API Windows gagal.
    Windows {
        call: &'static str,
        error: windows::core::Error,
    },
    /// Data tidak sesuai format yang diharapkan.
    Format(&'static str),
}

impl fmt::Display for SecurityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "I/O: {e}"),
            Self::Windows { call, error } => write!(f, "{call} gagal: {error}"),
            Self::Format(what) => write!(f, "format tidak valid: {what}"),
        }
    }
}

impl std::error::Error for SecurityError {}

impl From<std::io::Error> for SecurityError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}
