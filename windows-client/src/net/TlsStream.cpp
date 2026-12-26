#include "net/TlsStream.h"

#define SCHANNEL_USE_BLACKLISTS
#include <subauth.h>
#include <schannel.h>

#include <algorithm>
#include <cstring>

namespace deskpal {

namespace {

constexpr DWORD kContextFlags = ISC_REQ_SEQUENCE_DETECT | ISC_REQ_REPLAY_DETECT | ISC_REQ_CONFIDENTIALITY |
                                ISC_REQ_EXTENDED_ERROR | ISC_REQ_ALLOCATE_MEMORY | ISC_REQ_STREAM |
                                ISC_REQ_MANUAL_CRED_VALIDATION | ISC_REQ_USE_SUPPLIED_CREDS;

std::string StatusText(const char* what, SECURITY_STATUS s) {
    char buf[96];
    std::snprintf(buf, sizeof(buf), "%s (0x%08lX)", what, static_cast<unsigned long>(s));
    return buf;
}

std::wstring Widen(const std::string& s) { return std::wstring(s.begin(), s.end()); }

}  // namespace

bool TlsStream::ConnectPlain(const std::string& host, uint16_t port, std::string& error, int timeoutMs) {
    socket_ = Socket::Connect(host, port, error, timeoutMs);
    tls_ = false;
    return socket_.valid();
}

bool TlsStream::ConnectTls(const std::string& host, uint16_t port, PCCERT_CONTEXT clientCert, std::string& error, int timeoutMs) {
    socket_ = Socket::Connect(host, port, error, timeoutMs);
    if (!socket_.valid()) return false;
    tls_ = true;

    // TLS 1.3 only; both ends support it (ADR-009).
    TLS_PARAMETERS tlsParams{};
    tlsParams.grbitDisabledProtocols = static_cast<DWORD>(~SP_PROT_TLS1_3_CLIENT);
    SCH_CREDENTIALS cred{};
    cred.dwVersion = SCH_CREDENTIALS_VERSION;
    cred.cCreds = 1;
    cred.paCred = &clientCert;
    cred.dwFlags = SCH_CRED_MANUAL_CRED_VALIDATION | SCH_CRED_NO_DEFAULT_CREDS | SCH_USE_STRONG_CRYPTO;
    cred.cTlsParameters = 1;
    cred.pTlsParameters = &tlsParams;
    SECURITY_STATUS s = AcquireCredentialsHandleW(nullptr, const_cast<LPWSTR>(UNISP_NAME_W), SECPKG_CRED_OUTBOUND, nullptr,
                                                  &cred, nullptr, nullptr, &cred_, nullptr);
    if (s != SEC_E_OK) {
        error = StatusText("TLS credentials failed", s);
        return false;
    }
    haveCred_ = true;
    if (!Handshake(Widen(host), error)) {
        socket_.Close();
        return false;
    }
    return true;
}

bool TlsStream::ReadMore() {
    uint8_t chunk[64 * 1024];
    const int n = socket_.RecvSome(chunk, sizeof(chunk));
    if (n <= 0) return false;
    incoming_.insert(incoming_.end(), chunk, chunk + n);
    return true;
}

bool TlsStream::Handshake(const std::wstring& target, std::string& error) {
    auto sendToken = [&](SecBuffer& token) {
        bool ok = true;
        if (token.cbBuffer && token.pvBuffer) {
            ok = SendRaw(token.pvBuffer, token.cbBuffer);
            FreeContextBuffer(token.pvBuffer);
            token.pvBuffer = nullptr;
        }
        return ok;
    };

    DWORD attrs = 0;
    SecBuffer out{0, SECBUFFER_TOKEN, nullptr};
    SecBufferDesc outDesc{SECBUFFER_VERSION, 1, &out};
    SECURITY_STATUS s = InitializeSecurityContextW(&cred_, nullptr, const_cast<LPWSTR>(target.c_str()), kContextFlags, 0, 0,
                                                   nullptr, 0, &ctx_, &outDesc, &attrs, nullptr);
    if (s != SEC_I_CONTINUE_NEEDED) {
        error = StatusText("TLS start failed", s);
        return false;
    }
    haveCtx_ = true;
    if (!sendToken(out)) {
        error = "connection lost during TLS handshake";
        return false;
    }

    bool needRead = true;
    while (s == SEC_I_CONTINUE_NEEDED || s == SEC_E_INCOMPLETE_MESSAGE || s == SEC_I_INCOMPLETE_CREDENTIALS) {
        if (needRead || incoming_.empty()) {
            if (!ReadMore()) {
                error = "connection closed during TLS handshake (the phone may have rejected this laptop's certificate)";
                return false;
            }
        }
        SecBuffer in[2] = {{static_cast<unsigned long>(incoming_.size()), SECBUFFER_TOKEN, incoming_.data()},
                           {0, SECBUFFER_EMPTY, nullptr}};
        SecBufferDesc inDesc{SECBUFFER_VERSION, 2, in};
        out = {0, SECBUFFER_TOKEN, nullptr};
        s = InitializeSecurityContextW(&cred_, &ctx_, const_cast<LPWSTR>(target.c_str()), kContextFlags, 0, 0, &inDesc, 0,
                                       nullptr, &outDesc, &attrs, nullptr);
        if (s == SEC_E_INCOMPLETE_MESSAGE) {
            needRead = true;
            continue;
        }
        // Also sends the alert Schannel produces when the handshake fails.
        if (!sendToken(out) && !FAILED(s)) {
            error = "connection lost during TLS handshake";
            return false;
        }
        if (in[1].BufferType == SECBUFFER_EXTRA && in[1].cbBuffer > 0) {
            incoming_.erase(incoming_.begin(), incoming_.end() - in[1].cbBuffer);
            needRead = false;
        } else {
            incoming_.clear();
            needRead = true;
        }
        if (FAILED(s)) {
            error = StatusText("TLS handshake failed", s);
            return false;
        }
    }
    if (s != SEC_E_OK) {
        error = StatusText("TLS handshake failed", s);
        return false;
    }
    // Anything left in incoming_ is already application data (or a session ticket).

    s = QueryContextAttributesW(&ctx_, SECPKG_ATTR_STREAM_SIZES, &sizes_);
    if (s != SEC_E_OK) {
        error = StatusText("TLS stream sizes", s);
        return false;
    }
    PCCERT_CONTEXT remote = nullptr;
    s = QueryContextAttributesW(&ctx_, SECPKG_ATTR_REMOTE_CERT_CONTEXT, &remote);
    if (s != SEC_E_OK || !remote) {
        error = StatusText("the phone sent no certificate", s);
        return false;
    }
    peerCert_.assign(remote->pbCertEncoded, remote->pbCertEncoded + remote->cbCertEncoded);
    CertFreeCertificateContext(remote);
    return true;
}

bool TlsStream::SendRaw(const void* data, size_t size) { return socket_.SendAll(data, size); }

bool TlsStream::SendAll(const void* data, size_t size) {
    if (!tls_) return socket_.SendAll(data, size);
    const auto* p = static_cast<const uint8_t*>(data);
    std::lock_guard sendLock(sendMutex_);
    while (size > 0) {
        const size_t n = std::min<size_t>(size, sizes_.cbMaximumMessage);
        sendBuffer_.resize(sizes_.cbHeader + n + sizes_.cbTrailer);
        std::memcpy(sendBuffer_.data() + sizes_.cbHeader, p, n);
        SecBuffer b[4] = {{sizes_.cbHeader, SECBUFFER_STREAM_HEADER, sendBuffer_.data()},
                          {static_cast<unsigned long>(n), SECBUFFER_DATA, sendBuffer_.data() + sizes_.cbHeader},
                          {sizes_.cbTrailer, SECBUFFER_STREAM_TRAILER, sendBuffer_.data() + sizes_.cbHeader + n},
                          {0, SECBUFFER_EMPTY, nullptr}};
        SecBufferDesc desc{SECBUFFER_VERSION, 4, b};
        SECURITY_STATUS s;
        {
            std::lock_guard ctxLock(ctxMutex_);
            s = EncryptMessage(&ctx_, 0, &desc, 0);
        }
        if (s != SEC_E_OK) return false;
        if (!SendRaw(sendBuffer_.data(), b[0].cbBuffer + b[1].cbBuffer + b[2].cbBuffer)) return false;
        p += n;
        size -= n;
    }
    return true;
}

bool TlsStream::RecvAll(void* data, size_t size) {
    if (!tls_) return socket_.RecvAll(data, size);
    auto* p = static_cast<uint8_t*>(data);
    while (size > 0) {
        if (plainPos_ >= plain_.size() && !DecryptSome()) return false;
        const size_t n = std::min(size, plain_.size() - plainPos_);
        std::memcpy(p, plain_.data() + plainPos_, n);
        plainPos_ += n;
        p += n;
        size -= n;
    }
    return true;
}

bool TlsStream::DecryptSome() {
    plain_.clear();
    plainPos_ = 0;
    while (plain_.empty()) {
        if (incoming_.empty() && !ReadMore()) return false;
        SecBuffer b[4] = {{static_cast<unsigned long>(incoming_.size()), SECBUFFER_DATA, incoming_.data()},
                          {0, SECBUFFER_EMPTY, nullptr},
                          {0, SECBUFFER_EMPTY, nullptr},
                          {0, SECBUFFER_EMPTY, nullptr}};
        SecBufferDesc desc{SECBUFFER_VERSION, 4, b};
        SECURITY_STATUS s;
        {
            std::lock_guard ctxLock(ctxMutex_);
            s = DecryptMessage(&ctx_, &desc, 0, nullptr);
        }
        if (s == SEC_E_INCOMPLETE_MESSAGE) {
            if (!ReadMore()) return false;
            continue;
        }
        if (s != SEC_E_OK && s != SEC_I_RENEGOTIATE) return false;  // includes SEC_I_CONTEXT_EXPIRED (close_notify)
        SecBuffer* extra = nullptr;
        for (int i = 1; i < 4; ++i) {
            if (b[i].BufferType == SECBUFFER_DATA && b[i].cbBuffer)
                plain_.insert(plain_.end(), static_cast<uint8_t*>(b[i].pvBuffer), static_cast<uint8_t*>(b[i].pvBuffer) + b[i].cbBuffer);
            if (b[i].BufferType == SECBUFFER_EXTRA && b[i].cbBuffer) extra = &b[i];
        }
        std::vector<uint8_t> rest;
        if (extra) rest.assign(static_cast<uint8_t*>(extra->pvBuffer), static_cast<uint8_t*>(extra->pvBuffer) + extra->cbBuffer);
        incoming_ = std::move(rest);
        // TLS 1.3 post-handshake message (session ticket, key update): feed it back to Schannel.
        if (s == SEC_I_RENEGOTIATE && !HandlePostHandshake()) return false;
    }
    return true;
}

bool TlsStream::HandlePostHandshake() {
    std::lock_guard sendLock(sendMutex_);
    std::lock_guard ctxLock(ctxMutex_);
    SecBuffer in[2] = {{static_cast<unsigned long>(incoming_.size()), SECBUFFER_TOKEN, incoming_.data()},
                       {0, SECBUFFER_EMPTY, nullptr}};
    SecBufferDesc inDesc{SECBUFFER_VERSION, 2, in};
    SecBuffer out{0, SECBUFFER_TOKEN, nullptr};
    SecBufferDesc outDesc{SECBUFFER_VERSION, 1, &out};
    DWORD attrs = 0;
    const SECURITY_STATUS s = InitializeSecurityContextW(&cred_, &ctx_, nullptr, kContextFlags, 0, 0, &inDesc, 0, nullptr,
                                                         &outDesc, &attrs, nullptr);
    if (out.cbBuffer && out.pvBuffer) {
        SendRaw(out.pvBuffer, out.cbBuffer);
        FreeContextBuffer(out.pvBuffer);
    }
    if (in[1].BufferType == SECBUFFER_EXTRA && in[1].cbBuffer > 0)
        incoming_.erase(incoming_.begin(), incoming_.end() - in[1].cbBuffer);
    else if (s != SEC_E_INCOMPLETE_MESSAGE)
        incoming_.clear();
    return s == SEC_E_OK || s == SEC_I_CONTINUE_NEEDED || s == SEC_E_INCOMPLETE_MESSAGE;
}

void TlsStream::Close() {
    socket_.Close();
    if (haveCtx_) DeleteSecurityContext(&ctx_);
    if (haveCred_) FreeCredentialsHandle(&cred_);
    haveCtx_ = haveCred_ = false;
    incoming_.clear();
    plain_.clear();
    plainPos_ = 0;
}

}  // namespace deskpal
