#include "link/DataExchange.h"
#include "link/Protocol.h"
#include "link/FileTransfer.h"
#include "security/Crypto.h"

#include <shellapi.h>
#include <algorithm>
#include <chrono>
#include <fstream>
#include <stdexcept>
#include <utility>

namespace deskpal {
using namespace link;

namespace {
std::string Utf8(const std::wstring& value) {
    const int count = WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, value.data(), static_cast<int>(value.size()), nullptr, 0, nullptr, nullptr);
    if (count <= 0) return {};
    std::string result(count, '\0');
    WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, value.data(), static_cast<int>(value.size()), result.data(), count, nullptr, nullptr);
    return result;
}

void SendBytes(TlsStream& stream, const std::vector<uint8_t>& bytes) {
    if (!stream.SendAll(bytes.data(), bytes.size())) throw std::runtime_error("Koneksi pengiriman file terputus");
}
}

void DataExchange::Start(HWND window, LinkClient& link, const std::string& host, PCCERT_CONTEXT certificate) {
    window_ = window;
    link_ = &link;
    host_ = host;
    certificate_ = certificate;
    fingerprint_ = link.hostFingerprint();
    sessionId_ = link.welcome().sessionId;
    capabilities_ = link.welcome().capabilities;
    clipboardSequence_ = GetClipboardSequenceNumber();
    DragAcceptFiles(window_, (capabilities_ & kCapFileDrop) != 0);
    clipboardThread_ = std::thread(&DataExchange::ClipboardLoop, this);
    fileThread_ = std::thread(&DataExchange::FileLoop, this);
}

void DataExchange::Bind(LinkClient& link) {
    link.onClipboardText = [this](const std::string& text) {
        std::lock_guard lock(mutex_);
        if (clipboardActive_) incoming_ = text;
    };
    link.onClipboardState = [this](bool active, const std::string& message) {
        std::lock_guard lock(mutex_);
        clipboardActive_ = active;
        incoming_.reset(); outgoing_.reset();
        clipboardStatus_ = message;
        changed_ = true;
    };
}

void DataExchange::Stop() {
    stopping_ = true;
    wake_.notify_all();
    {
        std::lock_guard lock(mutex_);
        if (activeFile_) activeFile_->Shutdown();
    }
    if (clipboardThread_.joinable()) clipboardThread_.join();
    if (fileThread_.joinable()) fileThread_.join();
}

void DataExchange::ToggleClipboard() {
    std::lock_guard lock(mutex_);
    if (!(capabilities_ & kCapClipboard)) {
        clipboardStatus_ = "Host belum mendukung clipboard M7";
    } else {
        requested_ = !requested_;
        clipboardActive_ = false;
        enablePending_ = requested_;
        incoming_.reset(); outgoing_.reset();
        clipboardSequence_ = GetClipboardSequenceNumber();
        clipboardStatus_ = requested_ ? "Clipboard: menunggu izin HP" : "Clipboard nonaktif";
        wake_.notify_all();
    }
    changed_ = true;
}

bool DataExchange::Tick() {
    std::lock_guard lock(mutex_);
    if (!requested_ || !clipboardActive_) {
        clipboardSequence_ = GetClipboardSequenceNumber();
        incoming_.reset();
    } else {
        if (incoming_) {
            // Never overwrite a newer local copy that arrived since the previous tick.
            if (GetClipboardSequenceNumber() == clipboardSequence_) {
                const auto& text = *incoming_;
                const int count = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, text.data(), static_cast<int>(text.size()), nullptr, 0);
                if ((count > 0 || text.empty()) && text.find('\0') == std::string::npos && OpenClipboard(window_)) {
                    const SIZE_T bytes = (static_cast<SIZE_T>(count) + 1) * sizeof(wchar_t);
                    HGLOBAL memory = GlobalAlloc(GMEM_MOVEABLE, bytes);
                    auto* data = memory ? static_cast<wchar_t*>(GlobalLock(memory)) : nullptr;
                    if (data) {
                        if (count) MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, text.data(), static_cast<int>(text.size()), data, count);
                        data[count] = L'\0';
                        GlobalUnlock(memory);
                        if (EmptyClipboard() && SetClipboardData(CF_UNICODETEXT, memory)) memory = nullptr;
                    }
                    if (memory) GlobalFree(memory);
                    CloseClipboard();
                    clipboardSequence_ = GetClipboardSequenceNumber();
                    incoming_.reset();
                }
            } else incoming_.reset();
        }
        const DWORD sequence = GetClipboardSequenceNumber();
        if (sequence != clipboardSequence_ && OpenClipboard(window_)) {
            const HANDLE handle = GetClipboardData(CF_UNICODETEXT);
            const SIZE_T bytes = handle ? GlobalSize(handle) : 0;
            const auto* text = handle ? static_cast<const wchar_t*>(GlobalLock(handle)) : nullptr;
            if (text && bytes <= (kMaxClipboard + 1) * sizeof(wchar_t)) {
                const size_t bound = bytes / sizeof(wchar_t);
                const size_t count = wcsnlen_s(text, bound);
                if (count < bound) {
                    auto encoded = Utf8(std::wstring(text, count));
                    if (encoded.size() <= kMaxClipboard && (count == 0 || !encoded.empty())) {
                        outgoing_ = std::move(encoded);
                        wake_.notify_all();
                    } else { clipboardStatus_ = "Teks clipboard melebihi 60 KB"; changed_ = true; }
                }
            }
            if (text) GlobalUnlock(handle);
            CloseClipboard();
            clipboardSequence_ = sequence;
        }
    }
    return std::exchange(changed_, false);
}

void DataExchange::ClipboardLoop() {
    while (!stopping_) {
        std::unique_lock lock(mutex_);
        wake_.wait(lock, [this] { return stopping_ || enablePending_ || outgoing_; });
        if (stopping_) return;
        auto enable = std::exchange(enablePending_, std::nullopt);
        auto text = std::exchange(outgoing_, std::nullopt);
        lock.unlock();
        if (enable) link_->EnableClipboard(*enable);
        if (text) link_->SendClipboard(*text);
    }
}

void DataExchange::DropFiles(HDROP drop) {
    const UINT count = DragQueryFileW(drop, 0xFFFFFFFF, nullptr, 0);
    {
        std::lock_guard lock(mutex_);
        if (!(capabilities_ & kCapFileDrop)) fileStatus_ = "Host belum mendukung kirim file M7";
        else {
            const size_t capacity = 16 - std::min<size_t>(16, files_.size());
            for (UINT i = 0; i < count && i < capacity; ++i) {
                const UINT length = DragQueryFileW(drop, i, nullptr, 0);
                std::wstring path(static_cast<size_t>(length) + 1, L'\0');
                DragQueryFileW(drop, i, path.data(), length + 1);
                path.resize(length);
                files_.emplace_back(path);
            }
            fileStatus_ = count > capacity ? "Antrean dibatasi 16 file; sisa tidak dikirim" : "File masuk antrean";
            wake_.notify_all();
        }
        changed_ = true;
    }
    DragFinish(drop);
}

void DataExchange::FileStatus(std::string status) {
    std::lock_guard lock(mutex_);
    fileStatus_ = std::move(status);
    changed_ = true;
}

std::string DataExchange::Status() {
    std::lock_guard lock(mutex_);
    return clipboardStatus_ + (fileStatus_.empty() ? "" : " | " + fileStatus_);
}

void DataExchange::FileLoop() {
    while (!stopping_) {
        std::unique_lock lock(mutex_);
        wake_.wait(lock, [this] { return stopping_ || !files_.empty(); });
        if (stopping_) return;
        auto path = std::move(files_.front());
        files_.pop_front();
        lock.unlock();
        SendFile(path);
    }
}

void DataExchange::SendFile(const std::filesystem::path& path) {
    TlsStream stream;
    try {
        if (!std::filesystem::is_regular_file(path)) throw std::runtime_error("Pilih file biasa, bukan folder");
        const auto size = std::filesystem::file_size(path);
        const auto name = Utf8(path.filename().wstring());
        if (name.empty() || name.size() > 240 || size > kMaxFileSize) throw std::runtime_error("Nama file terlalu panjang atau ukuran melebihi 2 GiB");
        std::ifstream input(path, std::ios::binary);
        if (!input) throw std::runtime_error("File tidak dapat dibaca");
        FileStatus("Menghubungkan pengiriman: " + name);
        std::string error;
        const bool connected = certificate_ ? stream.ConnectTls(host_, kPortVideo, certificate_, error, 15000)
                                            : stream.ConnectPlain(host_, kPortVideo, error, 15000);
        if (!connected) throw std::runtime_error(error);
        if (certificate_ && security::ToHex(security::Sha256(stream.peerCertificate())) != fingerprint_)
            throw std::runtime_error("Sertifikat HP pada koneksi file berbeda; ditolak");
        {
            std::lock_guard lock(mutex_);
            if (stopping_) return;
            activeFile_ = &stream;
        }
        Writer header;
        header.U32(kMagic).U32(sessionId_).U8(kStreamFile);
        SendBytes(stream, header.bytes());
        FileStatus(UploadFile(stream, name, size, input, [this] { return stopping_.load(); },
            [this, &name](unsigned percent) { FileStatus(name + ": " + std::to_string(percent) + "%"); }));
    } catch (const std::exception& e) { FileStatus(std::string("Pengiriman gagal: ") + e.what()); }
    {
        std::lock_guard lock(mutex_);
        activeFile_ = nullptr;
    }
}

} // namespace deskpal
