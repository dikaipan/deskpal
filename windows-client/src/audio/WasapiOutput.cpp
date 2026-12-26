#include "audio/WasapiOutput.h"
#include <mmdeviceapi.h>
#include <algorithm>
#include <chrono>
#include <cmath>
#include <cstring>

namespace deskpal {
WasapiOutput::~WasapiOutput() {
    if (client_) client_->Stop();
    render_.Reset(); client_.Reset();
    if (ready_) CloseHandle(ready_);
}

bool WasapiOutput::Init(std::string& error) {
    ComPtr<IMMDeviceEnumerator> enumerator;
    ComPtr<IMMDevice> endpoint;
    HRESULT hr = CoCreateInstance(__uuidof(MMDeviceEnumerator), nullptr, CLSCTX_ALL, IID_PPV_ARGS(&enumerator));
    if (SUCCEEDED(hr)) hr = enumerator->GetDefaultAudioEndpoint(eRender, eConsole, &endpoint);
    if (SUCCEEDED(hr)) hr = endpoint->Activate(__uuidof(IAudioClient), CLSCTX_ALL, nullptr, reinterpret_cast<void**>(client_.GetAddressOf()));
    WAVEFORMATEX format{};
    format.wFormatTag = WAVE_FORMAT_IEEE_FLOAT; format.nChannels = 2; format.nSamplesPerSec = 48000;
    format.wBitsPerSample = 32; format.nBlockAlign = 8; format.nAvgBytesPerSec = 48000 * 8;
    if (SUCCEEDED(hr)) hr = client_->Initialize(AUDCLNT_SHAREMODE_SHARED,
        AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY | AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
        600000, 0, &format, nullptr); // 60 ms maximum device queue; OS converts to endpoint format.
    if (SUCCEEDED(hr)) hr = client_->GetBufferSize(&bufferFrames_);
    if (SUCCEEDED(hr)) hr = client_->GetService(IID_PPV_ARGS(&render_));
    if (SUCCEEDED(hr)) {
        ready_ = CreateEventW(nullptr, FALSE, FALSE, nullptr);
        hr = ready_ ? client_->SetEventHandle(ready_) : HRESULT_FROM_WIN32(GetLastError());
    }
    if (FAILED(hr)) { error = "Speaker WASAPI tidak tersedia " + HrToString(hr); return false; }
    return true;
}

uint32_t WasapiOutput::QueuedFrames() const {
    UINT32 padding = 0;
    if (client_) client_->GetCurrentPadding(&padding);
    return padding;
}

void WasapiOutput::Discard() {
    if (client_) { client_->Stop(); client_->Reset(); }
    playing_ = false;
}

bool WasapiOutput::Write(const std::vector<float>& stereo, const std::function<bool()>& cancelled, std::string& error) {
    if (stereo.size() % 2 || stereo.size() > 48000 * 2 ||
        std::any_of(stereo.begin(), stereo.end(), [](float v) { return !std::isfinite(v); })) {
        error = "PCM audio tidak valid"; return false;
    }
    size_t frame = 0;
    const auto deadline = std::chrono::steady_clock::now() + std::chrono::milliseconds(200);
    while (frame < stereo.size() / 2 && !cancelled()) {
        UINT32 padding = 0;
        HRESULT hr = client_->GetCurrentPadding(&padding);
        if (FAILED(hr) || padding > bufferFrames_) { error = "Antrean speaker gagal " + HrToString(hr); return false; }
        const auto count = static_cast<UINT32>(std::min<size_t>(bufferFrames_ - padding, stereo.size() / 2 - frame));
        if (count == 0) {
            if (std::chrono::steady_clock::now() >= deadline) { error = "Speaker tidak mengosongkan antrean"; return false; }
            WaitForSingleObject(ready_, 20);
            continue;
        }
        BYTE* data = nullptr;
        hr = render_->GetBuffer(count, &data);
        if (FAILED(hr)) { error = "Buffer speaker gagal " + HrToString(hr); return false; }
        std::memcpy(data, stereo.data() + frame * 2, static_cast<size_t>(count) * 8);
        hr = render_->ReleaseBuffer(count, 0);
        if (FAILED(hr)) { error = "Kirim PCM gagal " + HrToString(hr); return false; }
        frame += count;
        if (!playing_) {
            hr = client_->Start();
            if (FAILED(hr)) { error = "Mulai speaker gagal " + HrToString(hr); return false; }
            playing_ = true;
        }
    }
    return true;
}
}
