#include "App.h"

#include "net/Discovery.h"
#include "link/Protocol.h"
#include "ui/NavIcons.h"
#include "util/Common.h"

#include <algorithm>
#include <cstdio>
#include <cstring>
#include <ctime>
#include <share.h>
#include <shellapi.h>

namespace deskpal {

namespace {
constexpr wchar_t kWindowClass[] = L"DeskpalClientWindow";
constexpr UINT WM_APP_DISCONNECTED = WM_APP + 1;
constexpr wchar_t kBarClass[] = L"DeskpalFullscreenBar";
constexpr wchar_t kNavClass[] = L"DeskpalNavigationBar";
enum BarCommand { kBarWindowed = 1, kBarMinimize = 2, kBarClose = 3 };
enum NavCommand { kNavBack = 10, kNavDesktop = 11, kNavStart = 12 };
constexpr int kBarWidth = 420, kBarHeight = 40;
constexpr int kNavWidth = 48, kNavHeight = 150, kNavGap = 5;
constexpr UINT kClipboardCommand = 0x1100;
constexpr UINT kAudioCommand = 0x1110;
constexpr UINT kSessionInfoCommand = 0x1120;

void DrawSvgIcon(HDC dc, const RECT& rc, const char* svg) {
    const int size = std::min(rc.right - rc.left, rc.bottom - rc.top) - 12;
    const int ox = rc.left + ((rc.right - rc.left) - size) / 2;
    const int oy = rc.top + ((rc.bottom - rc.top) - size) / 2;
    const HPEN pen = CreatePen(PS_SOLID, 2, RGB(229, 238, 246));
    const HGDIOBJ oldPen = SelectObject(dc, pen);
    const char* p = svg;
    while ((p = strstr(p, "<polyline points=\"")) != nullptr) {
        p += strlen("<polyline points=\"");
        POINT points[12]{};
        int count = 0;
        while (*p && *p != '"' && count < 12) {
            int x = 0, y = 0, used = 0;
            if (sscanf_s(p, "%d,%d%n", &x, &y, &used) != 2 || used == 0) break;
            points[count++] = POINT{ox + x * size / 24, oy + y * size / 24};
            p += used;
            while (*p == ' ') ++p;
        }
        if (count >= 2) Polyline(dc, points, count);
    }
    SelectObject(dc, oldPen);
    DeleteObject(pen);
}

std::wstring Widen(const std::string& utf8) {
    int n = MultiByteToWideChar(CP_UTF8, 0, utf8.c_str(), -1, nullptr, 0);
    std::wstring out(n > 0 ? n - 1 : 0, L'\0');
    if (n > 1) MultiByteToWideChar(CP_UTF8, 0, utf8.c_str(), -1, out.data(), n);
    return out;
}

std::string Timestamp() {
    std::time_t t = std::time(nullptr);
    std::tm tm{};
    localtime_s(&tm, &t);
    char buf[32];
    std::strftime(buf, sizeof(buf), "%Y%m%d-%H%M%S", &tm);
    return buf;
}

void AtomicMax(std::atomic<int64_t>& target, int64_t value) {
    int64_t current = target.load();
    while (value > current && !target.compare_exchange_weak(current, value)) {
    }
}
}  // namespace

App::~App() {
    audio_.Stop();
    stop_ = true;
    if (probeThread_.joinable()) probeThread_.join();
    link_.Stop();
    exchange_.Stop();
    if (hwnd_) DestroyWindow(hwnd_);
    if (frameEvent_) CloseHandle(frameEvent_);
    if (statsFile_) fclose(statsFile_);
}

int App::Run() {
    frameEvent_ = CreateEventW(nullptr, FALSE, FALSE, nullptr);
    if (!CreateMainWindow()) {
        DESKPAL_LOG("window creation failed (%lu)", GetLastError());
        return 1;
    }

    std::string error;
    if (!renderer_.Init(hwnd_, error) || !decoder_.Init(renderer_.device(), error)) {
        DESKPAL_LOG("init failed: %s", error.c_str());
        MessageBoxA(hwnd_, error.c_str(), "Deskpal", MB_ICONERROR);
        return 1;
    }
    DESKPAL_LOG("decoder: %s", decoder_.description().c_str());

    if (options_.probeCount > 0) probe_ = std::make_unique<LatencyProbe>(options_.probeCount, 3000);

    link_.onVideoPacket = [this](VideoPacket&& p) { OnVideoPacket(std::move(p)); };
    link_.onHostStats = [this](const HostStats& s) {
        hostEncoded_ = s.framesEncoded;
        hostDropped_ = s.framesDropped;
    };
    link_.onProbeAck = [this](uint32_t id, int64_t hostUs) {
        if (probe_) probe_->OnAck(id, hostUs, link_.clockOffsetUs());
    };
    link_.onDisconnected = [this](const std::string& reason) {
        exitReason_ = reason;
        PostMessageW(hwnd_, WM_APP_DISCONNECTED, 0, 0);
    };

    char computer[MAX_COMPUTERNAME_LENGTH + 1] = "windows";
    DWORD computerLen = sizeof(computer);
    GetComputerNameA(computer, &computerLen);

    LinkSecurity security;
    security.resumeSessionId = options_.resumeSessionId;
    exchange_.Bind(link_);
    if (!PrepareConnection(security, error)) {
        connectionError_ = error;
        DESKPAL_LOG("%s", error.c_str());
        if (!options_.resumeSessionId && !options_.quietConnectionErrors) MessageBoxW(nullptr, Widen(error).c_str(), kProductName, MB_ICONWARNING | MB_TOPMOST);
        return 1;
    }
    DESKPAL_LOG("connecting to %s (%s) ...", options_.host.c_str(), security.clientCert ? "TLS" : "NOT encrypted");
    uint16_t fps = static_cast<uint16_t>(options_.fps);
    if (fps == 0) {
        // Automatic: the monitor's refresh rate; the phone caps it to what it can do.
        MONITORINFOEXW mi{};
        mi.cbSize = sizeof(mi);
        DEVMODEW mode{};
        mode.dmSize = sizeof(mode);
        if (GetMonitorInfoW(MonitorFromWindow(hwnd_, MONITOR_DEFAULTTOPRIMARY), &mi) &&
            EnumDisplaySettingsW(mi.szDevice, ENUM_CURRENT_SETTINGS, &mode) && mode.dmDisplayFrequency > 1)
            fps = static_cast<uint16_t>(mode.dmDisplayFrequency);
        else
            fps = 60;
        // Windows reports 59 for 59.94 Hz monitors.
        if (fps == 59) fps = 60;
    }
    DESKPAL_LOG("asking for %u fps", fps);
    if (!link_.Start(options_.host, computer, options_.launch, fps, security, error)) {
        connectionError_ = error;
        DESKPAL_LOG("connect failed: %s", error.c_str());
        if (!options_.resumeSessionId) link_.Goodbye();
        if (!options_.resumeSessionId && !options_.quietConnectionErrors) MessageBoxW(nullptr, Widen(error).c_str(), kProductName, MB_ICONERROR | MB_TOPMOST);
        return options_.resumeSessionId ? 4 : 1;
    }
    if (link_.secure()) {
        // Remember where this phone was, for when discovery finds nothing next time.
        if (trust_.RememberConnection(link_.hostFingerprint(), options_.host)) {
            trust_.Save();
        }
    }
    const Welcome& w = link_.welcome();
    connected_ = true;
    if (IsWindow(options_.recoveryWindow)) ShowWindow(options_.recoveryWindow, SW_HIDE);
    DESKPAL_LOG("connected: session %u, %ux%u @ %u dpi, H.264, %u fps", w.sessionId, w.width, w.height, w.dpi, w.fps);

    if (!options_.statsCsv.empty()) {
        // Shared read access so the file can be watched while a long test runs.
        statsFile_ = _fsopen(options_.statsCsv.c_str(), options_.resumeSessionId ? "a" : "w", _SH_DENYWR);
        if (statsFile_ && !options_.resumeSessionId)
            fprintf(statsFile_, "t_s,recv_fps,decoded_fps,presented_fps,mbps,rtt_ms,decode_ms,frame_age_avg_ms,"
                                "frame_age_max_ms,host_encoded_fps,host_dropped\n");
    }
    if (probe_) probeThread_ = std::thread([this] { probe_->Run(link_, stop_); });

    input_.onToggleFullscreen = [this] { ToggleFullscreen(); };
    input_.onToggleOverlay = [this] {
        overlayOn_ = !overlayOn_;
        RenderIfNeeded(true);
    };
    input_.onGrabChanged = [this](bool) { UpdateTitle(); };
    input_.Init(hwnd_, &link_, w.width, w.height);
    CreateNavigationBar();
    exchange_.Start(hwnd_, link_, options_.host, security.clientCert);
    AppendMenuW(GetSystemMenu(hwnd_, FALSE), MF_SEPARATOR, 0, nullptr);
    AppendMenuW(GetSystemMenu(hwnd_, FALSE), MF_STRING, kClipboardCommand, L"Clipboard dua arah");
    AppendMenuW(GetSystemMenu(hwnd_, FALSE), MF_STRING, kSessionInfoCommand, L"Info koneksi dan kontrol");
    audioCertificate_ = security.clientCert;
    if (w.capabilities & link::kCapAudio) {
        AppendMenuW(GetSystemMenu(hwnd_, FALSE), MF_STRING | (audioEnabled_ ? MF_CHECKED : MF_UNCHECKED), kAudioCommand, L"Audio laptop");
        if (audioEnabled_) audio_.Start(options_.host, audioCertificate_, link_.hostFingerprint(), w.sessionId, [this]() -> std::optional<int64_t> {
            if (link_.rttUs() == 0) return std::nullopt;
            return link_.clockOffsetUs();
        });
    }

    ShowWindow(hwnd_, SW_SHOW);
    if (options_.startFullscreen) ToggleFullscreen();
    startUs_ = lastStatsUs_ = NowUs();
    SetStage(kWaitingNetwork);

    MSG msg{};
    bool quit = false;
    while (!quit) {
        // Wake on either a new frame or window messages; 100 ms cap keeps statistics ticking.
        DWORD r = MsgWaitForMultipleObjects(1, &frameEvent_, FALSE, 100, QS_ALLINPUT);
        if (r == WAIT_OBJECT_0) RenderIfNeeded(false);
        while (PeekMessageW(&msg, nullptr, 0, 0, PM_REMOVE)) {
            if (msg.message == WM_QUIT) {
                quit = true;
                break;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        const int64_t now = NowUs();
        if (now - lastStatsUs_ >= 1'000'000) UpdateStats();
        UpdateFullscreenBar();
        UpdateNavigationBar();
        if (exchange_.Tick()) UpdateTitle();
        if (audio_.Changed()) UpdateTitle();
        if (hintUntilUs_ && NowUs() > hintUntilUs_) {  // hint expired: redraw without it
            hintUntilUs_ = 0;
            RenderIfNeeded(true);
        }
        if (decoderFailed_ && hwnd_) {
            exitReason_ = "decoder error";
            DestroyWindow(hwnd_);
        }
        if (options_.durationSec > 0 && now - startUs_ >= options_.durationSec * 1'000'000LL && hwnd_) {
            exitReason_ = "duration reached";
            DestroyWindow(hwnd_);
        }
        if (probe_ && probe_->finished() && hwnd_) {
            exitReason_ = "probe finished";
            DestroyWindow(hwnd_);
        }
    }

    stop_ = true;
    if (probeThread_.joinable()) probeThread_.join();
    audio_.Stop();
    if (!networkLost_) link_.Goodbye();
    link_.Stop();
    exchange_.Stop();

    const double seconds = (NowUs() - startUs_) / 1e6;
    DESKPAL_LOG("session ended (%s): %llu frames in %.1f s (%.1f fps avg)", exitReason_.empty() ? "window closed" : exitReason_.c_str(),
               static_cast<unsigned long long>(totalFrames_), seconds, seconds > 0 ? totalFrames_ / seconds : 0.0);
    if (probe_) DESKPAL_LOG("%s", probe_->Report("latency-" + Timestamp() + ".csv").c_str());
    if (networkLost_ && link_.secure() && (w.capabilities & link::kCapResume) && options_.probeCount == 0 &&
        trust_.Find(link_.hostFingerprint())) return 4;
    return exitReason_ == "decoder error" ? 3 : 0;
}

Options App::RetryOptions() const {
    auto retry = options_;
    if (!options_.resumeSessionId) {
        retry.resumeSessionId = link_.welcome().sessionId;
        retry.resumeFingerprint = link_.hostFingerprint();
    }
    retry.forcePair = false;
    retry.audioEnabled = audioEnabled_;
    retry.launch.clear();
    return retry;
}

bool App::PrepareConnection(LinkSecurity& security, std::string& error) {
    if (options_.insecureDev) {
        if (options_.host.empty()) {
            error = "--insecure-dev needs --host";
            return false;
        }
        return true;  // no certificate: plain TCP
    }
    if (!identity_.Load(error)) return false;
    if (!trust_.Load()) DESKPAL_LOG("trusted phones list unreadable; starting empty");
    DESKPAL_LOG("this laptop: %s", security::GroupedHex(identity_.fingerprintHex()).c_str());

    if (options_.host.empty()) {
        DESKPAL_LOG("looking for phones on the network ...");
        std::string discoveryError;
        const auto phones = DiscoverPhones(2500, discoveryError);
        if (!discoveryError.empty()) DESKPAL_LOG("discovery: %s", discoveryError.c_str());
        const DiscoveredPhone* chosen = nullptr;
        for (const auto& p : phones) {
            const bool known = trust_.FindByPrefix(p.fpPrefix) != nullptr;
            DESKPAL_LOG("  found '%s' at %s:%u%s", p.name.c_str(), p.host.c_str(), p.port, known ? " (trusted)" : "");
            if (known && !chosen) chosen = &p;
        }
        if (!chosen && !phones.empty()) chosen = &phones.front();  // a new phone: pairing follows
        if (chosen) {
            options_.host = chosen->host;
            phoneName_ = chosen->name;
            if (const auto* t = trust_.FindByPrefix(chosen->fpPrefix)) expectedFp_ = t->fingerprintHex;
        } else if (!trust_.phones().empty() && !trust_.phones().back().lastHost.empty()) {
            // Multicast can be blocked (guest Wi-Fi, firewall); try where the phone was last time.
            const auto& last = trust_.phones().back();
            DESKPAL_LOG("no phone answered; trying '%s' at its last address %s", last.name.c_str(), last.lastHost.c_str());
            options_.host = last.lastHost;
            phoneName_ = last.name;
            expectedFp_ = last.fingerprintHex;
        } else {
            error = "HP tidak ditemukan.\n\nPastikan HP dan laptop di Wi-Fi yang sama dan aplikasi Deskpal di HP aktif "
                    "(notifikasi \"Deskpal aktif\").\n\nBisa juga sambung manual: deskpal-client --host <alamat IP HP> "
                    "(alamat ada di aplikasi Deskpal, kartu Deskpal Link).";
            return false;
        }
    } else if (const auto* t = trust_.FindByHost(options_.host)) {
        expectedFp_ = t->fingerprintHex;
        phoneName_ = t->name;
    }

    security.clientCert = identity_.certificate();
    security.checkHost = [this](const std::string& fp, bool& trusted, std::string& err) {
        if (!options_.selectedFingerprint.empty() && fp != options_.selectedFingerprint && !options_.forcePair) {
            err = "Identitas HP berbeda dari perangkat yang dipilih. Koneksi ditolak.";
            return false;
        }
        if (options_.resumeSessionId && fp != options_.resumeFingerprint) {
            err = "Resume ditolak: identitas HP berubah"; return false;
        }
        const auto* known = trust_.Find(fp);
        trusted = known != nullptr && !options_.forcePair;
        if (!known && !expectedFp_.empty() && !options_.forcePair) {
            // Expected a phone we trust, got another certificate: never pair silently in its place.
            err = "Sertifikat HP berbeda dari yang dipercaya laptop ini, koneksi ditolak.\n\n"
                  "Kalau aplikasi Deskpal di HP memang baru dipasang ulang / data dihapus, jalankan dengan --pair "
                  "untuk pairing ulang. Kalau tidak, bisa jadi ada perangkat lain yang menyamar.";
            DESKPAL_LOG("pinned %s, got %s", expectedFp_.substr(0, 16).c_str(), fp.substr(0, 16).c_str());
            return false;
        }
        // The address/discovery name may belong to another phone. Bind the title to the TLS identity.
        phoneName_ = known ? known->name : std::string{};
        return true;
    };
    security.confirmCode = [this](const std::string& phoneName, const std::string& code) {
        phoneName_ = phoneName;
        const std::string shown = code.substr(0, 3) + " " + code.substr(3);
        DESKPAL_LOG("pairing code: %s", shown.c_str());
        if (options_.autoConfirmCode) return true;
        const std::string text = "Pairing dengan HP \"" + phoneName + "\"\n\nKode:   " + shown +
                                 "\n\nApakah HP menampilkan kode yang sama?\n\n"
                                 "Ya = lanjut, lalu tekan \"Percayai laptop ini\" di HP.\nTidak = batalkan.";
        return MessageBoxW(nullptr, Widen(text).c_str(), L"Deskpal - pairing", MB_YESNO | MB_ICONQUESTION | MB_TOPMOST | MB_SETFOREGROUND) == IDYES;
    };
    security.onPaired = [this](const std::string& fp, const std::string& phoneName, bool trusted) {
        if (!trusted) return;  // "Allow once": nothing is stored on either side
        trust_.Put({fp, phoneName, options_.host});
        if (!trust_.Save()) DESKPAL_LOG("could not save the trusted phones list");
    };
    return true;
}

bool App::CreateMainWindow() {
    WNDCLASSEXW wc{sizeof(wc)};
    wc.lpfnWndProc = &App::WndProc;
    wc.hInstance = GetModuleHandleW(nullptr);
    wc.hCursor = LoadCursorW(nullptr, IDC_ARROW);
    wc.hbrBackground = static_cast<HBRUSH>(GetStockObject(BLACK_BRUSH));
    wc.lpszClassName = kWindowClass;
    RegisterClassExW(&wc);

    // 1280×720 client area by default; the picture is letterboxed to fit any size.
    RECT rc{0, 0, 1180, 720};
    AdjustWindowRect(&rc, WS_OVERLAPPEDWINDOW, FALSE);
    hwnd_ = CreateWindowExW(0, kWindowClass, kProductName, WS_OVERLAPPEDWINDOW, CW_USEDEFAULT, CW_USEDEFAULT,
                            rc.right - rc.left, rc.bottom - rc.top, nullptr, nullptr, wc.hInstance, this);
    return hwnd_ != nullptr;
}

void App::CreateNavigationBar() {
    WNDCLASSEXW wc{sizeof(wc)};
    wc.lpfnWndProc = &App::NavProc;
    wc.hInstance = GetModuleHandleW(nullptr);
    wc.hCursor = LoadCursorW(nullptr, IDC_ARROW);
    wc.lpszClassName = kNavClass;
    RegisterClassExW(&wc);
    nav_ = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, kNavClass, L"", WS_POPUP,
                           0, 0, kNavWidth, kNavHeight, hwnd_, nullptr, wc.hInstance, nullptr);
    if (!nav_) return;
    SetWindowLongPtrW(nav_, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(this));
    const DWORD style = WS_CHILD | WS_VISIBLE | BS_OWNERDRAW;
    navBack_ = CreateWindowExW(0, L"BUTTON", L"Kembali", style, 4, 5, 40, 40,
                                nav_, reinterpret_cast<HMENU>(kNavBack), wc.hInstance, nullptr);
    navDesktop_ = CreateWindowExW(0, L"BUTTON", L"Desktop", style, 4, 55, 40, 40,
                                   nav_, reinterpret_cast<HMENU>(kNavDesktop), wc.hInstance, nullptr);
    navStart_ = CreateWindowExW(0, L"BUTTON", L"Start", style, 4, 105, 40, 40,
                                 nav_, reinterpret_cast<HMENU>(kNavStart), wc.hInstance, nullptr);
    LayoutNavigationBar();
}

void App::LayoutNavigationBar() {
    if (!nav_) return;
    RECT rc{};
    GetWindowRect(hwnd_, &rc);
    POINT p{rc.right + kNavGap, rc.top + (rc.bottom - rc.top - kNavHeight) / 2};
    MONITORINFO mi{sizeof(mi)};
    GetMonitorInfoW(MonitorFromWindow(hwnd_, MONITOR_DEFAULTTONEAREST), &mi);
    if (p.x + kNavWidth > mi.rcMonitor.right)
        p.x = rc.left - kNavWidth - kNavGap;
    SetWindowPos(nav_, HWND_TOPMOST, p.x, p.y, kNavWidth, kNavHeight,
                 SWP_NOACTIVATE | (IsWindowVisible(nav_) ? SWP_SHOWWINDOW : 0));
}

void App::UpdateNavigationBar() {
    if (!nav_ || !hwnd_) return;
    const HWND foreground = GetForegroundWindow();
    const bool show = !IsIconic(hwnd_) && (foreground == hwnd_ || foreground == nav_);
    if (show && !IsWindowVisible(nav_)) {
        LayoutNavigationBar();
        ShowWindow(nav_, SW_SHOWNOACTIVATE);
    } else if (!show && IsWindowVisible(nav_)) {
        ShowWindow(nav_, SW_HIDE);
    }
}

LRESULT CALLBACK App::NavProc(HWND hwnd, UINT msg, WPARAM wParam, LPARAM lParam) {
    auto* app = reinterpret_cast<App*>(GetWindowLongPtrW(hwnd, GWLP_USERDATA));
    if (msg == WM_DRAWITEM && app) {
        const auto* item = reinterpret_cast<const DRAWITEMSTRUCT*>(lParam);
        const char* svg = item->CtlID == kNavBack ? navicons::back :
                          item->CtlID == kNavDesktop ? navicons::desktop : navicons::start;
        HBRUSH bg = CreateSolidBrush((item->itemState & ODS_SELECTED) ? RGB(62, 88, 110) : RGB(38, 47, 61));
        FillRect(item->hDC, &item->rcItem, bg);
        DeleteObject(bg);
        DrawSvgIcon(item->hDC, item->rcItem, svg);
        return TRUE;
    }
    if (msg == WM_COMMAND && app) {
        switch (LOWORD(wParam)) {
            case kNavBack:
                app->link_.SendKey(0, 0, 4, 0);  // Android KEYCODE_BACK
                app->link_.SendKey(1, 0, 4, 0);
                return 0;
            case kNavDesktop: app->link_.SendShowDesktop(false); return 0;
            case kNavStart: app->link_.SendShowDesktop(true); return 0;
        }
    }
    if (msg == WM_ERASEBKGND) {
        RECT rc{};
        GetClientRect(hwnd, &rc);
        static HBRUSH brush = CreateSolidBrush(RGB(24, 28, 38));
        FillRect(reinterpret_cast<HDC>(wParam), &rc, brush);
        return 1;
    }
    return DefWindowProcW(hwnd, msg, wParam, lParam);
}

LRESULT CALLBACK App::WndProc(HWND hwnd, UINT msg, WPARAM wParam, LPARAM lParam) {
    if (msg == WM_NCCREATE) {
        auto* cs = reinterpret_cast<CREATESTRUCTW*>(lParam);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(cs->lpCreateParams));
        // hwnd_ is otherwise only set when CreateWindowExW returns, after these first messages.
        static_cast<App*>(cs->lpCreateParams)->hwnd_ = hwnd;
    }
    auto* app = reinterpret_cast<App*>(GetWindowLongPtrW(hwnd, GWLP_USERDATA));
    return app ? app->HandleMessage(msg, wParam, lParam) : DefWindowProcW(hwnd, msg, wParam, lParam);
}

void App::UpdateTitle() {
    const std::string& who = phoneName_.empty() ? options_.host : phoneName_;
    std::wstring title = std::wstring(kProductName) + L" — " + Widen(who) + (link_.secure() ? L"" : L" (TIDAK terenkripsi)");
    title += input_.grabbed() ? L"  ·  Keyboard ke HP" : L"  ·  Keyboard ke Windows";
    const auto sharing = exchange_.Status();
    if (sharing != "Clipboard nonaktif") title += L"  ·  " + Widen(sharing);
    if (link_.welcome().capabilities & link::kCapAudio) {
        const auto audio = audio_.Status();
        title += audio.starts_with("Audio tidak tersedia") ? L"  ·  Audio belum tersedia" : L"  ·  " + Widen(audio);
    }
    SetWindowTextW(hwnd_, title.c_str());
}

LRESULT App::HandleMessage(UINT msg, WPARAM wParam, LPARAM lParam) {
    LRESULT inputResult = 0;
    if (input_.HandleMessage(msg, wParam, lParam, inputResult)) return inputResult;
    switch (msg) {
        case WM_DROPFILES:
            exchange_.DropFiles(reinterpret_cast<HDROP>(wParam));
            return 0;
        case WM_MOVE:
            LayoutNavigationBar();
            return 0;
        case WM_SIZE:
            if (renderer_.device()) {
                renderer_.Resize(LOWORD(lParam), HIWORD(lParam));
                RenderIfNeeded(true);
            }
            LayoutNavigationBar();
            return 0;
        case WM_PAINT: {
            PAINTSTRUCT ps;
            BeginPaint(hwnd_, &ps);
            EndPaint(hwnd_, &ps);
            if (renderer_.device()) RenderIfNeeded(true);
            return 0;
        }
        case WM_SYSCOMMAND:
            if ((wParam & 0xFFF0) == kSessionInfoCommand) {
                const std::wstring info = L"Ctrl kanan: alihkan keyboard HP / Windows\nCtrl kanan + F: layar penuh\nCtrl kanan + I: statistik\n\n" +
                    Widen(exchange_.Status()) + L"\n" + Widen(audio_.Status());
                MessageBoxW(hwnd_, info.c_str(), kProductName, MB_OK | MB_ICONINFORMATION);
                return 0;
            }
            if ((wParam & 0xFFF0) == kAudioCommand) {
                audioEnabled_ = !audioEnabled_;
                if (!audioEnabled_) audio_.Stop();
                else audio_.Start(options_.host, audioCertificate_, link_.hostFingerprint(), link_.welcome().sessionId,
                    [this]() -> std::optional<int64_t> {
                        if (link_.rttUs() == 0) return std::nullopt;
                        return link_.clockOffsetUs();
                    });
                CheckMenuItem(GetSystemMenu(hwnd_, FALSE), kAudioCommand,
                    MF_BYCOMMAND | (audioEnabled_ ? MF_CHECKED : MF_UNCHECKED));
                UpdateTitle();
                return 0;
            }
            if ((wParam & 0xFFF0) == kClipboardCommand) {
                exchange_.ToggleClipboard();
                CheckMenuItem(GetSystemMenu(hwnd_, FALSE), kClipboardCommand,
                              MF_BYCOMMAND | (exchange_.ClipboardRequested() ? MF_CHECKED : MF_UNCHECKED));
                UpdateTitle();
                return 0;
            }
            // The title bar's maximize button (and double click) means borderless fullscreen here.
            if ((wParam & 0xFFF0) == SC_MAXIMIZE && !fullscreen_) {
                ToggleFullscreen();
                return 0;
            }
            return DefWindowProcW(hwnd_, msg, wParam, lParam);
        case WM_ERASEBKGND:
            return 1;
        case WM_APP_DISCONNECTED:
            networkLost_ = true;
            DESKPAL_LOG("disconnected: %s", exitReason_.c_str());
            DestroyWindow(hwnd_);
            return 0;
        case WM_DESTROY:
            if (nav_) { DestroyWindow(nav_); nav_ = nullptr; }
            hwnd_ = nullptr;
            PostQuitMessage(0);
            return 0;
        default:
            return DefWindowProcW(hwnd_, msg, wParam, lParam);
    }
}

LRESULT CALLBACK App::BarProc(HWND hwnd, UINT msg, WPARAM wParam, LPARAM lParam) {
    auto* app = reinterpret_cast<App*>(GetWindowLongPtrW(hwnd, GWLP_USERDATA));
    if (msg == WM_COMMAND && app) {
        ShowWindow(hwnd, SW_HIDE);
        switch (LOWORD(wParam)) {
            case kBarWindowed: app->ToggleFullscreen(); break;
            case kBarMinimize: ShowWindow(app->hwnd_, SW_MINIMIZE); break;
            case kBarClose: DestroyWindow(app->hwnd_); break;
        }
        return 0;
    }
    if (msg == WM_CTLCOLORSTATIC || msg == WM_ERASEBKGND) {
        if (msg == WM_ERASEBKGND) {
            RECT rc;
            GetClientRect(hwnd, &rc);
            static HBRUSH brush = CreateSolidBrush(RGB(24, 28, 38));
            FillRect(reinterpret_cast<HDC>(wParam), &rc, brush);
            return 1;
        }
    }
    return DefWindowProcW(hwnd, msg, wParam, lParam);
}

void App::UpdateFullscreenBar() {
    if (!hwnd_) return;
    if (!fullscreen_ || GetForegroundWindow() != hwnd_ && GetForegroundWindow() != bar_) {
        if (bar_ && IsWindowVisible(bar_)) ShowWindow(bar_, SW_HIDE);
        return;
    }
    if (!bar_) {
        WNDCLASSEXW wc{sizeof(wc)};
        wc.lpfnWndProc = &App::BarProc;
        wc.hInstance = GetModuleHandleW(nullptr);
        wc.hCursor = LoadCursorW(nullptr, IDC_ARROW);
        wc.lpszClassName = kBarClass;
        RegisterClassExW(&wc);
        bar_ = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, kBarClass, L"", WS_POPUP, 0, 0, kBarWidth, kBarHeight,
                               hwnd_, nullptr, wc.hInstance, nullptr);
        SetWindowLongPtrW(bar_, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(this));
        const wchar_t* labels[] = {L"Mode jendela", L"Minimize", L"Tutup"};
        const int w = (kBarWidth - 16) / 3;
        for (int i = 0; i < 3; ++i)
            CreateWindowExW(0, L"BUTTON", labels[i], WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON, 6 + i * (w + 2), 5, w,
                            kBarHeight - 10, bar_, reinterpret_cast<HMENU>(static_cast<INT_PTR>(kBarWindowed + i)),
                            wc.hInstance, nullptr);
    }
    MONITORINFO mi{sizeof(mi)};
    GetMonitorInfoW(MonitorFromWindow(hwnd_, MONITOR_DEFAULTTOPRIMARY), &mi);
    POINT p;
    GetCursorPos(&p);
    const int x = (mi.rcMonitor.left + mi.rcMonitor.right - kBarWidth) / 2;
    const bool atTopEdge = p.y <= mi.rcMonitor.top + 1 && p.x >= x && p.x < x + kBarWidth;
    RECT barRect{x, mi.rcMonitor.top, x + kBarWidth, mi.rcMonitor.top + kBarHeight};
    const bool overBar = PtInRect(&barRect, p) != FALSE;
    if (!IsWindowVisible(bar_)) {
        // Show after the pointer rests at the top edge briefly, so passing mouse moves do not flash it.
        if (!atTopEdge) {
            barHoverSinceUs_ = 0;
        } else if (!barHoverSinceUs_) {
            barHoverSinceUs_ = NowUs();
        } else if (NowUs() - barHoverSinceUs_ > 250'000) {
            SetWindowPos(bar_, HWND_TOPMOST, x, mi.rcMonitor.top, kBarWidth, kBarHeight, SWP_SHOWWINDOW | SWP_NOACTIVATE);
        }
    } else if (!overBar && p.y > mi.rcMonitor.top + kBarHeight + 40) {
        ShowWindow(bar_, SW_HIDE);
        barHoverSinceUs_ = 0;
    }
}

void App::ToggleFullscreen() {
    // Borderless fullscreen on the window's current monitor (PLAN §5.7 item 4).
    const DWORD style = GetWindowLongW(hwnd_, GWL_STYLE);
    if (!fullscreen_) {
        MONITORINFO mi{sizeof(mi)};
        if (GetWindowPlacement(hwnd_, &windowedPlacement_) &&
            GetMonitorInfoW(MonitorFromWindow(hwnd_, MONITOR_DEFAULTTOPRIMARY), &mi)) {
            SetWindowLongW(hwnd_, GWL_STYLE, style & ~WS_OVERLAPPEDWINDOW);
            SetWindowPos(hwnd_, HWND_TOP, mi.rcMonitor.left, mi.rcMonitor.top, mi.rcMonitor.right - mi.rcMonitor.left - kNavWidth - kNavGap,
                         mi.rcMonitor.bottom - mi.rcMonitor.top, SWP_NOOWNERZORDER | SWP_FRAMECHANGED);
            fullscreen_ = true;
            hint_ = L"Layar penuh.  Kembali ke mode jendela: Ctrl kanan + F,\n"
                    L"atau arahkan mouse ke tepi atas layar lalu pilih \"Mode jendela\".";
            hintUntilUs_ = NowUs() + 5'000'000;
            RenderIfNeeded(true);
        }
    } else {
        SetWindowLongW(hwnd_, GWL_STYLE, style | WS_OVERLAPPEDWINDOW);
        SetWindowPlacement(hwnd_, &windowedPlacement_);
        SetWindowPos(hwnd_, nullptr, 0, 0, 0, 0,
                     SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_FRAMECHANGED);
        fullscreen_ = false;
        hintUntilUs_ = 0;
    }
}

void App::OnVideoPacket(VideoPacket&& packet) {
    // Media Foundation needs COM on the thread that drives the decoder.
    thread_local bool comReady = SUCCEEDED(CoInitializeEx(nullptr, COINIT_MULTITHREADED));
    (void)comReady;
    ++packets_;
    bytes_ += static_cast<uint32_t>(packet.data.size());
    SetStage(kDecoding);
    if (!decoder_.Decode(packet, [this](DecodedFrame&& f) { OnDecodedFrame(std::move(f)); })) {
        decoderFailed_ = true;
        SetEvent(frameEvent_);
    }
    SetStage(kWaitingNetwork);
}

void App::OnDecodedFrame(DecodedFrame&& frame) {
    ++decoded_;
    decodeUsSum_ += frame.decodedUs - frame.receivedUs;
    if (link_.rttUs() > 0) {
        // Capture (host clock) -> decoded (client clock), through the estimated clock offset.
        const int64_t age = frame.decodedUs - (frame.ptsUs - link_.clockOffsetUs());
        ageUsSum_ += age;
        AtomicMax(ageUsMax_, age);
    }
    if (probe_) {
        SetStage(kProbing);
        int luma = 0;
        if (renderer_.ProbeLuma(frame, luma)) probe_->OnFrameLuma(luma, frame.decodedUs);
    }
    SetStage(kHandoff);
    {
        std::lock_guard lock(frameMutex_);
        pendingFrame_ = std::move(frame);  // an older undisplayed frame is dropped here
    }
    SetEvent(frameEvent_);
}

void App::RenderIfNeeded(bool force) {
    {
        std::lock_guard lock(frameMutex_);
        if (pendingFrame_) {
            currentFrame_ = std::move(pendingFrame_);
            pendingFrame_.reset();
            force = true;
            ++presented_;
            ++totalFrames_;
        }
    }
    if (!force) return;
    std::wstring text = overlayOn_ ? overlay_ : std::wstring();
    if (hintUntilUs_ > NowUs()) text = hint_ + (text.empty() ? L"" : L"\n\n" + text);
    renderer_.Present(currentFrame_ ? &*currentFrame_ : nullptr, text);
}

void App::UpdateStats() {
    const int64_t now = NowUs();
    const double dt = (now - lastStatsUs_) / 1e6;
    lastStatsUs_ = now;
    const uint32_t packets = packets_.exchange(0), bytes = bytes_.exchange(0), decoded = decoded_.exchange(0),
                   presented = presented_.exchange(0);
    const int64_t decodeSum = decodeUsSum_.exchange(0), ageSum = ageUsSum_.exchange(0), ageMax = ageUsMax_.exchange(0);
    const double mbps = bytes * 8 / 1e6 / dt;
    const double decodeMs = decoded ? decodeSum / 1000.0 / decoded : 0;
    const double ageMs = decoded ? ageSum / 1000.0 / decoded : 0;
    const double rttMs = link_.rttUs() / 1000.0;

    wchar_t buf[512];
    swprintf(buf, 512,
             L"%s  %ux%u\n"
             L"terima %.0f fps  decode %.0f fps  tampil %.0f fps\n"
             L"bitrate %.1f Mbps  RTT %.1f ms  decode %.1f ms\n"
             L"umur frame (tangkap->decode) avg %.0f ms  max %.0f ms\n"
             L"HP: encode %u fps  drop %u",
             kProductName, link_.welcome().width, link_.welcome().height, packets / dt, decoded / dt, presented / dt,
             mbps, rttMs, decodeMs, ageMs, ageMax / 1000.0, hostEncoded_.load(), hostDropped_.load());
    overlay_ = buf;
    if (probe_) overlay_ += L"\n" + probe_->Status();
    RenderIfNeeded(true);

    const int64_t stuckUs = now - videoStageSinceUs_.load();
    if (stuckUs > 1'000'000) {
        static const char* kStageNames[] = {"waiting for network", "decoding", "probe readback", "frame handoff"};
        DESKPAL_LOG("watchdog: video thread %s for %.1f s", kStageNames[videoStage_.load()], stuckUs / 1e6);
    }

    const double t = (now - startUs_) / 1e6;
    if (statsFile_) {
        fprintf(statsFile_, "%.1f,%.1f,%.1f,%.1f,%.2f,%.2f,%.2f,%.1f,%.1f,%u,%u\n", t, packets / dt, decoded / dt,
                presented / dt, mbps, rttMs, decodeMs, ageMs, ageMax / 1000.0, hostEncoded_.load(), hostDropped_.load());
        fflush(statsFile_);
    }
    if (static_cast<int>(t) % 5 == 0)
        DESKPAL_LOG("t=%.0fs recv %.0f fps, decoded %.0f fps, %.1f Mbps, RTT %.1f ms, age %.0f ms (max %.0f)", t,
                   packets / dt, decoded / dt, mbps, rttMs, ageMs, ageMax / 1000.0);
}

}  // namespace deskpal
