//! Identitas laptop untuk Schannel: memakai yang sudah ada, atau membuatnya pada pemakaian
//! pertama (sama dengan `ClientIdentity::Load` C++). Identitas yang cocok tidak pernah ditimpa.

use std::path::Path;

use link_security::{ClientIdentity, KEY_NAME};

use crate::cert::ClientCert;
use crate::error::Result;

const SUBJECT: &str = "CN=Deskpal Link client";

pub fn load_or_create(dir: &Path) -> Result<ClientCert> {
    load_or_create_named(dir, SUBJECT, KEY_NAME)
}

pub(crate) fn load_or_create_named(
    dir: &Path,
    subject: &str,
    key_name: &str,
) -> Result<ClientCert> {
    if let Some(identity) = ClientIdentity::open_with_key(dir, key_name)? {
        return ClientCert::from_der_with_persisted_key(identity.certificate_der(), key_name);
    }
    // Belum ada, atau sertifikat tidak cocok dengan kunci: buat sertifikat baru (kunci yang ada
    // dipakai ulang) lalu simpan bagian publiknya.
    let cert = ClientCert::create_self_signed(subject, key_name)?;
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join("client.cer"), cert.der())?;
    Ok(cert)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_once_then_reuses() {
        let suffix: [u8; 8] = link_security::random_bytes().unwrap();
        let hex = link_security::to_hex(&suffix);
        let key = format!("Deskpal temporary {hex}");
        let dir = std::env::temp_dir().join(format!("deskpal-identity-{hex}"));
        let first = load_or_create_named(&dir, "CN=Deskpal test", &key).unwrap();
        let again = load_or_create_named(&dir, "CN=Deskpal test", &key).unwrap();
        assert_eq!(first.fingerprint().unwrap(), again.fingerprint().unwrap());
        // Berkas sertifikat hilang: kunci yang sama dipakai untuk sertifikat baru.
        std::fs::remove_file(dir.join("client.cer")).unwrap();
        load_or_create_named(&dir, "CN=Deskpal test", &key).unwrap();
        assert!(dir.join("client.cer").exists());
        ClientCert::delete_persisted_key(&key).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
