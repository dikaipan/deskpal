#pragma once

#include "net/Socket.h"

#define SECURITY_WIN32
#include <windows.h>
#include <security.h>
#include <wincrypt.h>

#include <cstdint>
#include <mutex>
#include <string>
#include <vector>

namespace deskpal {

// A connected byte stream for Deskpal Link: TLS 1.3 client over Schannel with a client
// certificate (ADR-009), or plain TCP for --insecure-dev builds. The peer certificate is NOT
// validated here; the caller compares its fingerprint with the pinned one.
//
// One reader thread and any number of writer threads may use it at once (writes are serialized).
class TlsStream {
public:
    TlsStream() = default;
    ~TlsStream() { Close(); }
    TlsStream(const TlsStream&) = delete;
    TlsStream& operator=(const TlsStream&) = delete;

    // Plain TCP (--insecure-dev only).
    bool ConnectPlain(const std::string& host, uint16_t port, std::string& error, int timeoutMs = 0);
    // TCP + TLS 1.3 handshake presenting [clientCert].
    bool ConnectTls(const std::string& host, uint16_t port, PCCERT_CONTEXT clientCert, std::string& error, int timeoutMs = 0);

    bool valid() const { return socket_.valid(); }
    bool secure() const { return tls_; }
    // DER of the server certificate (TLS only).
    const std::vector<uint8_t>& peerCertificate() const { return peerCert_; }

    bool SendAll(const void* data, size_t size);
    bool RecvAll(void* data, size_t size);
    void SetReceiveBuffer(int bytes) { socket_.SetReceiveBuffer(bytes); }
    void SetTimeout(int milliseconds) { socket_.SetTimeout(milliseconds); }
    void Shutdown() { socket_.Shutdown(); }
    void Close();

private:
    bool Handshake(const std::wstring& target, std::string& error);
    bool ReadMore();                  // appends raw bytes from the socket to incoming_
    bool DecryptSome();               // makes progress on incoming_ -> plain_
    bool HandlePostHandshake();       // TLS 1.3 post-handshake message at the start of incoming_
    bool SendRaw(const void* data, size_t size);

    Socket socket_;
    bool tls_ = false;
    bool haveCred_ = false, haveCtx_ = false;
    CredHandle cred_{};
    CtxtHandle ctx_{};
    SecPkgContext_StreamSizes sizes_{};
    std::vector<uint8_t> peerCert_;

    std::mutex ctxMutex_;   // SSPI calls on ctx_
    std::mutex sendMutex_;  // raw socket writes, in encryption order
    std::vector<uint8_t> incoming_;  // received ciphertext not yet decrypted (reader thread)
    std::vector<uint8_t> plain_;     // decrypted, not yet returned (reader thread)
    size_t plainPos_ = 0;
    std::vector<uint8_t> sendBuffer_;  // guarded by sendMutex_
};

}  // namespace deskpal
