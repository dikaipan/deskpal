//! Identitas Deskpal Link laptop ini: kunci ECDSA P-256 di CNG + sertifikat self-signed.
//!
//! R1 hanya membaca identitas yang dibuat client C++. Membuat identitas baru dan memasangnya ke
//! Schannel dikerjakan di R2 bersama TLS.

use std::path::{Path, PathBuf};

use crate::{Fingerprint, SecurityError, crypto, win};

/// Nama kunci CNG milik client C++ (`kKeyName` di `ClientIdentity.cpp`).
pub const KEY_NAME: &str = "Deskpal Link client";

/// `%LOCALAPPDATA%\Deskpal`. Tidak membuat folder.
pub fn data_directory() -> Result<PathBuf, SecurityError> {
    Ok(win::local_app_data()?.join("Deskpal"))
}

/// Identitas yang sudah ada dan cocok dengan kuncinya.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientIdentity {
    certificate_der: Vec<u8>,
    fingerprint: Fingerprint,
}

impl ClientIdentity {
    /// Membaca `client.cer` di `dir` dan memastikan kunci publiknya sama dengan kunci CNG
    /// [`KEY_NAME`]. `Ok(None)` berarti tidak ada identitas yang bisa dipakai: berkas atau kunci
    /// tidak ada, atau sertifikat tidak cocok (client C++ akan membuat ulang dalam kasus itu).
    /// Tidak pernah menulis apa pun.
    pub fn open_existing(dir: &Path) -> Result<Option<Self>, SecurityError> {
        Self::open_with_key(dir, KEY_NAME)
    }

    /// Sama dengan [`Self::open_existing`] untuk kunci CNG bernama lain (tes).
    pub fn open_with_key(dir: &Path, key_name: &str) -> Result<Option<Self>, SecurityError> {
        let der = match std::fs::read(dir.join("client.cer")) {
            Ok(d) if !d.is_empty() => d,
            Ok(_) => return Ok(None),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let Some(key) = win::cng_public_key(key_name)? else {
            return Ok(None);
        };
        if win::certificate_public_key(&der)? != key {
            return Ok(None);
        }
        Ok(Some(Self::from_der(der)?))
    }

    fn from_der(certificate_der: Vec<u8>) -> Result<Self, SecurityError> {
        let fingerprint = crypto::sha256(&[&certificate_der])?;
        Ok(Self {
            certificate_der,
            fingerprint,
        })
    }

    pub fn certificate_der(&self) -> &[u8] {
        &self.certificate_der
    }

    /// SHA-256 DER sertifikat: yang dipin oleh HP.
    pub fn fingerprint(&self) -> &Fingerprint {
        &self.fingerprint
    }

    pub fn fingerprint_hex(&self) -> String {
        crypto::to_hex(&self.fingerprint)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_identity_is_none() {
        let dir = std::env::temp_dir().join(format!("deskpal-id-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(ClientIdentity::open_existing(&dir).unwrap(), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn data_directory_ends_with_deskpal() {
        assert!(data_directory().unwrap().ends_with("Deskpal"));
    }
}
