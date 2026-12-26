#pragma once

#include "link/LinkClient.h"
#include <shellapi.h>
#include <condition_variable>
#include <deque>
#include <filesystem>
#include <optional>

namespace deskpal {

// Clipboard APIs run on the window thread. Network and disk work run on dedicated workers.
class DataExchange {
public:
    ~DataExchange() { Stop(); }
    void Bind(LinkClient& link); // before LinkClient starts its control reader
    void Start(HWND window, LinkClient& link, const std::string& host, PCCERT_CONTEXT certificate);
    void Stop();
    void ToggleClipboard();
    bool ClipboardRequested() const { return requested_; } // window thread
    bool Tick(); // window thread; returns true when title status changed
    void DropFiles(HDROP drop);
    std::string Status();

private:
    void ClipboardLoop();
    void FileLoop();
    void SendFile(const std::filesystem::path& path);
    void FileStatus(std::string status);
    HWND window_ = nullptr;
    LinkClient* link_ = nullptr;
    std::string host_, fingerprint_;
    PCCERT_CONTEXT certificate_ = nullptr; // owned by App, outlives workers
    uint32_t sessionId_ = 0, capabilities_ = 0;
    std::atomic<bool> stopping_{false};
    bool requested_ = false;
    DWORD clipboardSequence_ = 0;
    std::mutex mutex_;
    std::condition_variable wake_;
    std::optional<bool> enablePending_;
    std::optional<std::string> outgoing_, incoming_;
    bool clipboardActive_ = false, changed_ = false;
    std::string clipboardStatus_ = "Clipboard nonaktif", fileStatus_;
    std::deque<std::filesystem::path> files_;
    TlsStream* activeFile_ = nullptr; // protected by mutex_, only Shutdown from Stop
    std::thread clipboardThread_, fileThread_;
};

} // namespace deskpal
