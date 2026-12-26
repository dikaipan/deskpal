//! Penulis dan pembaca little-endian dengan pemeriksaan batas.

use std::fmt;

/// Kesalahan saat membaca byte dari wire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecodeError {
    /// Payload berakhir sebelum field selesai dibaca.
    Truncated,
    /// Panjang frame/paket melebihi batas.
    TooLarge { length: u64, max: u64 },
    /// Nilai field tidak valid menurut PROTOCOL.md.
    Invalid(&'static str),
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => f.write_str("payload terpotong"),
            Self::TooLarge { length, max } => write!(f, "panjang {length} melebihi batas {max}"),
            Self::Invalid(what) => write!(f, "nilai tidak valid: {what}"),
        }
    }
}

impl std::error::Error for DecodeError {}

/// Kesalahan saat menyusun pesan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EncodeError {
    /// String lebih panjang dari 65535 byte UTF-8.
    StringTooLong(usize),
    /// Payload melebihi batas frame.
    TooLarge { length: usize, max: usize },
}

impl fmt::Display for EncodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::StringTooLong(n) => write!(f, "string {n} byte melebihi 65535"),
            Self::TooLarge { length, max } => write!(f, "payload {length} byte melebihi {max}"),
        }
    }
}

impl std::error::Error for EncodeError {}

/// Penulis little-endian.
#[derive(Debug, Default, Clone)]
pub struct Writer {
    bytes: Vec<u8>,
}

impl Writer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn u8(&mut self, v: u8) -> &mut Self {
        self.bytes.push(v);
        self
    }

    pub fn u16(&mut self, v: u16) -> &mut Self {
        self.raw(&v.to_le_bytes())
    }

    pub fn u32(&mut self, v: u32) -> &mut Self {
        self.raw(&v.to_le_bytes())
    }

    pub fn u64(&mut self, v: u64) -> &mut Self {
        self.raw(&v.to_le_bytes())
    }

    pub fn f32(&mut self, v: f32) -> &mut Self {
        self.raw(&v.to_le_bytes())
    }

    pub fn raw(&mut self, b: &[u8]) -> &mut Self {
        self.bytes.extend_from_slice(b);
        self
    }

    /// `u16` panjang + byte UTF-8. Ditolak bila lebih dari 65535 byte (client C++ memotong
    /// panjangnya diam-diam; di Rust itu menjadi error).
    pub fn str(&mut self, s: &str) -> Result<&mut Self, EncodeError> {
        let n = u16::try_from(s.len()).map_err(|_| EncodeError::StringTooLong(s.len()))?;
        Ok(self.u16(n).raw(s.as_bytes()))
    }

    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }
}

/// Pembaca little-endian dengan pemeriksaan batas.
#[derive(Debug, Clone)]
pub struct Reader<'a> {
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { rest: bytes }
    }

    pub fn remaining(&self) -> usize {
        self.rest.len()
    }

    pub fn bytes(&mut self, n: usize) -> Result<&'a [u8], DecodeError> {
        if self.rest.len() < n {
            return Err(DecodeError::Truncated);
        }
        let (head, tail) = self.rest.split_at(n);
        self.rest = tail;
        Ok(head)
    }

    pub fn array<const N: usize>(&mut self) -> Result<[u8; N], DecodeError> {
        let mut out = [0u8; N];
        out.copy_from_slice(self.bytes(N)?);
        Ok(out)
    }

    pub fn u8(&mut self) -> Result<u8, DecodeError> {
        Ok(self.array::<1>()?[0])
    }

    pub fn u16(&mut self) -> Result<u16, DecodeError> {
        Ok(u16::from_le_bytes(self.array()?))
    }

    pub fn u32(&mut self) -> Result<u32, DecodeError> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    pub fn u64(&mut self) -> Result<u64, DecodeError> {
        Ok(u64::from_le_bytes(self.array()?))
    }

    pub fn f32(&mut self) -> Result<f32, DecodeError> {
        Ok(f32::from_le_bytes(self.array()?))
    }

    /// String wire. UTF-8 rusak diganti U+FFFD, sama seperti host Kotlin, agar peer yang salah
    /// tidak bisa membuat decode gagal total.
    pub fn str(&mut self) -> Result<String, DecodeError> {
        let n = usize::from(self.u16()?);
        Ok(String::from_utf8_lossy(self.bytes(n)?).into_owned())
    }

    /// Membaca field opsional di akhir payload: `None` bila byte tidak cukup tersisa.
    pub fn optional<T>(
        &mut self,
        size: usize,
        read: impl FnOnce(&mut Self) -> Result<T, DecodeError>,
    ) -> Result<Option<T>, DecodeError> {
        if self.rest.len() < size {
            return Ok(None);
        }
        read(self).map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn little_endian_round_trip() {
        let mut w = Writer::new();
        w.u8(1)
            .u16(0x0203)
            .u32(0x0405_0607)
            .u64(0x0809_0A0B_0C0D_0E0F)
            .f32(1.5);
        w.str("é").unwrap();
        let bytes = w.into_bytes();
        assert_eq!(&bytes[..3], &[1, 3, 2]);
        let mut r = Reader::new(&bytes);
        assert_eq!(r.u8().unwrap(), 1);
        assert_eq!(r.u16().unwrap(), 0x0203);
        assert_eq!(r.u32().unwrap(), 0x0405_0607);
        assert_eq!(r.u64().unwrap(), 0x0809_0A0B_0C0D_0E0F);
        assert_eq!(r.f32().unwrap(), 1.5);
        assert_eq!(r.str().unwrap(), "é");
        assert_eq!(r.remaining(), 0);
        assert_eq!(r.u8(), Err(DecodeError::Truncated));
    }

    #[test]
    fn string_length_is_bounded() {
        let long = "x".repeat(65_536);
        assert_eq!(
            Writer::new().str(&long).unwrap_err(),
            EncodeError::StringTooLong(65_536)
        );
        let mut r = Reader::new(&[5, 0, b'a']);
        assert_eq!(r.str(), Err(DecodeError::Truncated));
    }

    #[test]
    fn invalid_utf8_is_replaced() {
        let mut r = Reader::new(&[2, 0, 0xFF, b'a']);
        assert_eq!(r.str().unwrap(), "\u{FFFD}a");
    }
}
