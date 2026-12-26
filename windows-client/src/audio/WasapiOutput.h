#pragma once
#include "util/Common.h"
#include <audioclient.h>
#include <functional>
#include <vector>

namespace deskpal {
class WasapiOutput {
public:
    ~WasapiOutput();
    bool Init(std::string& error);
    bool Write(const std::vector<float>& stereo, const std::function<bool()>& cancelled, std::string& error);
    void Discard();
    uint32_t QueuedFrames() const;
private:
    ComPtr<IAudioClient> client_;
    ComPtr<IAudioRenderClient> render_;
    HANDLE ready_ = nullptr;
    UINT32 bufferFrames_ = 0;
    bool playing_ = false;
};
}
