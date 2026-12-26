#pragma once

#include "util/Common.h"

#include <d3d11.h>
#include <mfobjects.h>

namespace deskpal {

// A decoded picture living in a decoder-owned D3D11 texture (NV12, usually one slice of a
// texture array). Holding the IMFSample keeps the decoder from reusing the texture.
struct DecodedFrame {
    ComPtr<IMFSample> sample;
    ComPtr<ID3D11Texture2D> texture;
    UINT subresource = 0;
    UINT width = 0, height = 0;
    int64_t ptsUs = 0;        // host clock (capture time)
    int64_t receivedUs = 0;   // client clock, packet fully received
    int64_t decodedUs = 0;    // client clock, decoder returned the picture
};

}  // namespace deskpal
