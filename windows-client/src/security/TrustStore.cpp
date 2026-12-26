#include "security/TrustStore.h"

#include "security/ClientIdentity.h"

#include <windows.h>
#include <dpapi.h>

#include <fstream>
#include <iterator>
#include <sstream>

namespace deskpal::security {

namespace {

// Extra DPAPI entropy: ties the blob to this purpose.
constexpr char kEntropy[] = "Deskpal Link trusted phones v1";

std::filesystem::path StorePath() { return DataDirectory() / L"trusted.dat"; }

DATA_BLOB Blob(const void* p, size_t n) { return DATA_BLOB{static_cast<DWORD>(n), static_cast<BYTE*>(const_cast<void*>(p))}; }

}  // namespace

bool TrustStore::Load() {
    phones_.clear();
    std::ifstream in(StorePath(), std::ios::binary);
    if (!in) return true;  // nothing trusted yet
    const std::string sealed((std::istreambuf_iterator<char>(in)), std::istreambuf_iterator<char>());
    DATA_BLOB input = Blob(sealed.data(), sealed.size());
    DATA_BLOB entropy = Blob(kEntropy, sizeof(kEntropy) - 1);
    DATA_BLOB output{};
    if (!CryptUnprotectData(&input, nullptr, &entropy, nullptr, nullptr, CRYPTPROTECT_UI_FORBIDDEN, &output)) return false;
    std::istringstream text(std::string(reinterpret_cast<char*>(output.pbData), output.cbData));
    LocalFree(output.pbData);
    // One phone per line: fingerprint \t last host \t name
    std::string line;
    while (std::getline(text, line)) {
        const size_t a = line.find('\t');
        const size_t b = a == std::string::npos ? a : line.find('\t', a + 1);
        if (b == std::string::npos) continue;
        phones_.push_back({line.substr(0, a), line.substr(b + 1), line.substr(a + 1, b - a - 1)});
    }
    return true;
}

bool TrustStore::Save() const {
    std::string text;
    for (const auto& p : phones_) text += p.fingerprintHex + '\t' + p.lastHost + '\t' + p.name + '\n';
    DATA_BLOB input = Blob(text.data(), text.size());
    DATA_BLOB entropy = Blob(kEntropy, sizeof(kEntropy) - 1);
    DATA_BLOB output{};
    if (!CryptProtectData(&input, L"Deskpal trusted phones", &entropy, nullptr, nullptr, CRYPTPROTECT_UI_FORBIDDEN, &output))
        return false;
    std::ofstream out(StorePath(), std::ios::binary | std::ios::trunc);
    out.write(reinterpret_cast<const char*>(output.pbData), output.cbData);
    LocalFree(output.pbData);
    return static_cast<bool>(out);
}

const TrustedPhone* TrustStore::Find(const std::string& fingerprintHex) const {
    for (const auto& p : phones_)
        if (p.fingerprintHex == fingerprintHex) return &p;
    return nullptr;
}

const TrustedPhone* TrustStore::FindByPrefix(const std::string& prefix) const {
    if (prefix.size() < 8) return nullptr;
    for (const auto& p : phones_)
        if (p.fingerprintHex.compare(0, prefix.size(), prefix) == 0) return &p;
    return nullptr;
}

const TrustedPhone* TrustStore::FindByHost(const std::string& host) const {
    for (const auto& p : phones_)
        if (p.lastHost == host) return &p;
    return nullptr;
}

const TrustedPhone* TrustStore::RememberConnection(const std::string& fingerprintHex, const std::string& host) {
    for (auto& p : phones_) {
        if (p.fingerprintHex == fingerprintHex) {
            p.lastHost = host;
            return &p;
        }
    }
    return nullptr;
}

void TrustStore::Put(const TrustedPhone& phone) {
    for (auto& p : phones_) {
        if (p.fingerprintHex == phone.fingerprintHex) {
            p = phone;
            return;
        }
    }
    phones_.push_back(phone);
}

bool TrustStore::Remove(const std::string& fingerprintPrefix) {
    const size_t before = phones_.size();
    std::erase_if(phones_, [&](const TrustedPhone& p) {
        return !fingerprintPrefix.empty() && p.fingerprintHex.compare(0, fingerprintPrefix.size(), fingerprintPrefix) == 0;
    });
    return phones_.size() != before;
}

}  // namespace deskpal::security
