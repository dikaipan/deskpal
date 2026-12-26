#include "link/LinkClient.h"
#include "link/Protocol.h"
#include <ws2tcpip.h>
#include <chrono>
#include <cstdio>
#include <exception>
#include <stdexcept>

using namespace deskpal;
using namespace deskpal::link;
void Check(bool ok, const char* message) { if (!ok) throw std::runtime_error(message); }
struct Handle {
    SOCKET value = INVALID_SOCKET;
    Handle() = default;
    Handle(const Handle&) = delete;
    Handle(Handle&& other) noexcept : value(other.value) { other.value = INVALID_SOCKET; }
    ~Handle() { if (value != INVALID_SOCKET) closesocket(value); }
};
void Read(SOCKET s, void* data, size_t count) {
    auto* p = static_cast<char*>(data);
    while (count) {
        const int n = recv(s, p, static_cast<int>(count), 0);
        Check(n > 0, "mock receive closed"); p += n; count -= n;
    }
}
void Write(SOCKET s, const std::vector<uint8_t>& data) {
    size_t offset = 0;
    while (offset < data.size()) {
        const int n = send(s, reinterpret_cast<const char*>(data.data() + offset), static_cast<int>(data.size() - offset), 0);
        Check(n > 0, "mock send closed"); offset += n;
    }
}
Handle Listen(uint16_t port) {
    Handle h;
    h.value = socket(AF_INET, SOCK_STREAM, IPPROTO_TCP);
    Check(h.value != INVALID_SOCKET, "socket creation failed");
    BOOL exclusive = TRUE;
    setsockopt(h.value, SOL_SOCKET, SO_EXCLUSIVEADDRUSE, reinterpret_cast<const char*>(&exclusive), sizeof(exclusive));
    sockaddr_in addr{}; addr.sin_family = AF_INET; addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK); addr.sin_port = htons(port);
    Check(bind(h.value, reinterpret_cast<sockaddr*>(&addr), sizeof(addr)) == 0, "test ports already in use");
    Check(listen(h.value, 1) == 0, "listen failed");
    return h;
}
uint16_t Message(SOCKET s, std::vector<uint8_t>& payload) {
    uint8_t header[8]; Read(s, header, 8);
    Reader r(header, 8); const auto type = r.U16(); r.U16(); const auto size = r.U32();
    Check(size <= 65536, "message oversized"); payload.resize(size);
    if (size) Read(s, payload.data(), size);
    return type;
}
void Message(SOCKET s, uint16_t type, const Writer& payload) {
    Writer header; header.U16(type).U16(0).U32(static_cast<uint32_t>(payload.bytes().size()));
    Write(s, header.bytes()); Write(s, payload.bytes());
}
void Scenario(const Handle& controlListener, const Handle& videoListener, uint32_t requested, uint32_t returned, bool heartbeat) {
    std::exception_ptr hostError;
    std::atomic<bool> goodbye{false};
    std::jthread host([&] {
        try {
            Handle control; control.value = accept(controlListener.value, nullptr, nullptr);
            Check(control.value != INVALID_SOCKET, "accept failed");
            DWORD timeout = 8000;
            setsockopt(control.value, SOL_SOCKET, SO_RCVTIMEO, reinterpret_cast<const char*>(&timeout), sizeof(timeout));
            std::vector<uint8_t> payload;
            Check(Message(control.value, payload) == kHello, "missing HELLO");
            Reader hello(payload.data(), payload.size());
            Check(hello.U32() == kMagic && hello.U16() == kVersion, "wrong magic/version");
            hello.U16(); hello.Str(); Check(hello.Str().empty(), "resume relaunched app"); hello.U16();
            Check((hello.U8() & 2) != 0 && hello.U32() == requested && hello.ok(), "resume extension missing");
            Writer welcome;
            welcome.U32(returned).U16(1920).U16(1080).U16(160).U8(kCodecH264).U8(0).U64(1).U16(60).U32(kCapResume);
            Message(control.value, kWelcome, welcome);
            if (requested && requested != returned) return;
            Handle video; video.value = accept(videoListener.value, nullptr, nullptr);
            Check(video.value != INVALID_SOCKET, "video accept failed");
            uint8_t attach[9]; Read(video.value, attach, 9); Reader a(attach, 9);
            Check(a.U32() == kMagic && a.U32() == returned && a.U8() == kStreamVideo, "video attached wrong session");
            if (heartbeat) { std::this_thread::sleep_for(std::chrono::milliseconds(6200)); return; }
            while (true) {
                const auto type = Message(control.value, payload);
                if (type == kGoodbye) { goodbye = true; return; }
                Check(type == kPing, "unexpected control type");
                Reader ping(payload.data(), payload.size());
                Writer pong; pong.U32(ping.U32()).U64(ping.U64()).U64(1);
                Message(control.value, kPong, pong);
            }
        } catch (...) { hostError = std::current_exception(); }
    });
    LinkClient link;
    LinkSecurity security; security.resumeSessionId = requested;
    std::atomic<bool> disconnected{false};
    link.onDisconnected = [&](const std::string&) { disconnected = true; };
    std::string error;
    const bool connected = link.Start("127.0.0.1", "mock laptop", "", 60, security, error);
    Check(connected == (!requested || requested == returned), "wrong resume acceptance");
    if (connected && heartbeat) {
        const auto until = std::chrono::steady_clock::now() + std::chrono::seconds(7);
        while (!disconnected && std::chrono::steady_clock::now() < until) std::this_thread::sleep_for(std::chrono::milliseconds(20));
        Check(disconnected, "heartbeat loss not detected");
    } else if (connected) link.Goodbye();
    if (connected && !heartbeat) {
        const auto until = std::chrono::steady_clock::now() + std::chrono::seconds(2);
        while (!goodbye && std::chrono::steady_clock::now() < until) std::this_thread::sleep_for(std::chrono::milliseconds(10));
        Check(goodbye, "explicit close did not send GOODBYE");
    }
    link.Stop(); host.join();
    if (hostError) std::rethrow_exception(hostError);
}
int main() {
    WinsockInit winsock;
    try {
        auto control = Listen(kPortControl);
        auto video = Listen(kPortVideo);
        Scenario(control, video, 0, 77, false);
        Scenario(control, video, 77, 77, false);
        Scenario(control, video, 77, 78, false);
        Scenario(control, video, 77, 77, true);
        std::puts("M9 client checks passed: HELLO resume, same session, mismatched session rejected, GOODBYE, heartbeat loss");
    } catch (const std::exception& e) { std::fprintf(stderr, "%s\n", e.what()); return 1; }
}
