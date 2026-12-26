//! Sertifikat client untuk Schannel: kunci ECDSA P-256 di CNG + sertifikat self-signed.
//!
//! Dua cara memakainya:
//! - [`ClientCert::from_der_with_persisted_key`]: identitas yang sudah ada (dibuat client C++),
//!   kuncinya dicari Schannel lewat nama kunci CNG.
//! - [`ClientCert::create_self_signed`]: membuat kunci + sertifikat baru dengan nama kunci CNG.
//! - [`ClientCert::create_temporary`]: sama, tetapi namanya acak dan kuncinya dihapus saat objek
//!   dibuang (tes; tidak menyentuh kunci asli). Kunci tanpa nama membuat
//!   `CertCreateSelfSignCertificate` menggantung, jadi kunci sementara tetap diberi nama.

use link_security::sha256;
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::Security::Cryptography::{
    CERT_CONTEXT, CERT_KEY_PROV_INFO_PROP_ID, CERT_KEY_SPEC, CERT_X500_NAME_STR,
    CRYPT_ALGORITHM_IDENTIFIER, CRYPT_INTEGER_BLOB, CRYPT_KEY_FLAGS, CRYPT_KEY_PROV_INFO,
    CertCreateCertificateContext, CertCreateSelfSignCertificate, CertFreeCertificateContext,
    CertSetCertificateContextProperty, CertStrToNameW, HCRYPTPROV_OR_NCRYPT_KEY_HANDLE,
    MS_KEY_STORAGE_PROVIDER, NCRYPT_ECDSA_P256_ALGORITHM, NCRYPT_FLAGS, NCRYPT_HANDLE,
    NCRYPT_KEY_HANDLE, NCRYPT_PROV_HANDLE, NCryptCreatePersistedKey, NCryptDeleteKey,
    NCryptFinalizeKey, NCryptFreeObject, NCryptOpenKey, NCryptOpenStorageProvider,
    X509_ASN_ENCODING, szOID_ECDSA_SHA256,
};
use windows::core::{HSTRING, PWSTR};

use crate::error::{Error, Result, win};

/// Sertifikat client + (untuk kunci sementara) handle kuncinya. Aman dipakai antar-thread:
/// `CERT_CONTEXT` memakai reference count di dalam crypt32.
pub struct ClientCert {
    ctx: *const CERT_CONTEXT,
    /// Hanya untuk kunci sementara (tes): kunci CNG bernama ini dihapus saat objek dibuang.
    delete_key_name: Option<String>,
}

// SAFETY: CERT_CONTEXT adalah objek crypt32 ber-refcount yang boleh dipakai dari banyak thread
// (dokumentasi CertDuplicateCertificateContext); handle NCrypt tidak dimutasi setelah dibuat.
unsafe impl Send for ClientCert {}
unsafe impl Sync for ClientCert {}

impl Drop for ClientCert {
    fn drop(&mut self) {
        // SAFETY: ctx dan key dimiliki objek ini dan dibebaskan tepat sekali.
        unsafe {
            let _ = CertFreeCertificateContext(Some(self.ctx));
        }
        if let Some(name) = self.delete_key_name.take() {
            let _ = Self::delete_persisted_key(&name);
        }
    }
}

impl ClientCert {
    pub(crate) fn as_ptr(&self) -> *const CERT_CONTEXT {
        self.ctx
    }

    pub fn der(&self) -> &[u8] {
        // SAFETY: pbCertEncoded/cbCertEncoded valid selama konteks hidup.
        unsafe {
            std::slice::from_raw_parts(
                (*self.ctx).pbCertEncoded,
                (*self.ctx).cbCertEncoded as usize,
            )
        }
    }

    /// SHA-256 DER sertifikat.
    pub fn fingerprint(&self) -> Result<[u8; 32]> {
        Ok(sha256(&[self.der()])?)
    }

    /// Identitas yang sudah ada: DER dari `client.cer`, kunci CNG bernama `key_name`.
    pub fn from_der_with_persisted_key(der: &[u8], key_name: &str) -> Result<Self> {
        let ctx = create_context(der)?;
        let mut container = wide(key_name);
        let mut provider = wide_pcwstr(MS_KEY_STORAGE_PROVIDER);
        let info = CRYPT_KEY_PROV_INFO {
            pwszContainerName: PWSTR(container.as_mut_ptr()),
            pwszProvName: PWSTR(provider.as_mut_ptr()),
            dwProvType: 0, // CNG
            dwFlags: CRYPT_KEY_FLAGS(0),
            cProvParam: 0,
            rgProvParam: std::ptr::null_mut(),
            dwKeySpec: 0,
        };
        // SAFETY: `info` dan buffer namanya hidup selama panggilan; properti disalin oleh crypt32.
        let set = unsafe {
            CertSetCertificateContextProperty(
                ctx,
                CERT_KEY_PROV_INFO_PROP_ID,
                0,
                Some(std::ptr::from_ref(&info).cast()),
            )
        };
        if let Err(e) = set {
            // SAFETY: ctx belum dimiliki ClientCert; bebaskan di sini.
            unsafe {
                let _ = CertFreeCertificateContext(Some(ctx));
            }
            return Err(win("CertSetCertificateContextProperty")(e));
        }
        Ok(Self {
            ctx,
            delete_key_name: None,
        })
    }

    /// Kunci + sertifikat sementara: nama kunci acak, dihapus saat objek dibuang.
    pub fn create_temporary(subject: &str) -> Result<Self> {
        let suffix: [u8; 8] = link_security::random_bytes()?;
        let name = format!("Deskpal temporary {}", link_security::to_hex(&suffix));
        let mut cert = Self::create_self_signed(subject, &name)?;
        cert.delete_key_name = Some(name);
        Ok(cert)
    }

    /// Sertifikat self-signed baru (`subject` format X.500, mis. `CN=...`, berlaku 2020–2099 seperti
    /// client C++) untuk kunci ECDSA P-256 bernama `key_name`; kunci dibuat bila belum ada.
    pub fn create_self_signed(subject: &str, key_name: &str) -> Result<Self> {
        let mut provider = NCRYPT_PROV_HANDLE::default();
        // SAFETY: out-pointer valid.
        unsafe { NCryptOpenStorageProvider(&mut provider, MS_KEY_STORAGE_PROVIDER, 0) }
            .map_err(win("NCryptOpenStorageProvider"))?;
        let _provider_guard = NcryptGuard(provider.into());
        let mut key = NCRYPT_KEY_HANDLE::default();
        let name = HSTRING::from(key_name);
        // SAFETY: provider valid; nama hidup selama panggilan.
        let existing =
            unsafe { NCryptOpenKey(provider, &mut key, &name, CERT_KEY_SPEC(0), NCRYPT_FLAGS(0)) }
                .is_ok();
        if !existing {
            // SAFETY: sama seperti di atas.
            unsafe {
                NCryptCreatePersistedKey(
                    provider,
                    &mut key,
                    NCRYPT_ECDSA_P256_ALGORITHM,
                    &name,
                    CERT_KEY_SPEC(0),
                    NCRYPT_FLAGS(0),
                )
            }
            .map_err(win("NCryptCreatePersistedKey"))?;
        }
        let _key_guard = NcryptGuard(key.into());
        if !existing {
            // SAFETY: key valid.
            unsafe { NCryptFinalizeKey(key, NCRYPT_FLAGS(0)) }.map_err(win("NCryptFinalizeKey"))?;
        }

        let subject_der = encode_name(subject)?;
        let name_blob = CRYPT_INTEGER_BLOB {
            cbData: subject_der.len() as u32,
            pbData: subject_der.as_ptr().cast_mut(),
        };
        let algorithm = CRYPT_ALGORITHM_IDENTIFIER {
            pszObjId: windows::core::PSTR(szOID_ECDSA_SHA256.0.cast_mut()),
            Parameters: CRYPT_INTEGER_BLOB::default(),
        };
        let start = SYSTEMTIME {
            wYear: 2020,
            wMonth: 1,
            wDay: 1,
            ..Default::default()
        };
        let end = SYSTEMTIME {
            wYear: 2099,
            wMonth: 12,
            wDay: 31,
            ..Default::default()
        };
        // SAFETY: semua pointer hidup selama panggilan; `key` valid.
        let signed = unsafe {
            CertCreateSelfSignCertificate(
                Some(HCRYPTPROV_OR_NCRYPT_KEY_HANDLE(key.0)),
                &name_blob,
                Default::default(),
                None,
                Some(&algorithm),
                Some(&start),
                Some(&end),
                None,
            )
        };
        if signed.is_null() {
            return Err(Error::Windows {
                call: "CertCreateSelfSignCertificate",
                error: windows::core::Error::from_thread(),
            });
        }
        // Salin hanya DER (seperti C++), lalu hubungkan kunci lewat namanya.
        // SAFETY: signed valid sampai dibebaskan di bawah.
        let der = unsafe {
            std::slice::from_raw_parts((*signed).pbCertEncoded, (*signed).cbCertEncoded as usize)
                .to_vec()
        };
        // SAFETY: signed dibuat di atas dan dibebaskan sekali.
        unsafe {
            let _ = CertFreeCertificateContext(Some(signed));
        }
        Self::from_der_with_persisted_key(&der, key_name)
    }

    /// Menghapus kunci CNG bernama `key_name` (pembersihan tes).
    pub fn delete_persisted_key(key_name: &str) -> Result<()> {
        let mut provider = NCRYPT_PROV_HANDLE::default();
        // SAFETY: out-pointer valid.
        unsafe { NCryptOpenStorageProvider(&mut provider, MS_KEY_STORAGE_PROVIDER, 0) }
            .map_err(win("NCryptOpenStorageProvider"))?;
        let _provider = NcryptGuard(provider.into());
        let mut key = NCRYPT_KEY_HANDLE::default();
        // SAFETY: provider valid; nama hidup selama panggilan.
        unsafe {
            NCryptOpenKey(
                provider,
                &mut key,
                &HSTRING::from(key_name),
                CERT_KEY_SPEC(0),
                NCRYPT_FLAGS(0),
            )
        }
        .map_err(win("NCryptOpenKey"))?;
        // NCryptDeleteKey membebaskan handle jika berhasil.
        // SAFETY: key valid.
        unsafe { NCryptDeleteKey(key, 0) }.map_err(win("NCryptDeleteKey"))
    }
}

struct NcryptGuard(NCRYPT_HANDLE);

impl Drop for NcryptGuard {
    fn drop(&mut self) {
        // SAFETY: handle dibuka NCrypt dan dibebaskan tepat sekali.
        let _ = unsafe { NCryptFreeObject(self.0) };
    }
}

fn create_context(der: &[u8]) -> Result<*const CERT_CONTEXT> {
    // SAFETY: crypt32 menyalin DER; null berarti DER tidak valid.
    let ctx = unsafe { CertCreateCertificateContext(X509_ASN_ENCODING, der) };
    if ctx.is_null() {
        return Err(Error::Protocol(
            "sertifikat bukan DER X.509 valid".to_owned(),
        ));
    }
    Ok(ctx)
}

fn encode_name(subject: &str) -> Result<Vec<u8>> {
    let subject = HSTRING::from(subject);
    let mut size = 0u32;
    // SAFETY: panggilan pertama hanya menanyakan ukuran; kedua menulis ke buffer sebesar itu.
    unsafe {
        CertStrToNameW(
            X509_ASN_ENCODING,
            &subject,
            CERT_X500_NAME_STR,
            None,
            None,
            &mut size,
            None,
        )
        .map_err(win("CertStrToNameW"))?;
        let mut out = vec![0u8; size as usize];
        CertStrToNameW(
            X509_ASN_ENCODING,
            &subject,
            CERT_X500_NAME_STR,
            None,
            Some(out.as_mut_ptr()),
            &mut size,
            None,
        )
        .map_err(win("CertStrToNameW"))?;
        out.truncate(size as usize);
        Ok(out)
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn wide_pcwstr(p: windows::core::PCWSTR) -> Vec<u16> {
    // SAFETY: konstanta Windows berupa string UTF-16 ber-nul yang valid.
    unsafe { p.as_wide() }
        .iter()
        .copied()
        .chain(Some(0))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temporary_certificate_is_created_and_key_removed() {
        let cert = ClientCert::create_temporary("CN=Deskpal test").unwrap();
        assert_eq!(cert.fingerprint().unwrap().len(), 32);
        let name = cert.delete_key_name.clone().unwrap();
        drop(cert);
        // Kunci sudah terhapus: menghapus lagi gagal.
        assert!(ClientCert::delete_persisted_key(&name).is_err());
    }
}
