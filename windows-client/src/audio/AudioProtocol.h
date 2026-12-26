#pragma once
#include "link/Protocol.h"

namespace deskpal {
struct AudioHeader {
    uint8_t kind = 0;
    uint32_t length = 0;
    int64_t ptsUs = 0;
};
inline bool ParseAudioHeader(const uint8_t* bytes, size_t size, AudioHeader& header) {
    if (size != 16) return false;
    link::Reader r(bytes, size);
    header.kind = r.U8();
    const auto flags = r.U8();
    const auto reserved = r.U16();
    header.length = r.U32();
    header.ptsUs = static_cast<int64_t>(r.U64());
    return r.ok() && header.kind >= 1 && header.kind <= 3 && flags == 0 && reserved == 0 &&
        header.length > 0 && header.length <= 65536 && header.ptsUs >= 0;
}
inline bool ParseAudioConfig(const std::vector<uint8_t>& bytes, std::vector<uint8_t>& head) {
    if (bytes.size() != 29) return false;
    link::Reader r(bytes.data(), bytes.size());
    const auto rate = r.U32(); const auto channels = r.U16(); const auto frames = r.U16();
    const auto length = r.U16();
    if (!r.ok() || rate != 48000 || channels != 2 || frames != 960 || length != 19) return false;
    head = r.Bytes(length);
    return r.ok();
}
}
