#include "audio/OpusDecoder.h"
#include <mferror.h>
#include <mfidl.h>
#include <algorithm>
#include <cstring>

namespace deskpal {
OpusDecoder::~OpusDecoder() {
    if (decoder_) decoder_->ProcessMessage(MFT_MESSAGE_NOTIFY_END_STREAMING, 0);
    decoder_.Reset();
    if (started_) MFShutdown();
}

bool OpusDecoder::Init(const std::vector<uint8_t>& head, std::string& error) {
    if (head.size() != 19 || std::memcmp(head.data(), "OpusHead", 8) != 0 || head[8] != 1 || head[9] != 2 || head[18] != 0) {
        error = "Konfigurasi Opus stereo tidak valid"; return false;
    }
    HRESULT hr = MFStartup(MF_VERSION, MFSTARTUP_LITE);
    if (FAILED(hr)) { error = "MFStartup audio " + HrToString(hr); return false; }
    started_ = true;
    MFT_REGISTER_TYPE_INFO input{MFMediaType_Audio, MFAudioFormat_Opus};
    IMFActivate** candidates = nullptr;
    UINT32 count = 0;
    hr = MFTEnumEx(MFT_CATEGORY_AUDIO_DECODER, MFT_ENUM_FLAG_SYNCMFT | MFT_ENUM_FLAG_SORTANDFILTER,
                  &input, nullptr, &candidates, &count);
    for (UINT32 i = 0; i < count; ++i) {
        if (!decoder_) candidates[i]->ActivateObject(IID_PPV_ARGS(&decoder_));
        candidates[i]->Release();
    }
    CoTaskMemFree(candidates);
    if (!decoder_) { error = "Decoder Opus Media Foundation tidak tersedia " + HrToString(hr); return false; }
    ComPtr<IMFMediaType> type;
    MFCreateMediaType(&type);
    type->SetGUID(MF_MT_MAJOR_TYPE, MFMediaType_Audio);
    type->SetGUID(MF_MT_SUBTYPE, MFAudioFormat_Opus);
    type->SetUINT32(MF_MT_AUDIO_NUM_CHANNELS, 2);
    type->SetUINT32(MF_MT_AUDIO_SAMPLES_PER_SECOND, 48000);
    type->SetBlob(MF_MT_USER_DATA, head.data(), static_cast<UINT32>(head.size()));
    hr = decoder_->SetInputType(0, type.Get(), 0);
    if (FAILED(hr)) { error = "SetInputType Opus " + HrToString(hr); return false; }
    if (!OutputType(error)) return false;
    decoder_->ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0);
    decoder_->ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0);
    return true;
}

bool OpusDecoder::OutputType(std::string& error) {
    for (DWORD index = 0;; ++index) {
        ComPtr<IMFMediaType> type;
        if (FAILED(decoder_->GetOutputAvailableType(0, index, &type))) break;
        GUID subtype{};
        UINT32 rate = 0, channels = 0, bits = 0;
        type->GetGUID(MF_MT_SUBTYPE, &subtype);
        type->GetUINT32(MF_MT_AUDIO_SAMPLES_PER_SECOND, &rate);
        type->GetUINT32(MF_MT_AUDIO_NUM_CHANNELS, &channels);
        type->GetUINT32(MF_MT_AUDIO_BITS_PER_SAMPLE, &bits);
        const bool floating = subtype == MFAudioFormat_Float && bits == 32;
        if (rate == 48000 && channels == 2 && (floating || (subtype == MFAudioFormat_PCM && bits == 16)) &&
            SUCCEEDED(decoder_->SetOutputType(0, type.Get(), 0))) {
            floating_ = floating;
            MFT_OUTPUT_STREAM_INFO info{};
            decoder_->GetOutputStreamInfo(0, &info);
            outputSize_ = std::max<DWORD>(info.cbSize, 48000 * 2 * 4 * 120 / 1000);
            outputFlags_ = info.dwFlags;
            return true;
        }
    }
    error = "Decoder Opus tidak menyediakan PCM stereo 48 kHz";
    return false;
}

bool OpusDecoder::Decode(const std::vector<uint8_t>& packet, int64_t ptsUs, std::vector<float>& pcm, std::string& error) {
    if (packet.empty() || packet.size() > 65536) { error = "Paket Opus tidak valid"; return false; }
    ComPtr<IMFMediaBuffer> buffer;
    ComPtr<IMFSample> sample;
    HRESULT hr = MFCreateMemoryBuffer(static_cast<DWORD>(packet.size()), &buffer);
    if (FAILED(hr)) { error = "Alokasi paket Opus gagal"; return false; }
    BYTE* bytes = nullptr;
    buffer->Lock(&bytes, nullptr, nullptr);
    std::memcpy(bytes, packet.data(), packet.size());
    buffer->Unlock(); buffer->SetCurrentLength(static_cast<DWORD>(packet.size()));
    MFCreateSample(&sample); sample->AddBuffer(buffer.Get());
    sample->SetSampleTime(ptsUs * 10); sample->SetSampleDuration(200000);
    hr = decoder_->ProcessInput(0, sample.Get(), 0);
    if (hr == MF_E_NOTACCEPTING) {
        if (!Drain(pcm, error)) return false;
        hr = decoder_->ProcessInput(0, sample.Get(), 0);
    }
    if (FAILED(hr)) { error = "Decode Opus " + HrToString(hr); return false; }
    return Drain(pcm, error);
}

bool OpusDecoder::Drain(std::vector<float>& pcm, std::string& error) {
    for (int loops = 0; loops < 16; ++loops) {
        ComPtr<IMFSample> owned;
        ComPtr<IMFMediaBuffer> allocated;
        MFT_OUTPUT_DATA_BUFFER output{};
        if (!(outputFlags_ & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES)) {
            MFCreateSample(&owned); MFCreateMemoryBuffer(outputSize_, &allocated);
            owned->AddBuffer(allocated.Get()); output.pSample = owned.Get();
        }
        DWORD flags = 0;
        const HRESULT hr = decoder_->ProcessOutput(0, 1, &output, &flags);
        if (output.pEvents) output.pEvents->Release();
        ComPtr<IMFSample> provided;
        if (output.pSample && output.pSample != owned.Get()) provided.Attach(output.pSample);
        if (hr == MF_E_TRANSFORM_NEED_MORE_INPUT) return true;
        if (hr == MF_E_TRANSFORM_STREAM_CHANGE) { if (!OutputType(error)) return false; continue; }
        if (FAILED(hr) || !output.pSample) { error = "Output Opus " + HrToString(hr); return false; }
        ComPtr<IMFMediaBuffer> buffer;
        if (FAILED(output.pSample->ConvertToContiguousBuffer(&buffer))) { error = "Buffer PCM gagal"; return false; }
        BYTE* bytes = nullptr; DWORD length = 0;
        buffer->Lock(&bytes, nullptr, &length);
        const size_t stride = floating_ ? sizeof(float) : sizeof(int16_t);
        if (length % (2 * stride) != 0 || pcm.size() + length / stride > 48000 * 2) {
            buffer->Unlock(); error = "Output PCM terlalu besar/tidak sejajar"; return false;
        }
        const size_t offset = pcm.size(), count = length / stride;
        pcm.resize(offset + count);
        if (floating_) std::memcpy(pcm.data() + offset, bytes, length);
        else {
            for (size_t i = 0; i < count; ++i) {
                int16_t value; std::memcpy(&value, bytes + i * sizeof(value), sizeof(value));
                pcm[offset + i] = value / 32768.0f;
            }
        }
        buffer->Unlock();
    }
    error = "Output Opus tidak berhenti"; return false;
}
}
