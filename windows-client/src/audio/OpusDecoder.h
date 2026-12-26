#pragma once
#include "util/Common.h"
#include <mfapi.h>
#include <mftransform.h>
#include <vector>

namespace deskpal {
class OpusDecoder {
public:
    ~OpusDecoder();
    bool Init(const std::vector<uint8_t>& opusHead, std::string& error);
    bool Decode(const std::vector<uint8_t>& packet, int64_t ptsUs, std::vector<float>& pcm, std::string& error);
private:
    bool OutputType(std::string& error);
    bool Drain(std::vector<float>& pcm, std::string& error);
    ComPtr<IMFTransform> decoder_;
    bool started_ = false, floating_ = true;
    DWORD outputSize_ = 0, outputFlags_ = 0;
};
}
