//! Keputusan kepercayaan atas sertifikat HP (ADR-009), sama dengan `checkHost` di `App.cpp`.

use link_security::TrustStore;

use crate::error::{Error, Result};

/// Apa yang diketahui laptop sebelum bicara dengan HP.
#[derive(Debug, Clone, Default)]
pub struct PinPolicy {
    /// Sidik jari HP yang diharapkan (dari discovery / alamat yang dikenal).
    pub expected_fp: Option<String>,
    /// HP yang dipilih pengguna; sertifikat lain ditolak.
    pub selected_fp: Option<String>,
    /// Pairing ulang eksplisit (`--pair`): sertifikat baru boleh menggantikan yang dipercaya.
    pub force_pair: bool,
    /// Resume: sertifikat harus sama dengan sesi yang dipulihkan.
    pub resume_fp: Option<String>,
    /// Lewat relay internet: hanya HP yang sudah dipasangkan di jaringan lokal.
    pub known_only: bool,
}

/// Hasil keputusan untuk sertifikat yang dilihat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostDecision {
    /// Laptop sudah mempercayai HP ini (tanpa `force_pair`): HELLO tanpa flag pairing.
    pub trusted: bool,
    /// Nama HP yang tersimpan, bila dikenal.
    pub known_name: Option<String>,
}

/// Memutuskan apakah koneksi boleh dilanjutkan. Tidak pernah diam-diam memasangkan HP lain di
/// tempat HP yang diharapkan.
pub fn decide_host(policy: &PinPolicy, trust: &TrustStore, fp_hex: &str) -> Result<HostDecision> {
    if policy
        .selected_fp
        .as_deref()
        .is_some_and(|sel| sel != fp_hex)
        && !policy.force_pair
    {
        return Err(Error::Refused(
            "Identitas HP berbeda dari perangkat yang dipilih. Koneksi ditolak.".into(),
        ));
    }
    if policy
        .resume_fp
        .as_deref()
        .is_some_and(|resume| resume != fp_hex)
    {
        return Err(Error::Refused(
            "Resume ditolak: identitas HP berubah".into(),
        ));
    }
    let known = trust.find(fp_hex);
    if policy.known_only && (known.is_none() || policy.force_pair) {
        return Err(Error::Refused(
            "Lewat internet hanya bisa ke HP yang sudah dipasangkan. Sambungkan sekali di Wi-Fi \
             yang sama dan pilih Percayai di HP."
                .into(),
        ));
    }
    if known.is_none() && policy.expected_fp.is_some() && !policy.force_pair {
        return Err(Error::Refused(
            "Sertifikat HP berbeda dari yang dipercaya laptop ini, koneksi ditolak.\n\n\
             Kalau aplikasi Deskpal di HP memang baru dipasang ulang / data dihapus, jalankan dengan \
             --pair untuk pairing ulang. Kalau tidak, bisa jadi ada perangkat lain yang menyamar."
                .into(),
        ));
    }
    Ok(HostDecision {
        trusted: known.is_some() && !policy.force_pair,
        known_name: known.map(|p| p.name.clone()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use link_security::TrustedPhone;

    fn trust_with(fp: &str) -> TrustStore {
        let mut t = TrustStore::default();
        t.put(TrustedPhone {
            fingerprint_hex: fp.into(),
            name: "iQOO".into(),
            last_host: "127.0.0.1".into(),
        });
        t
    }

    #[test]
    fn known_phone_is_trusted() {
        let trust = trust_with("aa");
        let d = decide_host(&PinPolicy::default(), &trust, "aa").unwrap();
        assert!(d.trusted);
        assert_eq!(d.known_name.as_deref(), Some("iQOO"));
    }

    #[test]
    fn unknown_phone_without_expectation_needs_pairing() {
        let d = decide_host(&PinPolicy::default(), &TrustStore::default(), "bb").unwrap();
        assert!(!d.trusted);
        assert_eq!(d.known_name, None);
    }

    #[test]
    fn expected_phone_replaced_by_stranger_is_refused() {
        let policy = PinPolicy {
            expected_fp: Some("aa".into()),
            ..Default::default()
        };
        let err = decide_host(&policy, &trust_with("aa"), "bb").unwrap_err();
        assert!(err.to_string().contains("berbeda"), "{err}");
        // --pair mengizinkan pairing ulang.
        let forced = PinPolicy {
            force_pair: true,
            ..policy
        };
        assert!(
            !decide_host(&forced, &trust_with("aa"), "bb")
                .unwrap()
                .trusted
        );
        // --pair juga membuat HP yang dikenal tidak dianggap tepercaya.
        assert!(
            !decide_host(&forced, &trust_with("aa"), "aa")
                .unwrap()
                .trusted
        );
    }

    #[test]
    fn relay_refuses_unpaired_phones_and_pairing() {
        let policy = PinPolicy {
            known_only: true,
            ..Default::default()
        };
        assert!(decide_host(&policy, &trust_with("aa"), "aa").is_ok());
        assert!(decide_host(&policy, &trust_with("aa"), "bb").is_err());
        let forced = PinPolicy {
            force_pair: true,
            ..policy
        };
        assert!(decide_host(&forced, &trust_with("aa"), "aa").is_err());
    }

    #[test]
    fn selected_and_resume_fingerprints_are_enforced() {
        let selected = PinPolicy {
            selected_fp: Some("aa".into()),
            ..Default::default()
        };
        assert!(decide_host(&selected, &trust_with("aa"), "aa").is_ok());
        assert!(decide_host(&selected, &trust_with("aa"), "cc").is_err());
        let resume = PinPolicy {
            resume_fp: Some("aa".into()),
            ..Default::default()
        };
        assert!(decide_host(&resume, &trust_with("aa"), "aa").is_ok());
        assert!(decide_host(&resume, &trust_with("aa"), "dd").is_err());
    }
}
