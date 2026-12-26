#pragma once

#include "link/LinkClient.h"
#include "video/Frame.h"

#include <mfapi.h>
#include <mftransform.h>

#include <functional>
#include <string>
#include <vector>

namespace deskpal {

// Hardware H.264 decoding with Media Foundation's built-in decoder MFT (DXVA via D3D11),
// low-latency mode, Annex-B input as sent by Deskpal Link. Not thread-safe: one thread feeds it.
class H264Decoder {
public:
    ~H264Decoder();
    bool Init(ID3D11Device* device, std::string& error);

    // Feeds one packet (config or frame); calls [onFrame] for each picture the decoder emits.
    bool Decode(const VideoPacket& packet, const std::function<void(DecodedFrame&&)>& onFrame);

    const std::string& description() const { return description_; }

private:
    bool SetOutputType();
    bool Drain(const VideoPacket& packet, const std::function<void(DecodedFrame&&)>& onFrame);

    ComPtr<IMFTransform> mft_;
    ComPtr<IMFDXGIDeviceManager> deviceManager_;
    UINT resetToken_ = 0;
    bool mfStarted_ = false;
    bool providesSamples_ = true;
    UINT width_ = 0, height_ = 0;
    std::vector<uint8_t> config_;  // SPS/PPS, prepended to the next keyframe
    std::string description_;
};

}  // namespace deskpal
