#include "audio/AudioClient.h"
#include "audio/AudioProtocol.h"
#include "audio/OpusDecoder.h"
#include "audio/WasapiOutput.h"
#include "security/Crypto.h"
#include <stdexcept>
#include <utility>

namespace deskpal {
void AudioClient::Start(const std::string& host, PCCERT_CONTEXT certificate, const std::string& fingerprint,
                        uint32_t sessionId, std::function<std::optional<int64_t>()> clockOffset) {
    Stop();
    stop_ = false;
    Status("Audio: menghubungkan");
    worker_ = std::thread([this, host, certificate, fingerprint, sessionId, clockOffset] {
        const HRESULT initialized = CoInitializeEx(nullptr, COINIT_MULTITHREADED);
        if (FAILED(initialized)) { Status("Audio: inisialisasi COM gagal"); return; }
        Run(host, certificate, fingerprint, sessionId, clockOffset);
        CoUninitialize();
    });
}

void AudioClient::Stop() {
    stop_ = true;
    { std::lock_guard lock(mutex_); if (stream_) stream_->Shutdown(); }
    if (worker_.joinable()) worker_.join();
    Status("Audio nonaktif");
}

void AudioClient::Status(std::string value) {
    std::lock_guard lock(mutex_);
    if (status_ != value) { status_ = std::move(value); changed_ = true; }
}
std::string AudioClient::Status() { std::lock_guard lock(mutex_); return status_; }
bool AudioClient::Changed() { std::lock_guard lock(mutex_); return std::exchange(changed_, false); }

void AudioClient::Run(const std::string& host, PCCERT_CONTEXT certificate, const std::string& fingerprint,
                      uint32_t sessionId, const std::function<std::optional<int64_t>()>& clockOffset) {
    TlsStream connection;
    try {
        std::string error;
        const bool connected = certificate ? connection.ConnectTls(host, link::kPortAudio, certificate, error, 5000)
                                           : connection.ConnectPlain(host, link::kPortAudio, error, 5000);
        if (!connected) throw std::runtime_error(error);
        if (certificate && security::ToHex(security::Sha256(connection.peerCertificate())) != fingerprint)
            throw std::runtime_error("Sertifikat HP pada koneksi audio berbeda; ditolak");
        { std::lock_guard lock(mutex_); if (stop_) return; stream_ = &connection; }
        link::Writer attach;
        attach.U32(link::kMagic).U32(sessionId).U8(link::kStreamAudio);
        if (!connection.SendAll(attach.bytes().data(), attach.bytes().size())) throw std::runtime_error("Audio ATTACH gagal");
        OpusDecoder decoder;
        WasapiOutput output;
        bool configured = false;
        while (!stop_) {
            uint8_t bytes[16];
            if (!connection.RecvAll(bytes, sizeof(bytes))) throw std::runtime_error("Koneksi audio ditutup");
            AudioHeader header;
            if (!ParseAudioHeader(bytes, sizeof(bytes), header)) throw std::runtime_error("Header audio tidak valid");
            std::vector<uint8_t> payload(header.length);
            if (!connection.RecvAll(payload.data(), payload.size())) throw std::runtime_error("Paket audio terpotong");
            if (header.kind == 3) throw std::runtime_error(std::string(payload.begin(), payload.end()));
            if (header.kind == 1) {
                std::vector<uint8_t> head;
                if (configured || !ParseAudioConfig(payload, head)) throw std::runtime_error("Konfigurasi audio tidak valid");
                if (!decoder.Init(head, error) || !output.Init(error)) throw std::runtime_error(error);
                configured = true;
                Status("Audio laptop aktif");
                continue;
            }
            if (!configured) throw std::runtime_error("Audio diterima sebelum konfigurasi");
            std::vector<float> pcm;
            if (!decoder.Decode(payload, header.ptsUs, pcm, error)) throw std::runtime_error(error);
            if (const auto offset = clockOffset()) {
                const int64_t age = NowUs() - (header.ptsUs - *offset);
                if (age + output.QueuedFrames() * 1'000'000LL / 48000 > 120000) output.Discard();
                if (age > 100000) { Status("Audio: membuang paket terlambat"); continue; }
            }
            if (!output.Write(pcm, [this] { return stop_.load(); }, error)) throw std::runtime_error(error);
            Status("Audio laptop aktif");
        }
    } catch (const std::exception& e) {
        if (!stop_) {
            const std::string detail = e.what();
            Status(detail.starts_with("Audio tidak tersedia: ") ? detail : "Audio tidak tersedia: " + detail);
        }
    }
    { std::lock_guard lock(mutex_); stream_ = nullptr; }
}
}
