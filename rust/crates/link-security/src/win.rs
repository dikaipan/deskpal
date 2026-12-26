//! Pembungkus kecil API Windows (CNG, DPAPI, crypt32, shell32). Satu-satunya tempat `unsafe`
//! di crate ini; setiap blok menjelaskan mengapa pemanggilannya aman.

use std::path::PathBuf;

use windows::Win32::Foundation::{HLOCAL, LocalFree, NTE_BAD_KEYSET};
use windows::Win32::Security::Cryptography::{
    BCRYPT_ECCPUBLIC_BLOB, BCRYPT_KEY_HANDLE, BCRYPT_SHA256_ALG_HANDLE,
    BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptDestroyKey, BCryptExportKey, BCryptGenRandom,
    BCryptHash, CERT_CONTEXT, CERT_KEY_SPEC, CRYPT_IMPORT_PUBLIC_KEY_FLAGS, CRYPT_INTEGER_BLOB,
    CRYPTPROTECT_UI_FORBIDDEN, CertCreateCertificateContext, CertFreeCertificateContext,
    CryptImportPublicKeyInfoEx2, CryptProtectData, CryptUnprotectData, MS_KEY_STORAGE_PROVIDER,
    NCRYPT_FLAGS, NCRYPT_HANDLE, NCRYPT_KEY_HANDLE, NCRYPT_PROV_HANDLE, NCryptExportKey,
    NCryptFreeObject, NCryptOpenKey, NCryptOpenStorageProvider, X509_ASN_ENCODING,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{FOLDERID_LocalAppData, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
use windows::core::HSTRING;

use crate::SecurityError;

fn fail(call: &'static str) -> impl FnOnce(windows::core::Error) -> SecurityError {
    move |error| SecurityError::Windows { call, error }
}

pub fn sha256(data: &[u8]) -> Result<[u8; 32], SecurityError> {
    let mut out = [0u8; 32];
    // SAFETY: pseudo-handle SHA-256 bawaan Windows 10+; slice input/output valid selama panggilan.
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, data, &mut out) }
        .ok()
        .map_err(fail("BCryptHash"))?;
    Ok(out)
}

pub fn fill_random(out: &mut [u8]) -> Result<(), SecurityError> {
    // SAFETY: buffer valid dan dapat ditulis; tanpa handle algoritma memakai RNG sistem.
    unsafe { BCryptGenRandom(None, out, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }
        .ok()
        .map_err(fail("BCryptGenRandom"))
}

fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(data.len()).expect("blob DPAPI di bawah 4 GiB"),
        // DPAPI hanya membaca input; cast ke *mut mengikuti tanda tangan API.
        pbData: data.as_ptr().cast_mut(),
    }
}

/// Menyalin keluaran DPAPI lalu membebaskannya dengan `LocalFree`.
fn take_local(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    if out.pbData.is_null() {
        return Vec::new();
    }
    // SAFETY: DPAPI mengembalikan buffer `cbData` byte yang dialokasikan LocalAlloc; dibaca sekali
    // lalu dibebaskan tepat satu kali.
    unsafe {
        let data = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(out.pbData.cast())));
        data
    }
}

/// `CryptUnprotectData` untuk pengguna Windows saat ini.
pub fn unprotect(sealed: &[u8], entropy: &[u8]) -> Result<Vec<u8>, SecurityError> {
    let (input, entropy) = (blob(sealed), blob(entropy));
    let mut out = CRYPT_INTEGER_BLOB::default();
    // SAFETY: semua pointer menunjuk ke blob yang hidup selama panggilan; tanpa UI.
    unsafe {
        CryptUnprotectData(
            &input,
            None,
            Some(&entropy),
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out,
        )
    }
    .map_err(fail("CryptUnprotectData"))?;
    Ok(take_local(out))
}

/// `CryptProtectData` untuk pengguna Windows saat ini.
pub fn protect(plain: &[u8], entropy: &[u8], description: &str) -> Result<Vec<u8>, SecurityError> {
    let (input, entropy) = (blob(plain), blob(entropy));
    let mut out = CRYPT_INTEGER_BLOB::default();
    // SAFETY: seperti `unprotect`; deskripsi adalah HSTRING yang hidup selama panggilan.
    unsafe {
        CryptProtectData(
            &input,
            &HSTRING::from(description),
            Some(&entropy),
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out,
        )
    }
    .map_err(fail("CryptProtectData"))?;
    Ok(take_local(out))
}

pub fn local_app_data() -> Result<PathBuf, SecurityError> {
    // SAFETY: GUID konstanta; string hasil dibebaskan dengan CoTaskMemFree sesudah disalin.
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_LocalAppData, KF_FLAG_DEFAULT, None)
            .map_err(fail("SHGetKnownFolderPath"))?;
        let path = p.to_string();
        CoTaskMemFree(Some(p.0.cast_const().cast()));
        path.map(PathBuf::from)
            .map_err(|_| SecurityError::Format("path LocalAppData bukan UTF-16 valid"))
    }
}

struct Ncrypt(NCRYPT_HANDLE);

impl Drop for Ncrypt {
    fn drop(&mut self) {
        // SAFETY: handle dibuka oleh NCrypt dan dibebaskan tepat sekali.
        let _ = unsafe { NCryptFreeObject(self.0) };
    }
}

/// Blob `BCRYPT_ECCPUBLIC_BLOB` kunci CNG `name`, atau `None` bila kunci tidak ada.
pub fn cng_public_key(name: &str) -> Result<Option<Vec<u8>>, SecurityError> {
    let mut provider = NCRYPT_PROV_HANDLE::default();
    // SAFETY: out-pointer valid; handle dibungkus guard sesudah berhasil.
    unsafe { NCryptOpenStorageProvider(&mut provider, MS_KEY_STORAGE_PROVIDER, 0) }
        .map_err(fail("NCryptOpenStorageProvider"))?;
    let _provider = Ncrypt(provider.into());
    let mut key = NCRYPT_KEY_HANDLE::default();
    // SAFETY: provider hidup; nama berupa HSTRING yang hidup selama panggilan.
    let opened = unsafe {
        NCryptOpenKey(
            provider,
            &mut key,
            &HSTRING::from(name),
            CERT_KEY_SPEC(0),
            NCRYPT_FLAGS(0),
        )
    };
    match opened {
        Ok(()) => {}
        Err(e) if e.code() == NTE_BAD_KEYSET => return Ok(None),
        Err(e) => return Err(fail("NCryptOpenKey")(e)),
    }
    let _key = Ncrypt(key.into());
    let mut size = 0u32;
    // SAFETY: panggilan pertama hanya menanyakan ukuran; kedua menulis ke buffer sebesar itu.
    unsafe {
        NCryptExportKey(
            key,
            None,
            BCRYPT_ECCPUBLIC_BLOB,
            None,
            None,
            &mut size,
            NCRYPT_FLAGS(0),
        )
        .map_err(fail("NCryptExportKey"))?;
        let mut out = vec![0u8; size as usize];
        NCryptExportKey(
            key,
            None,
            BCRYPT_ECCPUBLIC_BLOB,
            None,
            Some(&mut out),
            &mut size,
            NCRYPT_FLAGS(0),
        )
        .map_err(fail("NCryptExportKey"))?;
        out.truncate(size as usize);
        Ok(Some(out))
    }
}

struct Cert(*mut CERT_CONTEXT);

impl Drop for Cert {
    fn drop(&mut self) {
        // SAFETY: konteks dibuat CertCreateCertificateContext dan dibebaskan tepat sekali.
        let _ = unsafe { CertFreeCertificateContext(Some(self.0)) };
    }
}

struct BKey(BCRYPT_KEY_HANDLE);

impl Drop for BKey {
    fn drop(&mut self) {
        // SAFETY: handle dibuat CryptImportPublicKeyInfoEx2 dan dihancurkan tepat sekali.
        let _ = unsafe { BCryptDestroyKey(self.0) };
    }
}

/// Blob `BCRYPT_ECCPUBLIC_BLOB` dari kunci publik sertifikat DER.
pub fn certificate_public_key(der: &[u8]) -> Result<Vec<u8>, SecurityError> {
    // SAFETY: CertCreateCertificateContext menyalin DER; null berarti DER tidak valid.
    let cert = unsafe { CertCreateCertificateContext(X509_ASN_ENCODING, der) };
    if cert.is_null() {
        return Err(SecurityError::Format(
            "sertifikat client bukan DER X.509 valid",
        ));
    }
    let cert = Cert(cert);
    let mut key = BCRYPT_KEY_HANDLE::default();
    // SAFETY: cert.0 dan pCertInfo valid selama guard hidup.
    unsafe {
        CryptImportPublicKeyInfoEx2(
            X509_ASN_ENCODING,
            &(*(*cert.0).pCertInfo).SubjectPublicKeyInfo,
            CRYPT_IMPORT_PUBLIC_KEY_FLAGS(0),
            None,
            &mut key,
        )
    }
    .map_err(fail("CryptImportPublicKeyInfoEx2"))?;
    let key = BKey(key);
    let mut size = 0u32;
    // SAFETY: pola dua panggilan seperti `cng_public_key`.
    unsafe {
        BCryptExportKey(key.0, None, BCRYPT_ECCPUBLIC_BLOB, None, &mut size, 0)
            .ok()
            .map_err(fail("BCryptExportKey"))?;
        let mut out = vec![0u8; size as usize];
        BCryptExportKey(
            key.0,
            None,
            BCRYPT_ECCPUBLIC_BLOB,
            Some(&mut out),
            &mut size,
            0,
        )
        .ok()
        .map_err(fail("BCryptExportKey"))?;
        out.truncate(size as usize);
        Ok(out)
    }
}
