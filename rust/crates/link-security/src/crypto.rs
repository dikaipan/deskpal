//! Hash, acak, hex, dan kode pairing (PROTOCOL.md "Pairing").

use crate::{SecurityError, win};

/// SHA-256 sertifikat DER: identitas HP maupun laptop.
pub type Fingerprint = [u8; 32];

/// SHA-256 atas gabungan semua bagian.
pub fn sha256(parts: &[&[u8]]) -> Result<[u8; 32], SecurityError> {
    win::sha256(&parts.concat())
}

/// Byte acak dari RNG sistem.
pub fn random_bytes<const N: usize>() -> Result<[u8; N], SecurityError> {
    let mut out = [0u8; N];
    win::fill_random(&mut out)?;
    Ok(out)
}

/// Hex huruf kecil, seperti `ToHex` C++.
pub fn to_hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(DIGITS[usize::from(b >> 4)] as char);
        s.push(DIGITS[usize::from(b & 15)] as char);
    }
    s
}

/// Hex ke byte. Lebih ketat dari `FromHex` C++: panjang ganjil atau karakter non-hex ditolak.
pub fn from_hex(hex: &str) -> Result<Vec<u8>, SecurityError> {
    if !hex.len().is_multiple_of(2) {
        return Err(SecurityError::Format("panjang hex ganjil"));
    }
    hex.as_bytes()
        .chunks(2)
        .map(|pair| {
            let digit = |c: u8| (c as char).to_digit(16);
            match (digit(pair[0]), digit(pair[1])) {
                (Some(hi), Some(lo)) => Ok((hi * 16 + lo) as u8),
                _ => Err(SecurityError::Format("karakter hex tidak valid")),
            }
        })
        .collect()
}

/// `"ab12 cd34 ef56 7890"`: `groups` kelompok empat digit pertama, untuk ditampilkan ke orang.
pub fn grouped_hex(hex: &str, groups: usize) -> String {
    hex.as_bytes()
        .chunks(4)
        .take(groups)
        .map(|c| String::from_utf8_lossy(c).into_owned())
        .collect::<Vec<_>>()
        .join(" ")
}

/// `SHA-256("LLNK-commit" ‖ fp_hp ‖ fp_client ‖ Nh)`.
pub fn pairing_commitment(
    host_fp: &[u8],
    client_fp: &[u8],
    host_nonce: &[u8],
) -> Result<[u8; 32], SecurityError> {
    sha256(&[b"LLNK-commit", host_fp, client_fp, host_nonce])
}

/// Kode 6 digit: `u32` big-endian dari 4 byte pertama
/// `SHA-256("LLNK-code" ‖ fp_hp ‖ fp_client ‖ Nh ‖ Nc)`, mod 1 000 000, nol di depan.
pub fn pairing_code(
    host_fp: &[u8],
    client_fp: &[u8],
    host_nonce: &[u8],
    client_nonce: &[u8],
) -> Result<String, SecurityError> {
    let h = sha256(&[b"LLNK-code", host_fp, client_fp, host_nonce, client_nonce])?;
    let v = u32::from_be_bytes([h[0], h[1], h[2], h[3]]);
    Ok(format!("{:06}", v % 1_000_000))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_known_vectors() {
        assert_eq!(
            to_hex(&sha256(&[b"abc"]).unwrap()),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            to_hex(&sha256(&[]).unwrap()),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(sha256(&[b"a", b"bc"]).unwrap(), sha256(&[b"abc"]).unwrap());
    }

    #[test]
    fn hex_round_trip_and_strictness() {
        let bytes = [0x00, 0x7f, 0xab, 0xff];
        assert_eq!(to_hex(&bytes), "007fabff");
        assert_eq!(from_hex("007FABff").unwrap(), bytes);
        assert!(from_hex("abc").is_err());
        assert!(from_hex("zz").is_err());
        assert_eq!(
            grouped_hex("0123456789abcdef0123", 4),
            "0123 4567 89ab cdef"
        );
        assert_eq!(grouped_hex("012345", 4), "0123 45");
    }

    #[test]
    fn random_is_not_constant() {
        let a: [u8; 32] = random_bytes().unwrap();
        let b: [u8; 32] = random_bytes().unwrap();
        assert_ne!(a, b);
    }

    #[test]
    fn pairing_code_is_six_digits() {
        let code = pairing_code(&[1; 32], &[2; 32], &[3; 32], &[4; 32]).unwrap();
        assert_eq!(code.len(), 6);
        assert!(code.bytes().all(|c| c.is_ascii_digit()));
    }
}
