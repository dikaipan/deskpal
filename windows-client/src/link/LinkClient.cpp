#include "link/LinkClient.h"

#include "link/Protocol.h"
#include "security/Crypto.h"
#include "util/Common.h"

#include <algorithm>
#include <chrono>

namespace deskpal {

using namespace link;

namespace {

bool RecvControl(TlsStream& s, uint16_t& type, std::vector<uint8_t>& payload) {
    uint8_t header[8];
    if (!s.RecvAll(header, sizeof(header))) return false;
    Reader r(header, sizeof(header));
    type = r.U16();
    r.U16();  // flags
    uint32_t length = r.U32();
    if (length > kMaxControlPayload) return false;
    payload.resize(length);
    return length == 0 || s.RecvAll(payload.data(), length);
}

std::string HostErrorText(uint32_t code, const std::string& message) {
    switch (code) {
        case kErrorPairingRejected: return "Pairing ditolak di HP.";
        case kErrorPairingTimeout: return "Pairing dibatalkan: tidak ada jawaban di HP dalam 60 detik.";
        case kErrorPairingBusy: return "HP sedang melayani pairing laptop lain. Coba lagi sebentar.";
        case kErrorBusy: return "HP sedang dipakai laptop lain.";
        default: return "host refused (code " + std::to_string(code) + "): " + message;
    }
}

}  // namespace

bool LinkClient::Connect(TlsStream& stream, const std::string& host, uint16_t port, std::string& error) {
    if (!security_.clientCert) return stream.ConnectPlain(host, port, error, 5000);
    if (!stream.ConnectTls(host, port, security_.clientCert, error, 5000)) return false;
    const std::string fp = security::ToHex(security::Sha256(stream.peerCertificate()));
    if (hostFp_.empty()) {
        hostFp_ = fp;
    } else if (fp != hostFp_) {  // video must reach the same phone as control
        error = "the phone's certificate changed between connections";
        return false;
    }
    return true;
}

bool LinkClient::Start(const std::string& host, const std::string& clientName, const std::string& launch,
                       uint16_t fps, const LinkSecurity& security, std::string& error) {
    security_ = security;
    hostFp_.clear();
    if (!Connect(control_, host, kPortControl, error)) return false;
    bool trusted = !control_.secure();
    if (control_.secure() && security_.checkHost && !security_.checkHost(hostFp_, trusted, error)) return false;

    Writer hello;
    hello.U32(kMagic).U16(kVersion).U16(0).Str(clientName).Str(launch).U16(fps).U8((trusted ? 0 : kHelloFlagPair) | 2)
        .U32(security_.resumeSessionId);
    if (!SendControl(kHello, hello.bytes())) {
        error = "failed to send HELLO";
        return false;
    }

    uint16_t type = 0;
    std::vector<uint8_t> payload;
    if (!RecvControl(control_, type, payload)) {
        error = "connection closed during handshake";
        return false;
    }
    if (type == kPairingRequired) {
        if (security_.resumeSessionId) { error = "Resume ditolak: laptop perlu pairing ulang"; return false; }
        control_.SetTimeout(65000); // pairing waits for a human; normal reconnect is bounded to 5 s
        if (!Pair(payload, error)) return false;
        trusted = true;
        if (!RecvControl(control_, type, payload)) {
            error = "connection closed during handshake";
            return false;
        }
    }
    Reader r(payload.data(), payload.size());
    if (type == kError) {
        uint32_t code = r.U32();
        error = HostErrorText(code, r.Str());
        return false;
    }
    if (type == kWelcome && !trusted) {
        // We asked for pairing because we do not know this phone; it must not skip it.
        error = "the phone skipped pairing";
        return false;
    }
    if (type != kWelcome) {
        error = "unexpected reply type " + std::to_string(type);
        return false;
    }
    welcome_.sessionId = r.U32();
    welcome_.width = r.U16();
    welcome_.height = r.U16();
    welcome_.dpi = r.U16();
    welcome_.codec = r.U8();
    r.U8();   // reserved
    r.U64();  // host_time_us
    {
        Reader optional = r;  // fields added later; absent from older hosts
        const uint16_t chosenFps = optional.U16();
        if (optional.ok()) {
            welcome_.fps = chosenFps;
            const auto capabilities = optional.U32();
            if (optional.ok()) welcome_.capabilities = capabilities;
        }
    }
    if (!r.ok() || welcome_.codec != kCodecH264) {
        error = "bad WELCOME";
        return false;
    }
    if (security_.resumeSessionId && welcome_.sessionId != security_.resumeSessionId) {
        error = "HP tidak memulihkan sesi yang diminta"; return false;
    }
    control_.SetTimeout(5000);

    if (!Connect(video_, host, kPortVideo, error)) return false;
    video_.SetReceiveBuffer(4 * 1024 * 1024);
    Writer attach;
    attach.U32(kMagic).U32(welcome_.sessionId).U8(kStreamVideo);
    if (!video_.SendAll(attach.bytes().data(), attach.bytes().size())) {
        error = "failed to send ATTACH";
        return false;
    }
    video_.SetTimeout(0); // static desktops may not produce frames; heartbeat is on control

    running_ = true;
    lastPongUs_ = NowUs();
    controlThread_ = std::thread(&LinkClient::ControlLoop, this);
    videoThread_ = std::thread(&LinkClient::VideoLoop, this);
    pingThread_ = std::thread(&LinkClient::PingLoop, this);
    return true;
}

// Numeric comparison with a nonce commitment (PROTOCOL.md "Pairing", ADR-009).
bool LinkClient::Pair(const std::vector<uint8_t>& request, std::string& error) {
    if (!control_.secure()) {
        error = "pairing needs TLS";
        return false;
    }
    Reader r(request.data(), request.size());
    const std::string phoneName = r.Str();
    const std::vector<uint8_t> commitment = r.Bytes(32);
    if (!r.ok()) {
        error = "bad PAIRING_REQUIRED";
        return false;
    }
    DESKPAL_LOG("pairing with '%s'", phoneName.c_str());
    const auto clientNonce = security::RandomBytes(kPairNonceSize);
    if (!SendControl(kPairNonce, clientNonce)) {
        error = "connection lost during pairing";
        return false;
    }
    uint16_t type = 0;
    std::vector<uint8_t> payload;
    if (!RecvControl(control_, type, payload) || type != kPairReveal || payload.size() != kPairNonceSize) {
        error = "pairing failed (no PAIR_REVEAL)";
        return false;
    }
    const auto hostFp = security::FromHex(hostFp_);
    const auto clientFp = security::Sha256(std::vector<uint8_t>(
        security_.clientCert->pbCertEncoded, security_.clientCert->pbCertEncoded + security_.clientCert->cbCertEncoded));
    if (security::PairingCommitment(hostFp, clientFp, payload) != commitment) {
        // The phone's nonce does not match what it committed to: someone may be in the middle.
        error = "Pairing dibatalkan: pemeriksaan keamanan gagal (kemungkinan ada perangkat lain di tengah jaringan).";
        return false;
    }
    const std::string code = security::PairingCode(hostFp, clientFp, payload, clientNonce);
    const bool same = security_.confirmCode && security_.confirmCode(phoneName, code);
    if (!SendControl(kPairConfirm, {static_cast<uint8_t>(same ? 1 : 0)})) {
        // The phone may already have rejected and closed the connection.
        error = same ? "Pairing ditolak di HP atau waktunya habis." : "Pairing dibatalkan.";
        return false;
    }
    if (!same) {
        error = "Pairing dibatalkan: kode tidak sama.";
        return false;
    }
    if (!RecvControl(control_, type, payload)) {
        error = "Pairing ditolak di HP atau koneksi putus.";
        return false;
    }
    Reader result(payload.data(), payload.size());
    if (type == kError) {
        const uint32_t code32 = result.U32();
        error = HostErrorText(code32, result.Str());
        return false;
    }
    const uint8_t outcome = result.U8();
    if (type != kPairResult || !result.ok() || (outcome != kPairResultTrusted && outcome != kPairResultOnce)) {
        error = "pairing failed (bad PAIR_RESULT)";
        return false;
    }
    DESKPAL_LOG("pairing accepted on the phone (%s)", outcome == kPairResultTrusted ? "trusted" : "this time only");
    if (security_.onPaired) security_.onPaired(hostFp_, phoneName, outcome == kPairResultTrusted);
    return true;
}

void LinkClient::Stop() {
    running_ = false;
    control_.Shutdown();
    video_.Shutdown();
    for (auto* t : {&controlThread_, &videoThread_, &pingThread_}) {
        if (t->joinable()) t->join();
    }
    control_.Close();
    video_.Close();
}

bool LinkClient::SendControl(uint16_t type, const std::vector<uint8_t>& payload) {
    Writer header;
    header.U16(type).U16(0).U32(static_cast<uint32_t>(payload.size()));
    std::lock_guard lock(sendMutex_);
    return control_.SendAll(header.bytes().data(), header.bytes().size()) &&
           (payload.empty() || control_.SendAll(payload.data(), payload.size()));
}

void LinkClient::SendProbeClick(uint32_t probeId) {
    Writer w;
    w.U32(probeId).U64(static_cast<uint64_t>(NowUs()));
    SendControl(kProbeClick, w.bytes());
}

void LinkClient::SendRequestKeyframe() { SendControl(kRequestKeyframe, {}); }

void LinkClient::SendLaunchApp(const std::string& component, bool freeform) {
    Writer w;
    w.Str(component).U8(freeform ? 1 : 0);
    SendControl(kLaunchApp, w.bytes());
}

void LinkClient::SendShowDesktop(bool openStart) { SendControl(kShowDesktop, {static_cast<uint8_t>(openStart ? 1 : 0)}); }
void LinkClient::Goodbye() { if (welcome_.capabilities & kCapResume) SendControl(kGoodbye, {}); }

void LinkClient::SendMouse(uint8_t action, uint8_t button, uint16_t buttons, uint16_t x, uint16_t y, uint32_t meta,
                           float scrollH, float scrollV) {
    Writer w;
    w.U8(action).U8(button).U16(buttons).U16(x).U16(y).U32(meta).F32(scrollH).F32(scrollV);
    SendControl(kMouse, w.bytes());
}

void LinkClient::SendKey(uint8_t action, uint16_t repeat, uint32_t keyCode, uint32_t meta) {
    Writer w;
    w.U8(action).U8(0).U16(repeat).U32(keyCode).U32(meta);
    SendControl(kKey, w.bytes());
}

void LinkClient::SendText(const std::string& utf8) {
    if (utf8.empty() || utf8.size() > 60000) return;
    Writer w;
    w.Str(utf8);
    SendControl(kText, w.bytes());
}

void LinkClient::ControlLoop() {
    uint16_t type = 0;
    std::vector<uint8_t> payload;
    while (running_) {
        if (!RecvControl(control_, type, payload)) {
            Disconnected("control connection closed");
            return;
        }
        Reader r(payload.data(), payload.size());
        switch (type) {
            case kClipboardText: {
                auto text = r.Str();
                if (r.ok() && text.size() <= kMaxClipboard && onClipboardText) onClipboardText(text);
                break;
            }
            case kClipboardState: {
                const bool enabled = r.U8() != 0;
                auto message = r.Str();
                if (r.ok() && onClipboardState) onClipboardState(enabled, message);
                break;
            }
            case kPong: {
                uint32_t seq = r.U32();
                auto sent = static_cast<int64_t>(r.U64());
                auto host = static_cast<int64_t>(r.U64());
                if (r.ok()) OnPong(seq, sent, host);
                break;
            }
            case kProbeAck: {
                uint32_t id = r.U32();
                auto host = static_cast<int64_t>(r.U64());
                if (r.ok() && onProbeAck) onProbeAck(id, host);
                break;
            }
            case kStats: {
                HostStats s{r.U32(), r.U32(), r.U32()};
                if (r.ok() && onHostStats) onHostStats(s);
                break;
            }
            case kError: {
                uint32_t code = r.U32();
                DESKPAL_LOG("host error %u: %s", code, r.Str().c_str());
                break;
            }
            default:
                break;  // unknown types are skipped (forward compatibility)
        }
    }
}

bool LinkClient::EnableClipboard(bool enabled) {
    return SendControl(kClipboardEnable, {static_cast<uint8_t>(enabled ? 1 : 0)});
}

bool LinkClient::SendClipboard(const std::string& text) {
    if (text.size() > kMaxClipboard) return false;
    Writer w;
    w.Str(text);
    return SendControl(kClipboardText, w.bytes());
}

void LinkClient::VideoLoop() {
    uint8_t header[kVideoHeaderSize];
    while (running_) {
        if (!video_.RecvAll(header, sizeof(header))) {
            Disconnected("video connection closed");
            return;
        }
        Reader r(header, sizeof(header));
        VideoPacket packet;
        packet.kind = r.U8();
        packet.keyframe = (r.U8() & kFlagKeyframe) != 0;
        r.U16();
        uint32_t length = r.U32();
        packet.ptsUs = static_cast<int64_t>(r.U64());
        if (length > kMaxVideoPacket) {
            Disconnected("video packet too large");
            return;
        }
        packet.data.resize(length);
        if (length && !video_.RecvAll(packet.data.data(), length)) {
            Disconnected("video connection closed");
            return;
        }
        packet.receivedUs = NowUs();
        if (onVideoPacket) onVideoPacket(std::move(packet));
    }
}

void LinkClient::PingLoop() {
    using namespace std::chrono_literals;
    while (running_) {
        if (NowUs() - lastPongUs_.load() > 5'000'000) { Disconnected("heartbeat timeout"); return; }
        Writer w;
        w.U32(++pingSeq_).U64(static_cast<uint64_t>(NowUs()));
        if (!SendControl(kPing, w.bytes())) return;
        // Faster at start so the clock offset settles quickly.
        for (int i = 0; i < (pingSeq_ < 10 ? 1 : 5) && running_; ++i) std::this_thread::sleep_for(100ms);
    }
}

void LinkClient::OnPong(uint32_t /*seq*/, int64_t clientSentUs, int64_t hostUs) {
    const int64_t now = NowUs();
    lastPongUs_ = now;
    const int64_t rtt = now - clientSentUs;
    // NTP-style: the host stamped hostUs roughly halfway through the round trip.
    const int64_t offset = hostUs - (clientSentUs + now) / 2;
    std::lock_guard lock(pingMutex_);
    samples_.push_back({rtt, offset});
    if (samples_.size() > 20) samples_.erase(samples_.begin());
    // The sample with the smallest RTT has the least queueing asymmetry.
    const auto best = std::min_element(samples_.begin(), samples_.end(),
                                       [](const Sample& a, const Sample& b) { return a.rttUs < b.rttUs; });
    rttUs_ = best->rttUs;
    offsetUs_ = best->offsetUs;
}

void LinkClient::Disconnected(const std::string& reason) {
    if (!running_) return;
    if (disconnectedReported_.exchange(true)) return;
    if (onDisconnected) onDisconnected(reason);
}

}  // namespace deskpal
