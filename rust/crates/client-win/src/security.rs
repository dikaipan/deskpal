//! Implementasi [`Security`] di atas `TrustStore` (dipakai CLI dan tes).

use std::path::PathBuf;

use link_security::{TrustStore, TrustedPhone};

use crate::error::Result;
use crate::link::{PinPolicy, Security, decide_host};

/// Cara menjawab "apakah kode di HP sama?".
pub type ConfirmFn = Box<dyn FnMut(&str, &str) -> bool>;

pub struct TrustSecurity {
    pub trust: TrustStore,
    /// Berkas `trusted.dat`; `None` = jangan simpan (tes).
    pub trust_path: Option<PathBuf>,
    pub policy: PinPolicy,
    /// Alamat HP, dicatat sebagai `last_host` saat pairing.
    pub host: String,
    pub confirm: ConfirmFn,
    /// Nama HP dari hasil `check_host`/pairing (untuk judul/log).
    pub phone_name: String,
}

impl Security for TrustSecurity {
    fn check_host(&mut self, host_fp_hex: &str) -> Result<bool> {
        let d = decide_host(&self.policy, &self.trust, host_fp_hex)?;
        self.phone_name = d.known_name.unwrap_or_default();
        Ok(d.trusted)
    }

    fn confirm_code(&mut self, phone_name: &str, code: &str) -> bool {
        self.phone_name = phone_name.to_owned();
        let shown = format!("{} {}", &code[..3], &code[3..]);
        (self.confirm)(phone_name, &shown)
    }

    fn on_paired(&mut self, host_fp_hex: &str, phone_name: &str, trusted: bool) {
        if !trusted {
            return; // "Izinkan sekali": tidak ada yang disimpan di kedua sisi
        }
        // Alamat kosong (sambungan USB) tidak menghapus alamat Wi-Fi yang sudah dikenal.
        let last_host = if self.host.is_empty() {
            let known = self.trust.find(host_fp_hex);
            known.map(|p| p.last_host.clone()).unwrap_or_default()
        } else {
            self.host.clone()
        };
        self.trust.put(TrustedPhone {
            fingerprint_hex: host_fp_hex.to_owned(),
            name: phone_name.to_owned(),
            last_host,
        });
        if let Some(path) = &self.trust_path
            && let Err(e) = self.trust.save_to(path)
        {
            eprintln!("daftar HP tepercaya tidak bisa disimpan: {e}");
        }
    }
}
