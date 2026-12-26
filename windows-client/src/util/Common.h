#pragma once

#include <windows.h>
#include <wrl/client.h>

#include <cstdint>
#include <cstdio>
#include <string>

namespace deskpal {

using Microsoft::WRL::ComPtr;

// Product name: the single place it appears in client code (rename after trademark clearance).
inline constexpr wchar_t kProductName[] = L"Deskpal";
inline constexpr char kLinkName[] = "Deskpal Link";

// Monotonic client clock in microseconds (QueryPerformanceCounter). All client_time_us fields use it.
inline int64_t NowUs() {
    static const int64_t freq = [] {
        LARGE_INTEGER f;
        QueryPerformanceFrequency(&f);
        return f.QuadPart;
    }();
    LARGE_INTEGER c;
    QueryPerformanceCounter(&c);
    // Split to avoid overflow of c * 1e6 on long uptimes.
    return (c.QuadPart / freq) * 1000000 + (c.QuadPart % freq) * 1000000 / freq;
}

inline std::string HrToString(HRESULT hr) {
    char buf[32];
    snprintf(buf, sizeof(buf), "0x%08lX", static_cast<unsigned long>(hr));
    return buf;
}

#define DESKPAL_LOG(...)                 \
    do {                                \
        std::printf(__VA_ARGS__);       \
        std::printf("\n");              \
        std::fflush(stdout);            \
    } while (0)

}  // namespace deskpal
