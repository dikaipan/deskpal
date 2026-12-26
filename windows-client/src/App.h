#pragma once

#include "input/InputForwarder.h"
#include "link/LinkClient.h"
#include "link/DataExchange.h"
#include "audio/AudioClient.h"
#include "probe/LatencyProbe.h"
#include "security/ClientIdentity.h"
#include "security/TrustStore.h"
#include "video/H264Decoder.h"
#include "util/Common.h"
#include "video/Renderer.h"

#include <atomic>
#include <cstdio>
#include <memory>
#include <mutex>
#include <optional>
#include <string>
#include <thread>

namespace deskpal {

struct Options {
    std::string host;            // empty = find the phone on the network (DNS-SD)
    std::string selectedFingerprint; // Exact saved identity selected in the connection UI.
    bool quietConnectionErrors = false; // The launcher shows connection failures inline.
    std::string lastConnectionError;
    std::string launch;          // Android component to open; empty = test pattern
    int probeCount = 0;          // >0: run the latency probe, then exit
    int durationSec = 0;         // >0: exit after this long (endurance test)
    std::string statsCsv;        // per-second statistics file
    bool startFullscreen = false;
    int fps = 0;                 // 0 = automatic: the refresh rate of the monitor the window is on
    bool insecureDev = false;    // plain TCP, dev builds only (CLAUDE.md)
    bool forcePair = false;      // pair again even if the phone's certificate differs from the pinned one
    bool autoConfirmCode = false;  // dev builds, automated tests: answer "same code" without asking (the phone still decides)
    uint32_t resumeSessionId = 0;
    std::string resumeFingerprint;
    HWND recoveryWindow = nullptr;
    bool audioEnabled = true;
};

// One window, one connection: receives Deskpal Link video, decodes, renders, shows statistics.
class App {
public:
    explicit App(Options options) : options_(std::move(options)), audioEnabled_(options_.audioEnabled) {}
    ~App();
    int Run();  // process exit code
    Options RetryOptions() const;
    bool Connected() const { return connected_; }
    const std::string& ConnectionError() const { return connectionError_; }

private:
    static LRESULT CALLBACK WndProc(HWND hwnd, UINT msg, WPARAM wParam, LPARAM lParam);
    LRESULT HandleMessage(UINT msg, WPARAM wParam, LPARAM lParam);
    bool CreateMainWindow();
    void CreateNavigationBar();
    void LayoutNavigationBar();
    void UpdateNavigationBar();
    static LRESULT CALLBACK NavProc(HWND hwnd, UINT msg, WPARAM wParam, LPARAM lParam);
    // Picks the phone (DNS-SD or --host) and fills [security] (ADR-009). False: nothing to connect to.
    bool PrepareConnection(LinkSecurity& security, std::string& error);
    void ToggleFullscreen();
    void OnVideoPacket(VideoPacket&& packet);  // video thread
    void OnDecodedFrame(DecodedFrame&& frame);  // video thread
    void UpdateStats();                         // UI thread, once per second
    void RenderIfNeeded(bool force);
    void UpdateTitle();
    // Fullscreen bar: a small window at the top edge of the screen while fullscreen, so the
    // user can always get back to windowed mode, minimize or close (Han, 2026-09-28).
    void UpdateFullscreenBar();
    static LRESULT CALLBACK BarProc(HWND hwnd, UINT msg, WPARAM wParam, LPARAM lParam);

    Options options_;
    security::ClientIdentity identity_;
    security::TrustStore trust_;
    std::string expectedFp_;  // pinned fingerprint of the phone we are going to, if known
    std::string phoneName_;   // for the window title
    std::string connectionError_;
    HWND hwnd_ = nullptr;
    HWND nav_ = nullptr;
    HWND navBack_ = nullptr;
    HWND navDesktop_ = nullptr;
    HWND navStart_ = nullptr;
    Renderer renderer_;
    H264Decoder decoder_;
    LinkClient link_;
    DataExchange exchange_;
    AudioClient audio_;
    bool audioEnabled_ = true;
    PCCERT_CONTEXT audioCertificate_ = nullptr; // owned by identity_
    InputForwarder input_;
    std::unique_ptr<LatencyProbe> probe_;
    std::thread probeThread_;
    std::atomic<bool> stop_{false};
    std::atomic<bool> decoderFailed_{false};
    std::string exitReason_;
    bool networkLost_ = false;
    bool connected_ = false;

    // Latest decoded frame, handed from the video thread to the UI thread.
    std::mutex frameMutex_;
    std::optional<DecodedFrame> pendingFrame_;
    HANDLE frameEvent_ = nullptr;
    std::optional<DecodedFrame> currentFrame_;  // UI thread only

    bool overlayOn_ = false;  // statistics are for testing; F1 / Right Ctrl + I
    std::wstring overlay_;
    // Short guidance shown over the picture (e.g. how to leave fullscreen), until hintUntilUs_.
    std::wstring hint_;
    int64_t hintUntilUs_ = 0;
    bool fullscreen_ = false;
    HWND bar_ = nullptr;
    int64_t barHoverSinceUs_ = 0;
    WINDOWPLACEMENT windowedPlacement_{sizeof(WINDOWPLACEMENT)};

    // Counters (reset every second by UpdateStats).
    std::atomic<uint32_t> packets_{0}, bytes_{0}, decoded_{0}, presented_{0};
    std::atomic<int64_t> decodeUsSum_{0}, ageUsSum_{0}, ageUsMax_{0};
    std::atomic<uint32_t> hostEncoded_{0}, hostDropped_{0};
    // Watchdog: what the video thread is doing and since when (diagnoses stalls).
    enum VideoStage : int { kWaitingNetwork = 0, kDecoding, kProbing, kHandoff };
    std::atomic<int> videoStage_{kWaitingNetwork};
    std::atomic<int64_t> videoStageSinceUs_{0};
    void SetStage(VideoStage stage) {
        videoStage_ = stage;
        videoStageSinceUs_ = NowUs();
    }
    uint64_t totalFrames_ = 0;
    int64_t startUs_ = 0;
    int64_t lastStatsUs_ = 0;
    FILE* statsFile_ = nullptr;
};

}  // namespace deskpal
