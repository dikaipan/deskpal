//! HP yang dipercaya laptop ini (ADR-009). Format dan perilaku sama dengan `TrustStore.cpp`.

use std::path::{Path, PathBuf};

use crate::{SecurityError, identity::data_directory, win};

/// Entropy DPAPI tambahan: mengikat blob ke tujuan ini (sama dengan C++).
const ENTROPY: &[u8] = b"Deskpal Link trusted phones v1";
const DESCRIPTION: &str = "Deskpal trusted phones";

/// Satu HP tepercaya.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustedPhone {
    /// SHA-256 sertifikat HP, hex huruf kecil.
    pub fingerprint_hex: String,
    /// Nama yang diiklankan HP.
    pub name: String,
    /// Alamat terakhir yang berhasil (cadangan bila discovery tidak menemukan apa pun).
    pub last_host: String,
}

/// Daftar HP tepercaya.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrustStore {
    phones: Vec<TrustedPhone>,
}

impl TrustStore {
    /// `%LOCALAPPDATA%\Deskpal\trusted.dat`.
    pub fn default_path() -> Result<PathBuf, SecurityError> {
        Ok(data_directory()?.join("trusted.dat"))
    }

    /// Membaca berkas DPAPI. Berkas tidak ada = belum ada HP tepercaya.
    pub fn load_from(path: &Path) -> Result<Self, SecurityError> {
        let sealed = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.into()),
        };
        Ok(Self::parse(&win::unprotect(&sealed, ENTROPY)?))
    }

    /// Menulis berkas DPAPI. Ditulis ke berkas sementara lalu diganti, agar berkas lama tidak
    /// rusak bila proses berhenti di tengah (C++ menulis langsung; isi berkasnya sama).
    pub fn save_to(&self, path: &Path) -> Result<(), SecurityError> {
        let sealed = win::protect(self.serialize().as_bytes(), ENTROPY, DESCRIPTION)?;
        let tmp = path.with_extension("dat.tmp");
        std::fs::write(&tmp, sealed)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }

    /// Teks polos: `fingerprint\tlast_host\tname` per baris. Baris tanpa dua tab dilewati;
    /// nama boleh berisi tab (semua sesudah tab kedua), sama seperti C++.
    pub fn parse(text: &[u8]) -> Self {
        let phones = text
            .split(|&b| b == b'\n')
            .filter_map(|line| {
                let a = line.iter().position(|&b| b == b'\t')?;
                let b = a + 1 + line[a + 1..].iter().position(|&b| b == b'\t')?;
                let field = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
                Some(TrustedPhone {
                    fingerprint_hex: field(&line[..a]),
                    last_host: field(&line[a + 1..b]),
                    name: field(&line[b + 1..]),
                })
            })
            .collect();
        Self { phones }
    }

    pub fn serialize(&self) -> String {
        self.phones
            .iter()
            .map(|p| format!("{}\t{}\t{}\n", p.fingerprint_hex, p.last_host, p.name))
            .collect()
    }

    pub fn phones(&self) -> &[TrustedPhone] {
        &self.phones
    }

    pub fn find(&self, fingerprint_hex: &str) -> Option<&TrustedPhone> {
        self.phones
            .iter()
            .find(|p| p.fingerprint_hex == fingerprint_hex)
    }

    /// HP tepercaya yang sidik jarinya diawali `prefix` (record DNS-SD `fp`); minimal 8 hex.
    pub fn find_by_prefix(&self, prefix: &str) -> Option<&TrustedPhone> {
        if prefix.len() < 8 {
            return None;
        }
        self.phones
            .iter()
            .find(|p| p.fingerprint_hex.starts_with(prefix))
    }

    /// Alamat tidak membuktikan identitas; hanya untuk mengisi pilihan awal.
    pub fn find_by_host(&self, host: &str) -> Option<&TrustedPhone> {
        self.phones.iter().find(|p| p.last_host == host)
    }

    /// Memperbarui alamat HP yang sudah terautentikasi. Sidik jari tidak dikenal tidak membuat
    /// kepercayaan baru.
    pub fn remember_connection(
        &mut self,
        fingerprint_hex: &str,
        host: &str,
    ) -> Option<&TrustedPhone> {
        let phone = self
            .phones
            .iter_mut()
            .find(|p| p.fingerprint_hex == fingerprint_hex)?;
        phone.last_host = host.to_owned();
        Some(phone)
    }

    /// Tambah, atau perbarui bila sidik jari sudah ada.
    pub fn put(&mut self, phone: TrustedPhone) {
        match self
            .phones
            .iter_mut()
            .find(|p| p.fingerprint_hex == phone.fingerprint_hex)
        {
            Some(existing) => *existing = phone,
            None => self.phones.push(phone),
        }
    }

    /// Hapus semua HP yang sidik jarinya diawali `prefix`. Prefix kosong tidak menghapus apa pun.
    pub fn remove(&mut self, prefix: &str) -> bool {
        let before = self.phones.len();
        if !prefix.is_empty() {
            self.phones
                .retain(|p| !p.fingerprint_hex.starts_with(prefix));
        }
        self.phones.len() != before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn phone(fp: char, name: &str, host: &str) -> TrustedPhone {
        TrustedPhone {
            fingerprint_hex: fp.to_string().repeat(64),
            name: name.into(),
            last_host: host.into(),
        }
    }

    /// Port dari `windows-client/tests/TrustStoreTest.cpp` (regresi alamat bersama).
    #[test]
    fn shared_address_keeps_identity() {
        let (xiaomi, iqoo, unknown) = ("a".repeat(64), "b".repeat(64), "c".repeat(64));
        let mut store = TrustStore::default();
        store.put(phone('a', "Xiaomi", "127.0.0.1"));
        store.put(phone('b', "I2401", "127.0.0.1"));
        assert_eq!(store.find_by_host("127.0.0.1").unwrap().name, "Xiaomi");
        assert_eq!(
            store.remember_connection(&iqoo, "127.0.0.1").unwrap().name,
            "I2401"
        );
        assert_eq!(store.find(&xiaomi).unwrap().name, "Xiaomi");
        let moved = store.remember_connection(&iqoo, "192.168.1.10").unwrap();
        assert_eq!(
            (moved.name.as_str(), moved.last_host.as_str()),
            ("I2401", "192.168.1.10")
        );
        assert_eq!(store.find(&xiaomi).unwrap().last_host, "127.0.0.1");
        assert!(store.remember_connection(&unknown, "127.0.0.1").is_none());
        assert_eq!(store.phones().len(), 2);
        store.put(phone('b', "Xiaomi", "127.0.0.1"));
        store.put(phone('b', "I2401", "127.0.0.1"));
        assert_eq!(
            store.remember_connection(&iqoo, "127.0.0.1").unwrap().name,
            "I2401"
        );
        assert_eq!(store.phones().len(), 2);
    }

    #[test]
    fn text_format_matches_cpp() {
        let text =
            b"aaaa\t10.0.0.2\tHP Han\nbad line\ncccc\t\tName\twith tab\n\nlast\th\tno newline";
        let store = TrustStore::parse(text);
        let names: Vec<_> = store.phones().iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["HP Han", "Name\twith tab", "no newline"]);
        assert_eq!(store.phones()[0].last_host, "10.0.0.2");
        assert_eq!(store.phones()[1].last_host, "");
        let again = TrustStore::parse(store.serialize().as_bytes());
        assert_eq!(again, store);
        assert!(store.serialize().ends_with("no newline\n"));
    }

    #[test]
    fn prefix_rules() {
        let mut store = TrustStore::default();
        store.put(phone('a', "A", "h"));
        assert!(store.find_by_prefix("aaaaaaa").is_none());
        assert!(store.find_by_prefix("aaaaaaaa").is_some());
        assert!(!store.remove(""));
        assert!(store.remove("aa"));
        assert!(store.phones().is_empty());
    }

    #[test]
    fn dpapi_round_trip_in_temp_file() {
        let dir = std::env::temp_dir().join(format!("deskpal-trust-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("trusted.dat");
        let mut store = TrustStore::default();
        store.put(phone('d', "Pixel ñ", "192.168.1.3"));
        store.save_to(&path).unwrap();
        let raw = std::fs::read(&path).unwrap();
        assert!(
            !raw.windows(5).any(|w| w == b"Pixel"),
            "isi harus terenkripsi"
        );
        assert_eq!(TrustStore::load_from(&path).unwrap(), store);
        assert!(
            TrustStore::load_from(&dir.join("tidak-ada.dat"))
                .unwrap()
                .phones()
                .is_empty()
        );
        std::fs::write(&path, b"bukan dpapi").unwrap();
        assert!(TrustStore::load_from(&path).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
