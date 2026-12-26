#pragma once

#include "net/TlsStream.h"

#include <atomic>
#include <cstdint>
#include <functional>
#include <mutex>
#include <string>
#include <thread>
#include <vector>

namespace deskpal {

struct Welcome {
    uint32_t sessionId = 0;
    uint16_t width = 0, height = 0, dpi = 0;
    uint8_t codec = 0;
    uint16_t fps = 0;  // chosen by the phone; 0 = older host that does not say
    uint32_t capabilities = 0; // optional M7 extension
};

struct VideoPacket {
    uint8_t kind = 0;
    bool keyframe = false;
    int64_t ptsUs = 0;       // host clock
    int64_t receivedUs = 0;  // client clock, when the last byte arrived
    std::vector<uint8_t> data;
};

// How the connection is secured (ADR-009). Callbacks run on the thread that calls Start.
struct LinkSecurity {
    PCCERT_CONTEXT clientCert = nullptr;  // null = --insecure-dev: plain TCP, no pairing
    // After the TLS handshake on the control socket: may this phone be used (pin check)? Sets
    // [trusted] when this laptop already trusts it; otherwise pairing is requested even if the
    // phone still trusts this laptop, so that both sides always verify each other.
    std::function<bool(const std::string& hostFpHex, bool& trusted, std::string& error)> checkHost;
    // Pairing: show [code]; true when the person says the phone shows the same code.
    std::function<bool(const std::string& phoneName, const std::string& code)> confirmCode;
    // Pairing accepted on the phone; [trusted] = "Trust" (keep the pin), false = "Allow once".
    std::function<void(const std::string& hostFpHex, const std::string& phoneName, bool trusted)> onPaired;
    uint32_t resumeSessionId = 0;
};

struct HostStats {
    uint32_t framesEncoded = 0, bytesSent = 0, framesDropped = 0;
};

// Client side of Deskpal Link v1: TLS (or --insecure-dev plain TCP), pairing, then the control and
// video sockets with their reader threads, plus a periodic PING for RTT and clock offset.
// Security decisions (pinning, trust storage, asking the user) are made through LinkSecurity.
class LinkClient {
public:
    std::function<void(VideoPacket&&)> onVideoPacket;       // video thread
    std::function<void(uint32_t probeId, int64_t hostUs)> onProbeAck;  // control thread
    std::function<void(const HostStats&)> onHostStats;      // control thread
    std::function<void(const std::string& reason)> onDisconnected;  // any thread, once
    std::function<void(const std::string&)> onClipboardText;
    std::function<void(bool, const std::string&)> onClipboardState;

    ~LinkClient() { Stop(); }

    // Connects control, performs HELLO/WELCOME, attaches video, starts threads.
    // [fps]: frame rate to ask for (monitor refresh or user setting); the phone may pick less.
    bool Start(const std::string& host, const std::string& clientName, const std::string& launch, uint16_t fps,
               const LinkSecurity& security, std::string& error);
    void Stop();

    const Welcome& welcome() const { return welcome_; }
    bool secure() const { return control_.secure(); }
    const std::string& hostFingerprint() const { return hostFp_; }  // hex; empty without TLS

    void SendProbeClick(uint32_t probeId);
    void SendRequestKeyframe();
    void SendLaunchApp(const std::string& component, bool freeform);
    void SendShowDesktop(bool openStart);
    // Input (M4). Coordinates are in video pixels; buttons and meta use Android's bit values.
    void SendMouse(uint8_t action, uint8_t button, uint16_t buttons, uint16_t x, uint16_t y, uint32_t meta,
                   float scrollH, float scrollV);
    void SendKey(uint8_t action, uint16_t repeat, uint32_t keyCode, uint32_t meta);
    void SendText(const std::string& utf8);
    bool EnableClipboard(bool enabled);
    bool SendClipboard(const std::string& text);
    void Goodbye();

    // Smallest RTT among recent pings, in microseconds (0 = none yet).
    int64_t rttUs() const { return rttUs_.load(); }
    // host_time_us - client_time_us, from the ping with the smallest RTT; valid once rttUs() > 0.
    int64_t clockOffsetUs() const { return offsetUs_.load(); }

private:
    bool Connect(TlsStream& stream, const std::string& host, uint16_t port, std::string& error);
    bool Pair(const std::vector<uint8_t>& request, std::string& error);
    bool SendControl(uint16_t type, const std::vector<uint8_t>& payload);
    void ControlLoop();
    void VideoLoop();
    void PingLoop();
    void OnPong(uint32_t seq, int64_t clientUs, int64_t hostUs);
    void Disconnected(const std::string& reason);

    TlsStream control_, video_;
    LinkSecurity security_;
    std::string hostFp_;
    std::mutex sendMutex_;
    Welcome welcome_;
    std::thread controlThread_, videoThread_, pingThread_;
    std::atomic<bool> running_{false};
    std::atomic<bool> disconnectedReported_{false};

    uint32_t pingSeq_ = 0;  // ping thread only
    std::mutex pingMutex_;  // guards samples_
    struct Sample { int64_t rttUs, offsetUs; };
    std::vector<Sample> samples_;  // sliding window
    std::atomic<int64_t> rttUs_{0}, offsetUs_{0};
    std::atomic<int64_t> lastPongUs_{0};
};

}  // namespace deskpal
