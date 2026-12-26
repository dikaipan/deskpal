#pragma once
#include "net/TlsStream.h"
#include <atomic>
#include <functional>
#include <optional>
#include <thread>

namespace deskpal {
class AudioClient {
public:
    ~AudioClient() { Stop(); }
    void Start(const std::string& host, PCCERT_CONTEXT certificate, const std::string& fingerprint,
               uint32_t sessionId, std::function<std::optional<int64_t>()> clockOffset);
    void Stop();
    std::string Status();
    bool Changed();
private:
    void Run(const std::string& host, PCCERT_CONTEXT certificate, const std::string& fingerprint,
             uint32_t sessionId, const std::function<std::optional<int64_t>()>& clockOffset);
    void Status(std::string value);
    std::atomic<bool> stop_{true};
    std::mutex mutex_;
    TlsStream* stream_ = nullptr;
    std::thread worker_;
    std::string status_ = "Audio nonaktif";
    bool changed_ = false;
};
}
