#include "security/Crypto.h"

#include <windows.h>
#include <bcrypt.h>

#include <cstdio>
#include <stdexcept>

namespace deskpal::security {

Bytes Sha256(std::initializer_list<const Bytes*> parts) {
    BCRYPT_HASH_HANDLE hash = nullptr;
    Bytes out(32);
    if (BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &hash, nullptr, 0, nullptr, 0, 0) != 0)
        throw std::runtime_error("BCryptCreateHash failed");
    for (const Bytes* p : parts) {
        if (!p->empty()) BCryptHashData(hash, const_cast<PUCHAR>(p->data()), static_cast<ULONG>(p->size()), 0);
    }
    BCryptFinishHash(hash, out.data(), static_cast<ULONG>(out.size()), 0);
    BCryptDestroyHash(hash);
    return out;
}

Bytes RandomBytes(size_t n) {
    Bytes out(n);
    if (BCryptGenRandom(nullptr, out.data(), static_cast<ULONG>(n), BCRYPT_USE_SYSTEM_PREFERRED_RNG) != 0)
        throw std::runtime_error("BCryptGenRandom failed");
    return out;
}

std::string ToHex(const Bytes& bytes) {
    static const char digits[] = "0123456789abcdef";
    std::string s;
    s.reserve(bytes.size() * 2);
    for (uint8_t b : bytes) {
        s += digits[b >> 4];
        s += digits[b & 15];
    }
    return s;
}

Bytes FromHex(const std::string& hex) {
    Bytes out;
    for (size_t i = 0; i + 1 < hex.size(); i += 2) out.push_back(static_cast<uint8_t>(std::stoul(hex.substr(i, 2), nullptr, 16)));
    return out;
}

std::string GroupedHex(const std::string& hex, int groups) {
    std::string s;
    for (int g = 0; g < groups && static_cast<size_t>(g * 4) < hex.size(); ++g) {
        if (g) s += ' ';
        s += hex.substr(g * 4, 4);
    }
    return s;
}

namespace {
Bytes Label(const char* s) { return Bytes(s, s + std::char_traits<char>::length(s)); }
}  // namespace

Bytes PairingCommitment(const Bytes& hostFp, const Bytes& clientFp, const Bytes& hostNonce) {
    const Bytes label = Label("LLNK-commit");
    return Sha256({&label, &hostFp, &clientFp, &hostNonce});
}

std::string PairingCode(const Bytes& hostFp, const Bytes& clientFp, const Bytes& hostNonce, const Bytes& clientNonce) {
    const Bytes label = Label("LLNK-code");
    const Bytes h = Sha256({&label, &hostFp, &clientFp, &hostNonce, &clientNonce});
    const uint32_t v = (uint32_t{h[0]} << 24) | (uint32_t{h[1]} << 16) | (uint32_t{h[2]} << 8) | h[3];
    char buf[8];
    std::snprintf(buf, sizeof(buf), "%06u", v % 1000000);
    return buf;
}

}  // namespace deskpal::security
