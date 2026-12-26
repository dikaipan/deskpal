#pragma once

#include <cstdint>
#include <string>
#include <vector>

namespace deskpal::security {

struct TrustedPhone {
    std::string fingerprintHex;  // SHA-256 of the phone's certificate
    std::string name;            // as the phone advertised it
    std::string lastHost;        // last address that worked (fallback when discovery finds nothing)
};

// Phones this laptop trusts (ADR-009), in %LOCALAPPDATA%\Deskpal\trusted.dat, encrypted with
// DPAPI for the current Windows user so other users cannot read or change it.
class TrustStore {
public:
    bool Load();
    bool Save() const;

    const std::vector<TrustedPhone>& phones() const { return phones_; }
    const TrustedPhone* Find(const std::string& fingerprintHex) const;
    // A trusted phone whose fingerprint starts with [prefix] (the DNS-SD "fp" record).
    const TrustedPhone* FindByPrefix(const std::string& prefix) const;
    const TrustedPhone* FindByHost(const std::string& host) const;
    // Update only the address of the authenticated phone; shared addresses do not identify it.
    const TrustedPhone* RememberConnection(const std::string& fingerprintHex, const std::string& host);
    void Put(const TrustedPhone& phone);  // add or update
    bool Remove(const std::string& fingerprintPrefix);

private:
    std::vector<TrustedPhone> phones_;
};

}  // namespace deskpal::security
