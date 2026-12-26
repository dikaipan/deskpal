//! Daftar perangkat yang boleh memakai relay.
//!
//! Satu baris per HP: `<id hex> <sha256 kunci HP> <sha256 kunci laptop> <nama>`.
//! Kunci asli tidak disimpan. Menghapus baris = mencabut akses.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::Path;

use link_proto::relay::{DeviceId, ID_LEN, KEY_LEN, Key};
use rustls::crypto::CryptoProvider;
use rustls::crypto::ring::cipher_suite::TLS13_AES_128_GCM_SHA256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    pub host_hash: [u8; 32],
    pub dial_hash: [u8; 32],
}

pub type Registry = HashMap<DeviceId, Entry>;

/// Hasil pendaftaran; kunci hanya ditampilkan sekali.
pub struct Enrolled {
    pub device: DeviceId,
    pub host_key: Key,
    pub dial_key: Key,
}

/// `ring`, bukan `aws-lc-rs`: cukup dibangun dengan kompiler C (ADR-022). rustls
/// menandainya usang karena belum punya pertukaran kunci pasca-kuantum.
#[allow(deprecated)]
pub fn provider() -> CryptoProvider {
    rustls::crypto::ring::default_provider()
}

pub fn hash(data: &[u8]) -> [u8; 32] {
    let suite = TLS13_AES_128_GCM_SHA256
        .tls13()
        .expect("suite TLS 1.3 bawaan");
    let mut out = [0; 32];
    out.copy_from_slice(suite.common.hash_provider.hash(data).as_ref());
    out
}

pub fn random<const N: usize>() -> io::Result<[u8; N]> {
    let mut out = [0; N];
    provider()
        .secure_random
        .fill(&mut out)
        .map_err(|_| io::Error::other("generator acak gagal"))?;
    Ok(out)
}

pub fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn from_hex<const N: usize>(text: &str) -> Option<[u8; N]> {
    if text.len() != N * 2 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0; N];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

/// Satu baris rusak menggagalkan seluruh berkas, supaya salah ketik tidak diam-diam
/// membuang perangkat.
pub fn parse(text: &str) -> Result<Registry, String> {
    let mut registry = Registry::new();
    for (number, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut fields = line.split_whitespace();
        let device = fields.next().and_then(from_hex::<ID_LEN>);
        let host_hash = fields.next().and_then(from_hex::<32>);
        let dial_hash = fields.next().and_then(from_hex::<32>);
        let (Some(device), Some(host_hash), Some(dial_hash)) = (device, host_hash, dial_hash)
        else {
            return Err(format!("baris {} tidak valid", number + 1));
        };
        registry.insert(
            device,
            Entry {
                host_hash,
                dial_hash,
            },
        );
    }
    Ok(registry)
}

fn read_or_empty(path: &Path) -> io::Result<String> {
    match fs::read_to_string(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        other => other,
    }
}

/// Tulis lewat berkas sementara agar server tidak pernah membaca setengah isi.
fn replace(path: &Path, text: &str) -> io::Result<()> {
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, text)?;
    fs::rename(&temporary, path)
}

pub fn enroll(path: &Path, name: &str) -> io::Result<Enrolled> {
    let enrolled = Enrolled {
        device: random()?,
        host_key: random::<KEY_LEN>()?,
        dial_key: random::<KEY_LEN>()?,
    };
    let mut text = read_or_empty(path)?;
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    let name: String = name.chars().filter(|c| !c.is_control()).take(64).collect();
    text.push_str(&format!(
        "{} {} {} {name}\n",
        to_hex(&enrolled.device),
        to_hex(&hash(&enrolled.host_key)),
        to_hex(&hash(&enrolled.dial_key)),
    ));
    replace(path, &text)?;
    Ok(enrolled)
}

/// `false` bila id tidak terdaftar.
pub fn revoke(path: &Path, device: &DeviceId) -> io::Result<bool> {
    let text = fs::read_to_string(path)?;
    let id = to_hex(device);
    let kept: Vec<&str> = text
        .lines()
        .filter(|line| {
            !line
                .split_whitespace()
                .next()
                .is_some_and(|first| first.eq_ignore_ascii_case(&id))
        })
        .collect();
    if kept.len() == text.lines().count() {
        return Ok(false);
    }
    let mut out = kept.join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    replace(path, &out)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_known_value() {
        assert_eq!(
            to_hex(&hash(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn enroll_then_revoke() {
        let path = std::env::temp_dir().join(format!(
            "deskpal-relay-store-{}",
            to_hex(&random::<8>().unwrap())
        ));
        let first = enroll(&path, "HP satu\n# bukan baris baru").unwrap();
        let second = enroll(&path, "HP dua").unwrap();
        let text = fs::read_to_string(&path).unwrap();
        let registry = parse(&text).unwrap();
        assert_eq!(registry.len(), 2);
        assert_eq!(registry[&first.device].host_hash, hash(&first.host_key));
        assert_eq!(registry[&first.device].dial_hash, hash(&first.dial_key));
        assert!(!text.contains(&to_hex(&first.host_key)));
        assert!(revoke(&path, &first.device).unwrap());
        assert!(!revoke(&path, &first.device).unwrap());
        let registry = parse(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(registry.keys().collect::<Vec<_>>(), [&second.device]);
        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn broken_line_rejects_the_file() {
        assert!(parse("# komentar\n\nzz 00 00 nama\n").is_err());
        assert_eq!(parse("# komentar\n\n").unwrap().len(), 0);
    }
}
