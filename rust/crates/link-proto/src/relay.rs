//! Framing relay internet (R7). Sumber kebenaran: `protocol/RELAY.md`.
//!
//! Hanya dipakai di lapisan luar (perangkat <-> relay). Setelah relay menjawab OK pada
//! koneksi data, byte berikutnya adalah Deskpal Link biasa yang diteruskan apa adanya.

use crate::DecodeError;

/// Terbaca "LLRY" di wire.
pub const MAGIC: [u8; 4] = *b"LLRY";
pub const VERSION: u8 = 1;
/// Panjang bagian tetap hello: magic, versi, peran, cadangan, id perangkat, kunci.
pub const HELLO_LEN: usize = 4 + 1 + 1 + 2 + ID_LEN + KEY_LEN;
pub const ID_LEN: usize = 16;
pub const KEY_LEN: usize = 32;
pub const TICKET_LEN: usize = 16;

pub type DeviceId = [u8; ID_LEN];
pub type Key = [u8; KEY_LEN];
pub type Ticket = [u8; TICKET_LEN];

/// Peran koneksi.
pub mod role {
    /// Koneksi control milik HP: menunggu panggilan.
    pub const HOST: u8 = 1;
    /// Laptop meminta satu aliran ke HP.
    pub const DIAL: u8 = 2;
    /// Koneksi baru dari HP untuk menjawab satu panggilan.
    pub const ACCEPT: u8 = 3;
}

/// Aliran yang diminta, sesuai port Deskpal Link di HP.
pub mod stream {
    pub const CONTROL: u8 = 1;
    /// Juga dipakai untuk kirim file.
    pub const VIDEO: u8 = 2;
    pub const AUDIO: u8 = 3;
}

/// Jawaban relay atas hello.
pub mod status {
    pub const OK: u8 = 0;
    pub const UNAUTHORIZED: u8 = 1;
    pub const OFFLINE: u8 = 2;
    pub const LIMIT: u8 = 3;
    pub const TIMEOUT: u8 = 4;
    pub const BAD_REQUEST: u8 = 5;
}

/// Pesan di koneksi control HP setelah OK.
pub mod host_msg {
    /// HP -> relay, 1 byte.
    pub const PING: u8 = 1;
    /// Relay -> HP, 1 byte.
    pub const PONG: u8 = 2;
    /// Relay -> HP, diikuti tiket (16) dan aliran (1).
    pub const OPEN: u8 = 3;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hello {
    pub role: u8,
    pub device: DeviceId,
    pub key: Key,
}

impl Hello {
    pub fn encode(&self) -> [u8; HELLO_LEN] {
        let mut out = [0u8; HELLO_LEN];
        out[..4].copy_from_slice(&MAGIC);
        out[4] = VERSION;
        out[5] = self.role;
        out[8..8 + ID_LEN].copy_from_slice(&self.device);
        out[8 + ID_LEN..].copy_from_slice(&self.key);
        out
    }

    pub fn decode(bytes: &[u8; HELLO_LEN]) -> Result<Self, DecodeError> {
        if bytes[..4] != MAGIC {
            return Err(DecodeError::Invalid("magic relay"));
        }
        if bytes[4] != VERSION {
            return Err(DecodeError::Invalid("versi relay"));
        }
        let role = bytes[5];
        if !(role::HOST..=role::ACCEPT).contains(&role) {
            return Err(DecodeError::Invalid("peran relay"));
        }
        let mut device = [0; ID_LEN];
        device.copy_from_slice(&bytes[8..8 + ID_LEN]);
        let mut key = [0; KEY_LEN];
        key.copy_from_slice(&bytes[8 + ID_LEN..]);
        Ok(Self { role, device, key })
    }
}

/// Awalan kode untuk HP (ditempel di aplikasi HP).
pub const PHONE_CODE: &str = "deskpal-hp";
/// Awalan kode untuk laptop (ditempel di kotak alamat client).
pub const LAPTOP_CODE: &str = "deskpal-laptop";

/// Isi satu kode sambungan: `<awalan>/<host>/<port>/<id>/<kunci>/<sidik jari relay>`.
/// Kode ini rahasia; jangan dicatat di log.
#[derive(Clone, PartialEq, Eq)]
pub struct Code {
    pub host: String,
    pub port: u16,
    pub device: DeviceId,
    pub key: Key,
    /// SHA-256 sertifikat relay (DER). Perangkat hanya mau bicara dengan sertifikat ini.
    pub pin: [u8; 32],
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex<const N: usize>(text: &str) -> Option<[u8; N]> {
    if text.len() != N * 2 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0; N];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

fn valid_host(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= 253
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-:_".contains(c))
}

impl Code {
    pub fn format(&self, prefix: &str) -> String {
        format!(
            "{prefix}/{}/{}/{}/{}/{}",
            self.host,
            self.port,
            hex(&self.device),
            hex(&self.key),
            hex(&self.pin)
        )
    }

    /// `None` bila awalan atau salah satu bagiannya tidak cocok.
    pub fn parse(prefix: &str, text: &str) -> Option<Self> {
        let mut parts = text.trim().split('/');
        if parts.next()? != prefix {
            return None;
        }
        let code = Self {
            host: parts
                .next()
                .filter(|host| valid_host(host))
                .map(str::to_owned)?,
            port: parts.next()?.parse().ok().filter(|port| *port != 0)?,
            device: unhex(parts.next()?)?,
            key: unhex(parts.next()?)?,
            pin: unhex(parts.next()?)?,
        };
        parts.next().is_none().then_some(code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hello_layout() {
        let hello = Hello {
            role: role::DIAL,
            device: [7; ID_LEN],
            key: [9; KEY_LEN],
        };
        let bytes = hello.encode();
        assert_eq!(bytes.len(), 56);
        assert_eq!(&bytes[..8], b"LLRY\x01\x02\0\0");
        assert_eq!(Hello::decode(&bytes), Ok(hello));
    }

    #[test]
    fn code_round_trip() {
        let code = Code {
            host: "203.0.113.7".into(),
            port: 443,
            device: [0xab; ID_LEN],
            key: [1; KEY_LEN],
            pin: [2; 32],
        };
        let text = code.format(LAPTOP_CODE);
        assert!(Code::parse(LAPTOP_CODE, &format!(" {text}\n")) == Some(code));
        assert!(Code::parse(PHONE_CODE, &text).is_none());
        assert!(Code::parse(LAPTOP_CODE, &format!("{text}/x")).is_none());
        assert!(Code::parse(LAPTOP_CODE, &text.replace("/443/", "/0/")).is_none());
        assert!(Code::parse(LAPTOP_CODE, &text[..text.len() - 1]).is_none());
    }

    #[test]
    fn rejects_wrong_magic_version_and_role() {
        let good = Hello {
            role: role::HOST,
            device: [0; ID_LEN],
            key: [0; KEY_LEN],
        }
        .encode();
        for (index, value) in [(0, b'X'), (4, 2), (5, 0), (5, 4)] {
            let mut bad = good;
            bad[index] = value;
            assert!(Hello::decode(&bad).is_err(), "byte {index}={value}");
        }
    }
}
