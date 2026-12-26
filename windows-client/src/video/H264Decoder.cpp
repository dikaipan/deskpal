#include "video/H264Decoder.h"

#include "link/Protocol.h"

#include <mferror.h>
#include <wmcodecdsp.h>

namespace deskpal {

H264Decoder::~H264Decoder() {
    if (mft_) {
        mft_->ProcessMessage(MFT_MESSAGE_NOTIFY_END_STREAMING, 0);
        mft_.Reset();
    }
    deviceManager_.Reset();
    if (mfStarted_) MFShutdown();
}

bool H264Decoder::Init(ID3D11Device* device, std::string& error) {
    HRESULT hr = MFStartup(MF_VERSION, MFSTARTUP_LITE);
    if (FAILED(hr)) {
        error = "MFStartup failed " + HrToString(hr);
        return false;
    }
    mfStarted_ = true;

    hr = CoCreateInstance(CLSID_CMSH264DecoderMFT, nullptr, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&mft_));
    if (FAILED(hr)) {
        error = "H.264 decoder MFT not available " + HrToString(hr);
        return false;
    }

    ComPtr<IMFAttributes> attributes;
    mft_->GetAttributes(&attributes);
    UINT32 d3d11Aware = 0;
    if (attributes) {
        attributes->GetUINT32(MF_SA_D3D11_AWARE, &d3d11Aware);
        // Emit each picture as soon as it is decoded (no reorder delay; the host sends no B-frames).
        attributes->SetUINT32(MF_LOW_LATENCY, TRUE);
    }

    bool hardware = false;
    if (d3d11Aware) {
        hr = MFCreateDXGIDeviceManager(&resetToken_, &deviceManager_);
        if (SUCCEEDED(hr)) hr = deviceManager_->ResetDevice(device, resetToken_);
        if (SUCCEEDED(hr))
            hr = mft_->ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, reinterpret_cast<ULONG_PTR>(deviceManager_.Get()));
        hardware = SUCCEEDED(hr);
        if (!hardware) DESKPAL_LOG("DXVA not available (%s), falling back to software decoding", HrToString(hr).c_str());
    }
    if (!hardware) {
        // The renderer needs D3D11 textures; software output would need an upload path that M3 does not have.
        error = "hardware (DXVA) H.264 decoding not available on this PC";
        return false;
    }

    ComPtr<IMFMediaType> in;
    MFCreateMediaType(&in);
    in->SetGUID(MF_MT_MAJOR_TYPE, MFMediaType_Video);
    in->SetGUID(MF_MT_SUBTYPE, MFVideoFormat_H264);
    in->SetUINT32(MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive);
    hr = mft_->SetInputType(0, in.Get(), 0);
    if (FAILED(hr)) {
        error = "SetInputType(H264) failed " + HrToString(hr);
        return false;
    }
    if (!SetOutputType()) {
        error = "no NV12 output type";
        return false;
    }

    MFT_OUTPUT_STREAM_INFO info{};
    mft_->GetOutputStreamInfo(0, &info);
    providesSamples_ = (info.dwFlags & (MFT_OUTPUT_STREAM_PROVIDES_SAMPLES | MFT_OUTPUT_STREAM_CAN_PROVIDE_SAMPLES)) != 0;
    if (!providesSamples_) {
        error = "decoder does not provide D3D11 output samples";
        return false;
    }

    mft_->ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0);
    mft_->ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0);
    description_ = "Media Foundation H.264 MFT, DXVA (D3D11), low latency";
    return true;
}

bool H264Decoder::SetOutputType() {
    for (DWORD i = 0;; ++i) {
        ComPtr<IMFMediaType> type;
        if (FAILED(mft_->GetOutputAvailableType(0, i, &type))) return false;
        GUID subtype{};
        type->GetGUID(MF_MT_SUBTYPE, &subtype);
        if (subtype == MFVideoFormat_NV12) {
            if (FAILED(mft_->SetOutputType(0, type.Get(), 0))) return false;
            UINT32 w = 0, h = 0;
            MFGetAttributeSize(type.Get(), MF_MT_FRAME_SIZE, &w, &h);
            // Prefer the visible area when the stream signals cropping (1080 inside a 1088 surface).
            MFVideoArea area{};
            if (SUCCEEDED(type->GetBlob(MF_MT_MINIMUM_DISPLAY_APERTURE, reinterpret_cast<UINT8*>(&area), sizeof(area),
                                        nullptr))) {
                w = static_cast<UINT32>(area.Area.cx);
                h = static_cast<UINT32>(area.Area.cy);
            }
            width_ = w;
            height_ = h;
            return true;
        }
    }
}

bool H264Decoder::Decode(const VideoPacket& packet, const std::function<void(DecodedFrame&&)>& onFrame) {
    if (packet.kind == link::kKindConfig) {
        config_ = packet.data;
        return true;
    }
    // Decoder input: [SPS/PPS] + frame for keyframes, so a fresh keyframe is always decodable.
    const bool prependConfig = packet.keyframe && !config_.empty();
    const DWORD size = static_cast<DWORD>(packet.data.size() + (prependConfig ? config_.size() : 0));

    ComPtr<IMFMediaBuffer> buffer;
    if (FAILED(MFCreateMemoryBuffer(size, &buffer))) return false;
    BYTE* dst = nullptr;
    buffer->Lock(&dst, nullptr, nullptr);
    if (prependConfig) {
        memcpy(dst, config_.data(), config_.size());
        dst += config_.size();
    }
    memcpy(dst, packet.data.data(), packet.data.size());
    buffer->Unlock();
    buffer->SetCurrentLength(size);

    ComPtr<IMFSample> sample;
    MFCreateSample(&sample);
    sample->AddBuffer(buffer.Get());
    sample->SetSampleTime(packet.ptsUs * 10);  // 100 ns units
    if (packet.keyframe) sample->SetUINT32(MFSampleExtension_CleanPoint, TRUE);

    HRESULT hr = mft_->ProcessInput(0, sample.Get(), 0);
    if (hr == MF_E_NOTACCEPTING) {
        // Output pending: drain first, then retry once.
        if (!Drain(packet, onFrame)) return false;
        hr = mft_->ProcessInput(0, sample.Get(), 0);
    }
    if (FAILED(hr)) {
        DESKPAL_LOG("ProcessInput failed %s", HrToString(hr).c_str());
        return false;
    }
    return Drain(packet, onFrame);
}

bool H264Decoder::Drain(const VideoPacket& packet, const std::function<void(DecodedFrame&&)>& onFrame) {
    for (;;) {
        MFT_OUTPUT_DATA_BUFFER out{};
        DWORD status = 0;
        HRESULT hr = mft_->ProcessOutput(0, 1, &out, &status);
        if (out.pEvents) out.pEvents->Release();
        if (hr == MF_E_TRANSFORM_NEED_MORE_INPUT) return true;
        if (hr == MF_E_TRANSFORM_STREAM_CHANGE) {
            if (out.pSample) out.pSample->Release();
            if (!SetOutputType()) return false;
            continue;
        }
        if (FAILED(hr)) {
            if (out.pSample) out.pSample->Release();
            DESKPAL_LOG("ProcessOutput failed %s", HrToString(hr).c_str());
            return false;
        }
        ComPtr<IMFSample> decoded;
        decoded.Attach(out.pSample);
        if (!decoded) continue;

        ComPtr<IMFMediaBuffer> mb;
        ComPtr<IMFDXGIBuffer> dxgiBuffer;
        DecodedFrame frame;
        if (FAILED(decoded->GetBufferByIndex(0, &mb)) || FAILED(mb.As(&dxgiBuffer)) ||
            FAILED(dxgiBuffer->GetResource(IID_PPV_ARGS(&frame.texture)))) {
            DESKPAL_LOG("decoded sample is not a D3D11 texture");
            continue;
        }
        dxgiBuffer->GetSubresourceIndex(&frame.subresource);
        LONGLONG time = 0;
        decoded->GetSampleTime(&time);
        frame.sample = decoded;
        frame.width = width_;
        frame.height = height_;
        frame.ptsUs = time / 10;
        frame.receivedUs = packet.receivedUs;
        frame.decodedUs = NowUs();
        onFrame(std::move(frame));
    }
}

}  // namespace deskpal
