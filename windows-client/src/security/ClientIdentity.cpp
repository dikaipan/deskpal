#include "security/ClientIdentity.h"

#include <ncrypt.h>
#include <shlobj.h>

#include <fstream>
#include <iterator>

namespace deskpal::security {

namespace {

constexpr wchar_t kKeyName[] = L"Deskpal Link client";
constexpr wchar_t kSubject[] = L"CN=Deskpal Link client";

std::string Status(const char* what, SECURITY_STATUS s) {
    char buf[96];
    std::snprintf(buf, sizeof(buf), "%s failed (0x%08lX)", what, static_cast<unsigned long>(s));
    return buf;
}

// Opens the persisted key, creating it the first time.
NCRYPT_KEY_HANDLE OpenOrCreateKey(bool& created, std::string& error) {
    NCRYPT_PROV_HANDLE provider = 0;
    SECURITY_STATUS s = NCryptOpenStorageProvider(&provider, MS_KEY_STORAGE_PROVIDER, 0);
    if (s != ERROR_SUCCESS) {
        error = Status("NCryptOpenStorageProvider", s);
        return 0;
    }
    NCRYPT_KEY_HANDLE key = 0;
    created = false;
    s = NCryptOpenKey(provider, &key, kKeyName, 0, 0);
    if (s != ERROR_SUCCESS) {
        s = NCryptCreatePersistedKey(provider, &key, NCRYPT_ECDSA_P256_ALGORITHM, kKeyName, 0, 0);
        // Export policy defaults to "not exportable"; nothing to set.
        if (s == ERROR_SUCCESS) s = NCryptFinalizeKey(key, 0);
        if (s != ERROR_SUCCESS) {
            error = Status("creating the client key", s);
            if (key) NCryptFreeObject(key);
            key = 0;
        }
        created = key != 0;
    }
    NCryptFreeObject(provider);
    return key;
}

PCCERT_CONTEXT CreateCertificate(NCRYPT_KEY_HANDLE key, std::string& error) {
    DWORD nameSize = 0;
    CertStrToNameW(X509_ASN_ENCODING, kSubject, CERT_X500_NAME_STR, nullptr, nullptr, &nameSize, nullptr);
    Bytes name(nameSize);
    if (!CertStrToNameW(X509_ASN_ENCODING, kSubject, CERT_X500_NAME_STR, nullptr, name.data(), &nameSize, nullptr)) {
        error = "CertStrToName failed";
        return nullptr;
    }
    CERT_NAME_BLOB subject{nameSize, name.data()};
    CRYPT_ALGORITHM_IDENTIFIER algorithm{};
    algorithm.pszObjId = const_cast<LPSTR>(szOID_ECDSA_SHA256);
    // Validity is not checked by the phone (pinning by fingerprint); keep it wide.
    SYSTEMTIME start{2020, 1, 0, 1}, end{2099, 12, 0, 31};
    PCCERT_CONTEXT cert = CertCreateSelfSignCertificate(key, &subject, 0, nullptr, &algorithm, &start, &end, nullptr);
    if (!cert) error = "CertCreateSelfSignCertificate failed (" + std::to_string(GetLastError()) + ")";
    return cert;
}

// True when the certificate's public key belongs to [key] (the key may have been recreated).
bool CertificateMatchesKey(PCCERT_CONTEXT cert, NCRYPT_KEY_HANDLE key) {
    BCRYPT_KEY_HANDLE certKey = nullptr;
    if (!CryptImportPublicKeyInfoEx2(X509_ASN_ENCODING, &cert->pCertInfo->SubjectPublicKeyInfo, 0, nullptr, &certKey)) return false;
    auto exportBlob = [](auto exporter) {
        DWORD size = 0;
        exporter(nullptr, 0, &size);
        Bytes blob(size);
        if (exporter(blob.data(), size, &size) != 0) blob.clear();
        return blob;
    };
    const Bytes a = exportBlob([&](PUCHAR out, ULONG n, ULONG* got) {
        return BCryptExportKey(certKey, nullptr, BCRYPT_ECCPUBLIC_BLOB, out, n, got, 0);
    });
    const Bytes b = exportBlob([&](PUCHAR out, ULONG n, ULONG* got) {
        return static_cast<NTSTATUS>(NCryptExportKey(key, 0, BCRYPT_ECCPUBLIC_BLOB, nullptr, out, n, got, 0));
    });
    BCryptDestroyKey(certKey);
    return !a.empty() && a == b;
}

}  // namespace

std::filesystem::path DataDirectory() {
    PWSTR base = nullptr;
    std::filesystem::path dir;
    if (SUCCEEDED(SHGetKnownFolderPath(FOLDERID_LocalAppData, KF_FLAG_CREATE, nullptr, &base))) {
        dir = std::filesystem::path(base) / L"Deskpal";
        CoTaskMemFree(base);
    } else {
        dir = L"Deskpal";
    }
    std::error_code ec;
    std::filesystem::create_directories(dir, ec);
    return dir;
}

ClientIdentity::~ClientIdentity() {
    if (cert_) CertFreeCertificateContext(cert_);
}

bool ClientIdentity::Load(std::string& error) {
    bool keyCreated = false;
    NCRYPT_KEY_HANDLE key = OpenOrCreateKey(keyCreated, error);
    if (!key) return false;

    const auto certPath = DataDirectory() / L"client.cer";
    if (!keyCreated) {
        std::ifstream in(certPath, std::ios::binary);
        Bytes der((std::istreambuf_iterator<char>(in)), std::istreambuf_iterator<char>());
        if (!der.empty()) {
            cert_ = CertCreateCertificateContext(X509_ASN_ENCODING, der.data(), static_cast<DWORD>(der.size()));
            if (cert_ && !CertificateMatchesKey(cert_, key)) {
                CertFreeCertificateContext(cert_);
                cert_ = nullptr;
            }
        }
    }
    if (!cert_) {
        PCCERT_CONTEXT created = CreateCertificate(key, error);
        if (!created) {
            NCryptFreeObject(key);
            return false;
        }
        // Keep only the encoded certificate; the key reference is attached below the same way for both paths.
        cert_ = CertCreateCertificateContext(X509_ASN_ENCODING, created->pbCertEncoded, created->cbCertEncoded);
        CertFreeCertificateContext(created);
        std::ofstream out(certPath, std::ios::binary | std::ios::trunc);
        out.write(reinterpret_cast<const char*>(cert_->pbCertEncoded), cert_->cbCertEncoded);
    }
    NCryptFreeObject(key);

    // Tell Schannel where the private key lives (CNG provider: dwProvType 0).
    CRYPT_KEY_PROV_INFO info{};
    info.pwszContainerName = const_cast<LPWSTR>(kKeyName);
    info.pwszProvName = const_cast<LPWSTR>(MS_KEY_STORAGE_PROVIDER);
    if (!CertSetCertificateContextProperty(cert_, CERT_KEY_PROV_INFO_PROP_ID, 0, &info)) {
        error = "cannot attach the client key to its certificate";
        return false;
    }
    fingerprint_ = Sha256(Bytes(cert_->pbCertEncoded, cert_->pbCertEncoded + cert_->cbCertEncoded));
    return true;
}

}  // namespace deskpal::security
