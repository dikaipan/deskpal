#pragma once

#include "security/Crypto.h"

#include <windows.h>
#include <wincrypt.h>

#include <filesystem>
#include <string>

namespace deskpal::security {

// %LOCALAPPDATA%\Deskpal (created on demand): client certificate and trusted phones.
std::filesystem::path DataDirectory();

// This laptop's Deskpal Link identity (ADR-009): an ECDSA P-256 key in the per-user CNG software
// key storage provider (not exportable; Windows protects it with DPAPI) and a self-signed
// certificate for it. Phones pin the SHA-256 of the certificate.
class ClientIdentity {
public:
    ~ClientIdentity();
    bool Load(std::string& error);  // loads, or creates on first use

    PCCERT_CONTEXT certificate() const { return cert_; }
    const Bytes& fingerprint() const { return fingerprint_; }
    std::string fingerprintHex() const { return ToHex(fingerprint_); }

private:
    PCCERT_CONTEXT cert_ = nullptr;
    Bytes fingerprint_;
};

}  // namespace deskpal::security
