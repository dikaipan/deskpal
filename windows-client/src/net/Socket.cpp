#include "net/Socket.h"

#include <ws2tcpip.h>

#include <utility>

namespace deskpal {

WinsockInit::WinsockInit() {
    WSADATA data;
    ok_ = WSAStartup(MAKEWORD(2, 2), &data) == 0;
}

WinsockInit::~WinsockInit() {
    if (ok_) WSACleanup();
}

Socket& Socket::operator=(Socket&& other) noexcept {
    if (this != &other) {
        Close();
        s_ = std::exchange(other.s_, INVALID_SOCKET);
    }
    return *this;
}

Socket Socket::Connect(const std::string& host, uint16_t port, std::string& error, int timeoutMs) {
    addrinfo hints{};
    hints.ai_family = AF_UNSPEC;
    hints.ai_socktype = SOCK_STREAM;
    hints.ai_protocol = IPPROTO_TCP;
    addrinfo* result = nullptr;
    const std::string portText = std::to_string(port);
    if (int rc = getaddrinfo(host.c_str(), portText.c_str(), &hints, &result); rc != 0) {
        error = "cannot resolve " + host + " (" + std::to_string(rc) + ")";
        return {};
    }
    SOCKET s = INVALID_SOCKET;
    int lastError = 0;
    for (addrinfo* ai = result; ai; ai = ai->ai_next) {
        s = socket(ai->ai_family, ai->ai_socktype, ai->ai_protocol);
        if (s == INVALID_SOCKET) continue;
        if (timeoutMs > 0) {
            u_long nonblocking = 1;
            ioctlsocket(s, FIONBIO, &nonblocking);
            int rc = connect(s, ai->ai_addr, static_cast<int>(ai->ai_addrlen));
            if (rc != 0 && WSAGetLastError() == WSAEWOULDBLOCK) {
                fd_set writeSet, errorSet;
                FD_ZERO(&writeSet); FD_SET(s, &writeSet);
                FD_ZERO(&errorSet); FD_SET(s, &errorSet);
                timeval timeout{timeoutMs / 1000, (timeoutMs % 1000) * 1000};
                rc = select(0, nullptr, &writeSet, &errorSet, &timeout);
                int socketError = WSAETIMEDOUT, length = sizeof(socketError);
                if (rc > 0) getsockopt(s, SOL_SOCKET, SO_ERROR, reinterpret_cast<char*>(&socketError), &length);
                rc = rc > 0 && socketError == 0 ? 0 : SOCKET_ERROR;
                if (rc != 0) WSASetLastError(socketError);
            }
            lastError = rc == 0 ? 0 : WSAGetLastError();
            nonblocking = 0;
            ioctlsocket(s, FIONBIO, &nonblocking);
            if (rc == 0) break;
        } else if (connect(s, ai->ai_addr, static_cast<int>(ai->ai_addrlen)) == 0) break;
        else lastError = WSAGetLastError();
        closesocket(s);
        s = INVALID_SOCKET;
    }
    freeaddrinfo(result);
    if (s == INVALID_SOCKET) {
        error = "cannot connect to " + host + ":" + portText + " (WSA " + std::to_string(lastError) + ")";
        return {};
    }
    BOOL noDelay = TRUE;
    setsockopt(s, IPPROTO_TCP, TCP_NODELAY, reinterpret_cast<const char*>(&noDelay), sizeof(noDelay));
    Socket connected(s);
    if (timeoutMs > 0) connected.SetTimeout(timeoutMs);
    return connected;
}

bool Socket::SendAll(const void* data, size_t size) {
    const char* p = static_cast<const char*>(data);
    while (size > 0) {
        int n = send(s_, p, static_cast<int>(size > 1 << 30 ? 1 << 30 : size), 0);
        if (n <= 0) return false;
        p += n;
        size -= static_cast<size_t>(n);
    }
    return true;
}

bool Socket::RecvAll(void* data, size_t size) {
    char* p = static_cast<char*>(data);
    while (size > 0) {
        int n = recv(s_, p, static_cast<int>(size > 1 << 30 ? 1 << 30 : size), 0);
        if (n <= 0) return false;
        p += n;
        size -= static_cast<size_t>(n);
    }
    return true;
}

int Socket::RecvSome(void* data, size_t size) {
    return recv(s_, static_cast<char*>(data), static_cast<int>(size > 1 << 30 ? 1 << 30 : size), 0);
}

void Socket::SetReceiveBuffer(int bytes) {
    setsockopt(s_, SOL_SOCKET, SO_RCVBUF, reinterpret_cast<const char*>(&bytes), sizeof(bytes));
}

void Socket::SetTimeout(int milliseconds) {
    const DWORD value = static_cast<DWORD>(milliseconds);
    setsockopt(s_, SOL_SOCKET, SO_RCVTIMEO, reinterpret_cast<const char*>(&value), sizeof(value));
    setsockopt(s_, SOL_SOCKET, SO_SNDTIMEO, reinterpret_cast<const char*>(&value), sizeof(value));
}

void Socket::Shutdown() {
    if (valid()) shutdown(s_, SD_BOTH);
}

void Socket::Close() {
    if (valid()) {
        closesocket(s_);
        s_ = INVALID_SOCKET;
    }
}

}  // namespace deskpal
