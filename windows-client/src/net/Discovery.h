#pragma once

#include <cstdint>
#include <string>
#include <vector>

namespace deskpal {

// A phone advertising Deskpal Link on the local network (PLAN 5.6, ADR-009).
struct DiscoveredPhone {
    std::string instance;   // DNS-SD instance name
    std::string name;       // TXT "name"
    std::string host;       // IPv4 address (text)
    uint16_t port = 0;      // control port
    std::string id;         // TXT "id"
    std::string fpPrefix;   // TXT "fp": first hex digits of the certificate fingerprint
    int proto = -1;         // TXT "proto"
};

// Browses _deskpal._tcp.local with the Windows DNS-SD API (Windows 10 1903+) for [timeoutMs] and
// resolves every instance found. Empty on failure (error says why) or when nothing answered.
std::vector<DiscoveredPhone> DiscoverPhones(int timeoutMs, std::string& error);

}  // namespace deskpal
