#pragma once

// Deskpal Link wire constants and little-endian helpers (protocol/PROTOCOL.md, v1).

#include <cstdint>
#include <cstring>
#include <string>
#include <vector>

namespace deskpal::link {

inline constexpr uint32_t kMagic = 0x4B4E4C4C;  // "LLNK"
inline constexpr uint16_t kVersion = 1;
inline constexpr uint16_t kPortControl = 47800;
inline constexpr uint16_t kPortVideo = 47801;
inline constexpr uint16_t kPortAudio = 47802;
inline constexpr uint32_t kMaxControlPayload = 65536;
inline constexpr uint32_t kMaxVideoPacket = 16u * 1024 * 1024;

enum MessageType : uint16_t {
    kHello = 0x0001,
    kWelcome = 0x0002,
    kError = 0x0003,
    // Pairing (v1, ADR-009)
    kPairingRequired = 0x0004,
    kPairNonce = 0x0005,
    kPairReveal = 0x0006,
    kPairConfirm = 0x0007,
    kPairResult = 0x0008,
    kPing = 0x0010,
    kPong = 0x0011,
    kRequestKeyframe = 0x0020,
    kProbeClick = 0x0030,
    kProbeAck = 0x0031,
    kLaunchApp = 0x0040,
    kShowDesktop = 0x0042,
    kStats = 0x0041,
    kMouse = 0x0050,
    kKey = 0x0051,
    kText = 0x0052,
    kClipboardEnable = 0x0060,
    kClipboardText = 0x0061,
    kClipboardState = 0x0062,
    kGoodbye = 0x0070,
};

enum ErrorCode : uint32_t {
    kErrorVersion = 1,
    kErrorBusy = 2,
    kErrorSession = 3,
    kErrorPairingRejected = 4,
    kErrorPairingTimeout = 5,
    kErrorPairingBusy = 6,
};

inline constexpr uint8_t kHelloFlagPair = 1;  // HELLO flags: this laptop does not trust the phone yet
inline constexpr uint8_t kPairResultTrusted = 1;
inline constexpr uint8_t kPairResultOnce = 2;
inline constexpr size_t kPairNonceSize = 32;

inline constexpr uint8_t kCodecH264 = 1;
inline constexpr uint8_t kStreamVideo = 1;
inline constexpr uint8_t kStreamFile = 2;
inline constexpr uint8_t kStreamAudio = 3;
inline constexpr uint32_t kCapClipboard = 1, kCapFileDrop = 2;
inline constexpr uint32_t kCapAudio = 4;
inline constexpr uint32_t kCapResume = 8;
inline constexpr size_t kMaxClipboard = 60000, kFileChunk = 65536;
inline constexpr uint64_t kMaxFileSize = 2ULL * 1024 * 1024 * 1024;
inline constexpr size_t kVideoHeaderSize = 16;
inline constexpr uint8_t kKindConfig = 1;
inline constexpr uint8_t kKindFrame = 2;
inline constexpr uint8_t kFlagKeyframe = 1;

class Writer {
public:
    Writer& U8(uint8_t v) { bytes_.push_back(v); return *this; }
    Writer& U16(uint16_t v) { return Raw(&v, 2); }
    Writer& U32(uint32_t v) { return Raw(&v, 4); }
    Writer& U64(uint64_t v) { return Raw(&v, 8); }
    Writer& F32(float v) { return Raw(&v, 4); }
    Writer& Bytes(const std::vector<uint8_t>& b) { return Raw(b.data(), b.size()); }
    Writer& Str(const std::string& s) {
        U16(static_cast<uint16_t>(s.size()));
        return Raw(s.data(), s.size());
    }
    const std::vector<uint8_t>& bytes() const { return bytes_; }

private:
    // x64 Windows is little-endian, matching the wire format.
    Writer& Raw(const void* p, size_t n) {
        const auto* b = static_cast<const uint8_t*>(p);
        bytes_.insert(bytes_.end(), b, b + n);
        return *this;
    }
    std::vector<uint8_t> bytes_;
};

// Bounds-checked reader; after any overrun ok() is false and reads return 0.
class Reader {
public:
    Reader(const uint8_t* data, size_t size) : p_(data), end_(data + size) {}
    uint8_t U8() { uint8_t v = 0; Raw(&v, 1); return v; }
    uint16_t U16() { uint16_t v = 0; Raw(&v, 2); return v; }
    uint32_t U32() { uint32_t v = 0; Raw(&v, 4); return v; }
    uint64_t U64() { uint64_t v = 0; Raw(&v, 8); return v; }
    std::vector<uint8_t> Bytes(size_t n) {
        std::vector<uint8_t> out(n);
        Raw(out.data(), n);
        return ok_ ? out : std::vector<uint8_t>{};
    }
    size_t remaining() const { return static_cast<size_t>(end_ - p_); }
    std::string Str() {
        uint16_t n = U16();
        if (!ok_ || static_cast<size_t>(end_ - p_) < n) { ok_ = false; return {}; }
        std::string s(reinterpret_cast<const char*>(p_), n);
        p_ += n;
        return s;
    }
    bool ok() const { return ok_; }

private:
    void Raw(void* out, size_t n) {
        if (!ok_ || static_cast<size_t>(end_ - p_) < n) { ok_ = false; return; }
        std::memcpy(out, p_, n);
        p_ += n;
    }
    const uint8_t* p_;
    const uint8_t* end_;
    bool ok_ = true;
};

}  // namespace deskpal::link
