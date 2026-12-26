#pragma once

// Small wrappers over Windows CNG (bcrypt) used by Deskpal Link security (ADR-009).

#include <cstdint>
#include <string>
#include <vector>

namespace deskpal::security {

using Bytes = std::vector<uint8_t>;

// SHA-256 over the concatenation of all parts.
Bytes Sha256(std::initializer_list<const Bytes*> parts);
inline Bytes Sha256(const Bytes& data) { return Sha256({&data}); }

// Cryptographically secure random bytes (system RNG).
Bytes RandomBytes(size_t n);

std::string ToHex(const Bytes& bytes);
Bytes FromHex(const std::string& hex);

// "ab12 cd34 ef56 7890": the first [groups] groups of four, for showing to people.
std::string GroupedHex(const std::string& hex, int groups = 4);

// Pairing code (PROTOCOL.md "Pairing", ADR-009 decision 3).
Bytes PairingCommitment(const Bytes& hostFp, const Bytes& clientFp, const Bytes& hostNonce);
std::string PairingCode(const Bytes& hostFp, const Bytes& clientFp, const Bytes& hostNonce, const Bytes& clientNonce);

}  // namespace deskpal::security
