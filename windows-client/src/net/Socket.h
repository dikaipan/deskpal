#pragma once

#include <winsock2.h>

#include <cstddef>
#include <cstdint>
#include <string>

namespace deskpal {

// Initializes Winsock for the lifetime of the object.
class WinsockInit {
public:
    WinsockInit();
    ~WinsockInit();
    WinsockInit(const WinsockInit&) = delete;
    WinsockInit& operator=(const WinsockInit&) = delete;
    bool ok() const { return ok_; }

private:
    bool ok_ = false;
};

// Blocking TCP socket with TCP_NODELAY. Move-only.
class Socket {
public:
    Socket() = default;
    ~Socket() { Close(); }
    Socket(Socket&& other) noexcept : s_(other.s_) { other.s_ = INVALID_SOCKET; }
    Socket& operator=(Socket&& other) noexcept;
    Socket(const Socket&) = delete;
    Socket& operator=(const Socket&) = delete;

    // Connects to host:port (IPv4/IPv6, name or literal). On failure returns an invalid socket and sets error.
    static Socket Connect(const std::string& host, uint16_t port, std::string& error, int timeoutMs = 0);

    bool valid() const { return s_ != INVALID_SOCKET; }
    bool SendAll(const void* data, size_t size);
    bool RecvAll(void* data, size_t size);
    // Whatever is available (blocks for at least one byte); <= 0 on close or error.
    int RecvSome(void* data, size_t size);
    void SetReceiveBuffer(int bytes);
    void SetTimeout(int milliseconds);
    // Unblocks a thread sitting in RecvAll (used on shutdown).
    void Shutdown();
    void Close();

private:
    explicit Socket(SOCKET s) : s_(s) {}
    SOCKET s_ = INVALID_SOCKET;
};

}  // namespace deskpal
