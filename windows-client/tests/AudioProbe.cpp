#include <windows.h>
#include <mfapi.h>
#include <mftransform.h>
#include <mfidl.h>
#include <mmdeviceapi.h>
#include <wrl/client.h>
#include <cstdio>
#include <cwchar>
#include "audio/OpusDecoder.h"
#include "audio/AudioProtocol.h"
#include "audio/WasapiOutput.h"
#include <chrono>
#include <cmath>
#include <cstring>

int main() {
    CoInitializeEx(nullptr, COINIT_MULTITHREADED);
    const HRESULT started = MFStartup(MF_VERSION);
    if (FAILED(started)) { std::printf("MFStartup: 0x%08lX\n", started); return 1; }
    MFT_REGISTER_TYPE_INFO input{MFMediaType_Audio, MFAudioFormat_Opus};
    IMFActivate** decoders = nullptr;
    UINT32 count = 0;
    const HRESULT hr = MFTEnumEx(MFT_CATEGORY_AUDIO_DECODER, MFT_ENUM_FLAG_SYNCMFT | MFT_ENUM_FLAG_SORTANDFILTER,
                                 &input, nullptr, &decoders, &count);
    std::printf("Opus decoder enumeration: 0x%08lX, count=%u\n", hr, count);
    for (UINT32 i = 0; i < count; ++i) {
        wchar_t* name = nullptr; UINT32 size = 0;
        decoders[i]->GetAllocatedString(MFT_FRIENDLY_NAME_Attribute, &name, &size);
        std::wprintf(L"  %ls\n", name ? name : L"unnamed");
        CoTaskMemFree(name);
        decoders[i]->Release();
    }
    CoTaskMemFree(decoders);
    {
        deskpal::link::Writer valid;
        valid.U8(2).U8(0).U16(0).U32(3).U64(123456);
        deskpal::AudioHeader header;
        if (!deskpal::ParseAudioHeader(valid.bytes().data(), valid.bytes().size(), header) || header.length != 3 || header.ptsUs != 123456) return 6;
        for (auto offset : {0, 1, 2, 4}) {
            auto invalid = valid.bytes(); invalid[offset] = 255;
            if (offset == 4) { invalid[5] = 255; invalid[6] = 255; invalid[7] = 255; }
            if (deskpal::ParseAudioHeader(invalid.data(), invalid.size(), header)) return 7;
        }
        std::vector<uint8_t> head{'O','p','u','s','H','e','a','d',1,2,0,0,0x80,0xbb,0,0,0,0,0};
        deskpal::link::Writer config;
        config.U32(48000).U16(2).U16(960).U16(19).Bytes(head);
        std::vector<uint8_t> extracted;
        if (!deskpal::ParseAudioConfig(config.bytes(), extracted) || extracted != head) return 8;
        auto invalid = config.bytes(); invalid[4] = 1;
        if (deskpal::ParseAudioConfig(invalid, extracted)) return 9;
        deskpal::OpusDecoder invalidDecoder;
        std::string error;
        head[9] = 1;
        if (invalidDecoder.Init(head, error)) return 10;
    }
    {
        deskpal::OpusDecoder decoder;
        std::vector<uint8_t> head{'O','p','u','s','H','e','a','d',1,2,0,0,0x80,0xbb,0,0,0,0,0};
        std::string error;
        if (!decoder.Init(head, error)) { std::printf("Decoder init failed: %s\n", error.c_str()); return 3; }
        size_t samples = 0;
        for (int i = 0; i < 10; ++i) {
            std::vector<float> pcm;
            if (!decoder.Decode({0xf8,0xff,0xfe}, i * 20000LL, pcm, error)) {
                std::printf("Decode failed: %s\n", error.c_str()); return 4;
            }
            samples += pcm.size();
            for (float sample : pcm) if (!std::isfinite(sample) || std::abs(sample) > 0.001f) return 11;
        }
        std::printf("Opus silence: %zu interleaved float samples\n", samples);
        if (samples == 0) return 5;
    }
    Microsoft::WRL::ComPtr<IMMDeviceEnumerator> enumerator;
    Microsoft::WRL::ComPtr<IMMDevice> device;
    HRESULT endpoint = CoCreateInstance(__uuidof(MMDeviceEnumerator), nullptr, CLSCTX_ALL, IID_PPV_ARGS(&enumerator));
    if (SUCCEEDED(endpoint)) endpoint = enumerator->GetDefaultAudioEndpoint(eRender, eConsole, &device);
    std::printf("Default playback endpoint: 0x%08lX\n", endpoint);
    {
        deskpal::WasapiOutput output;
        std::string error;
        if (!output.Init(error)) { std::printf("WASAPI init failed: %s\n", error.c_str()); return 12; }
        const auto start = std::chrono::steady_clock::now();
        for (int i = 0; i < 50; ++i) {
            // Only zero-valued samples: validates rendering without playing a tone or personal media.
            if (!output.Write(std::vector<float>(1920, 0.0f), [] { return false; }, error)) {
                std::printf("WASAPI write failed: %s\n", error.c_str()); return 13;
            }
        }
        std::printf("WASAPI: 48000 stereo frames of silence queued in %.3f s; remaining %u frames\n",
            std::chrono::duration<double>(std::chrono::steady_clock::now() - start).count(), output.QueuedFrames());
        output.Discard();
        if (output.QueuedFrames() != 0) return 14;
    }
    device.Reset(); enumerator.Reset(); MFShutdown(); CoUninitialize();
    return SUCCEEDED(hr) && count > 0 ? 0 : 2;
}
