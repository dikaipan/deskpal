//! Kesalahan umum client.

use std::fmt;

use link_proto::{DecodeError, EncodeError};
use link_security::SecurityError;

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    /// Pemanggilan API Windows gagal.
    Windows {
        call: &'static str,
        error: windows::core::Error,
    },
    /// Pemanggilan SSPI mengembalikan status tak terduga.
    Sspi {
        what: &'static str,
        status: i32,
    },
    Decode(DecodeError),
    Encode(EncodeError),
    Security(SecurityError),
    /// Peer melanggar protokol.
    Protocol(String),
    /// Koneksi ditolak dengan alasan yang layak ditampilkan ke pengguna (pin, pairing, ERROR HP).
    Refused(String),
    /// HP menyatakan sesi yang diminta sudah tidak ada: jangan dicoba lagi.
    SessionGone,
}

pub type Result<T> = std::result::Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "I/O: {e}"),
            Self::Windows { call, error } => write!(f, "{call} gagal: {error}"),
            Self::Sspi { what, status } => write!(f, "{what} (0x{:08X})", *status as u32),
            Self::Decode(e) => write!(f, "pesan tidak valid: {e}"),
            Self::Encode(e) => write!(f, "tidak bisa menyusun pesan: {e}"),
            Self::Security(e) => write!(f, "{e}"),
            Self::Protocol(m) | Self::Refused(m) => f.write_str(m),
            Self::SessionGone => f.write_str("Sesi di HP sudah berakhir."),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}
impl From<DecodeError> for Error {
    fn from(e: DecodeError) -> Self {
        Self::Decode(e)
    }
}
impl From<EncodeError> for Error {
    fn from(e: EncodeError) -> Self {
        Self::Encode(e)
    }
}
impl From<SecurityError> for Error {
    fn from(e: SecurityError) -> Self {
        Self::Security(e)
    }
}

/// Adaptor untuk `map_err` pada hasil `windows::core::Result`.
pub(crate) fn win(call: &'static str) -> impl FnOnce(windows::core::Error) -> Error {
    move |error| Error::Windows { call, error }
}
