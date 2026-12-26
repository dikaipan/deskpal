#include "link/FileTransfer.h"
#include "link/Protocol.h"
#include <ws2tcpip.h>
#include <algorithm>
#include <chrono>
#include <exception>
#include <iostream>
#include <sstream>
#include <stdexcept>
#include <thread>

using namespace deskpal;
using namespace deskpal::link;

void Check(bool value, const char* message) { if (!value) throw std::runtime_error(message); }
struct Handle {
    SOCKET socket = INVALID_SOCKET;
    ~Handle() { if (socket != INVALID_SOCKET) closesocket(socket); }
};
bool Receive(SOCKET socket, void* data, size_t length) {
    auto* bytes = static_cast<char*>(data);
    while (length) {
        const int count = recv(socket, bytes, static_cast<int>(length), 0);
        if (count <= 0) return false;
        bytes += count; length -= count;
    }
    return true;
}
void Send(SOCKET socket, const std::vector<uint8_t>& bytes) {
    size_t offset = 0;
    while (offset < bytes.size()) {
        const int count = send(socket, reinterpret_cast<const char*>(bytes.data() + offset), static_cast<int>(bytes.size() - offset), 0);
        Check(count > 0, "mock host send failed");
        offset += count;
    }
}
void Reply(SOCKET socket, bool success) {
    Writer w;
    w.U8(success ? 1 : 0).Str(success ? "stored" : "disk full");
    Send(socket, w.bytes());
}

// Generates deterministic test data without a 100 MiB file or large allocation.
class Pattern : public std::streambuf {
public:
    explicit Pattern(uint64_t length) : length_(length) {}
protected:
    std::streamsize xsgetn(char* data, std::streamsize wanted) override {
        const auto count = std::min<uint64_t>(static_cast<uint64_t>(wanted), length_ - offset_);
        for (uint64_t i = 0; i < count; ++i) data[i] = static_cast<char>((offset_ + i) % 251);
        offset_ += count;
        return static_cast<std::streamsize>(count);
    }
private:
    uint64_t length_, offset_ = 0;
};

enum class Mode { Good, Truncated, RejectBegin, RejectCommit, Cancel };

void Transfer(uint64_t size, Mode mode) {
    Handle listener;
    listener.socket = socket(AF_INET, SOCK_STREAM, IPPROTO_TCP);
    Check(listener.socket != INVALID_SOCKET, "mock listener unavailable");
    sockaddr_in address{};
    address.sin_family = AF_INET;
    address.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    Check(bind(listener.socket, reinterpret_cast<sockaddr*>(&address), sizeof(address)) == 0, "mock bind failed");
    int length = sizeof(address);
    Check(getsockname(listener.socket, reinterpret_cast<sockaddr*>(&address), &length) == 0, "mock port failed");
    Check(listen(listener.socket, 1) == 0, "mock listen failed");
    std::exception_ptr serverError;
    bool published = false;
    std::jthread host([&] {
        try {
            Handle peer;
            peer.socket = accept(listener.socket, nullptr, nullptr);
            Check(peer.socket != INVALID_SOCKET, "mock accept failed");
            DWORD timeout = 5000;
            setsockopt(peer.socket, SOL_SOCKET, SO_RCVTIMEO, reinterpret_cast<const char*>(&timeout), sizeof(timeout));
            uint8_t sizeBytes[2];
            Check(Receive(peer.socket, sizeBytes, 2), "missing filename length");
            Reader nameSize(sizeBytes, 2);
            const auto count = nameSize.U16();
            Check(count > 0 && count <= 240, "filename size wrong");
            std::vector<uint8_t> meta(count + 8);
            Check(Receive(peer.socket, meta.data(), meta.size()), "missing metadata");
            const std::string name(reinterpret_cast<const char*>(meta.data()), count);
            Check(name == "laporan-é-你好.bin", "Unicode filename lost");
            Reader info(meta.data() + count, 8);
            Check(info.U64() == size, "file length wrong");
            if (mode == Mode::RejectBegin) { Reply(peer.socket, false); return; }
            Reply(peer.socket, true);
            uint64_t received = 0;
            std::vector<uint8_t> data(kFileChunk);
            while (true) {
                uint8_t header[4];
                if (!Receive(peer.socket, header, 4)) {
                    Check(mode == Mode::Truncated || mode == Mode::Cancel, "unexpected disconnect");
                    return;
                }
                Reader r(header, 4);
                const auto bytes = r.U32();
                if (bytes == 0) break;
                Check(bytes <= kFileChunk && bytes <= size - received, "invalid chunk boundary");
                Check(Receive(peer.socket, data.data(), bytes), "partial chunk");
                for (uint32_t i = 0; i < bytes; ++i) Check(data[i] == (received + i) % 251, "file bytes corrupted");
                received += bytes;
            }
            Check(received == size, "truncated file published");
            published = mode != Mode::RejectCommit;
            Reply(peer.socket, published);
        } catch (...) { serverError = std::current_exception(); }
    });
    TlsStream stream;
    std::string error;
    Check(stream.ConnectPlain("127.0.0.1", ntohs(address.sin_port), error, 5000), "mock connect failed");
    Pattern pattern(mode == Mode::Truncated ? size - 1 : size);
    std::istream input(&pattern);
    bool failed = false, cancel = false;
    unsigned lastProgress = 0;
    const auto start = std::chrono::steady_clock::now();
    try {
        Check(UploadFile(stream, "laporan-é-你好.bin", size, input, [&] { return cancel; }, [&](unsigned percent) {
            Check(percent >= lastProgress && percent <= 100, "invalid progress");
            lastProgress = percent;
            if (mode == Mode::Cancel) cancel = true;
        }) == "stored", "missing publication reply");
    } catch (const std::exception&) { failed = true; }
    stream.Shutdown();
    host.join();
    if (serverError) std::rethrow_exception(serverError);
    Check(failed == (mode != Mode::Good), "unexpected upload outcome");
    Check(published == (mode == Mode::Good), "incomplete/rejected upload published");
    Check((lastProgress == 100) == (mode == Mode::Good), "100% before publication acknowledgement");
    if (size >= 100 * 1024 * 1024) {
        const auto seconds = std::chrono::duration<double>(std::chrono::steady_clock::now() - start).count();
        std::cout << "100 MiB loopback: " << seconds << " s, " << (size / 1048576.0 / seconds) << " MiB/s; data verified\n";
    }
}

int main() {
    WinsockInit winsock;
    try {
        Check(winsock.ok(), "Winsock unavailable");
        Transfer(0, Mode::Good);
        Transfer(65537, Mode::Good);
        Transfer(65537, Mode::Truncated);
        Transfer(65537, Mode::RejectBegin);
        Transfer(65537, Mode::RejectCommit);
        Transfer(65537, Mode::Cancel);
        TlsStream disconnected;
        std::istringstream empty;
        for (const auto& name : {"../bad", "a\\b", ".", "..", ""}) {
            bool rejected = false;
            try { UploadFile(disconnected, name, 0, empty, [] { return false; }, [](unsigned) {}); }
            catch (const std::exception&) { rejected = true; }
            Check(rejected, "unsafe filename accepted");
        }
        Transfer(100 * 1024 * 1024, Mode::Good);
        std::cout << "M7 file checks passed\n";
    } catch (const std::exception& e) { std::cerr << e.what() << '\n'; return 1; }
}
