// Deskpal Windows client: finds the phone (DNS-SD), pairs, connects over TLS (M6), decodes + renders.

#include "App.h"
#include "link/Protocol.h"
#include "net/Discovery.h"
#include "net/Socket.h"
#include "security/ClientIdentity.h"
#include "security/TrustStore.h"
#include "util/Common.h"
#include "ui/ConnectionWindow.h"

#include <objbase.h>
#include <timeapi.h>
#include <shellapi.h>

#include <string>

namespace {

std::string ToUtf8(const wchar_t* s) {
    int n = WideCharToMultiByte(CP_UTF8, 0, s, -1, nullptr, 0, nullptr, nullptr);
    std::string out(n > 0 ? n - 1 : 0, '\0');
    if (n > 1) WideCharToMultiByte(CP_UTF8, 0, s, -1, out.data(), n, nullptr, nullptr);
    return out;
}

void PrintUsage() {
    std::printf(
        "Usage: deskpal-client [options]\n"
        "\n"
        "Without --host the phone is found on the local network. A new phone is paired with a\n"
        "6-digit code shown on both screens; after \"Trust\" on the phone, later connections are automatic.\n"
        "\n"
        "  --host <ip>          connect to this address instead of searching (shown in the phone app)\n"
        "  --pair               pair again even if the phone's certificate changed (app reinstalled)\n"
        "  --list               show phones on the network and trusted phones, then exit\n"
        "  --forget <fp>        remove a trusted phone (fingerprint prefix from --list), then exit\n"
        "  --fps <n>            frame rate to ask for (default: the monitor refresh rate; the phone may choose less)\n"
        "  --launch <component> Android app to open as a window on the desktop, e.g. com.android.chrome/com.google.android.apps.chrome.Main\n"
        "                       (default: the desktop only)\n"
        "  --probe <n>          measure click-to-decoded-frame latency n times, write latency-*.csv, then exit\n"
        "  --duration <s>       exit after s seconds (endurance test)\n"
        "  --stats-csv <file>   write per-second statistics\n"
        "  --fullscreen         start borderless fullscreen (Right Ctrl + F toggles)\n"
#ifdef DESKPAL_DEV_BUILD
        "  --insecure-dev       development only: plain TCP, NOT encrypted, needs --host\n"
#endif
    );
}

int ListPhones() {
    deskpal::security::ClientIdentity identity;
    std::string error;
    if (identity.Load(error))
        std::printf("This laptop: %s\n\n", deskpal::security::GroupedHex(identity.fingerprintHex()).c_str());
    deskpal::security::TrustStore trust;
    trust.Load();
    std::printf("Trusted phones:\n");
    if (trust.phones().empty()) std::printf("  (none)\n");
    for (const auto& p : trust.phones())
        std::printf("  %s  %-30s last at %s\n", deskpal::security::GroupedHex(p.fingerprintHex).c_str(), p.name.c_str(), p.lastHost.c_str());
    std::printf("\nOn the network now:\n");
    const auto phones = deskpal::DiscoverPhones(3000, error);
    if (!error.empty()) std::printf("  discovery error: %s\n", error.c_str());
    if (phones.empty()) std::printf("  (none answered)\n");
    for (const auto& p : phones)
        std::printf("  %-30s %s:%u  fp %s%s\n", p.name.c_str(), p.host.c_str(), p.port, p.fpPrefix.c_str(),
                    trust.FindByPrefix(p.fpPrefix) ? "  (trusted)" : "");
    return 0;
}

int ForgetPhone(const std::string& prefix) {
    deskpal::security::TrustStore trust;
    trust.Load();
    std::string compact;
    for (char c : prefix) if (c != ' ') compact += static_cast<char>(std::tolower(static_cast<unsigned char>(c)));
    if (compact.size() < 4 || !trust.Remove(compact)) {
        std::printf("No trusted phone starts with '%s'.\n", prefix.c_str());
        return 1;
    }
    trust.Save();
    std::printf("Removed. The phone needs pairing again.\n");
    return 0;
}

}  // namespace

int RunClient(int argc, wchar_t** argv) {
    deskpal::Options options;
    bool insecureDev = false, list = false;
    std::string forget;
    for (int i = 1; i < argc; ++i) {
        const std::wstring a = argv[i];
        auto next = [&]() -> std::string { return i + 1 < argc ? ToUtf8(argv[++i]) : std::string(); };
        if (a == L"--insecure-dev") insecureDev = true;
        else if (a == L"--host") options.host = next();
        else if (a == L"--pair") options.forcePair = true;
        else if (a == L"--list") list = true;
        else if (a == L"--forget") forget = next();
#ifdef DESKPAL_DEV_BUILD
        else if (a == L"--test-confirm-code") options.autoConfirmCode = true;  // automated tests only
#endif
        else if (a == L"--launch") options.launch = next();
        else if (a == L"--probe") options.probeCount = std::atoi(next().c_str());
        else if (a == L"--duration") options.durationSec = std::atoi(next().c_str());
        else if (a == L"--stats-csv") options.statsCsv = next();
        else if (a == L"--fullscreen") options.startFullscreen = true;
        else if (a == L"--fps") options.fps = std::atoi(next().c_str());
        else if (a == L"--help" || a == L"-h") { PrintUsage(); return 0; }
        else {
            std::printf("unknown option: %s\n\n", ToUtf8(argv[i]).c_str());
            PrintUsage();
            return 2;
        }
    }

    // The latency probe measures the test pattern; without --launch the phone shows the desktop.
    if (options.probeCount > 0 && options.launch.empty())
        options.launch = "com.laksa.deskpal/com.laksa.deskpal.debug.TestPatternActivity";

    deskpal::WinsockInit winsock;
    if (!winsock.ok()) {
        std::printf("Winsock init failed\n");
        return 1;
    }
    CoInitializeEx(nullptr, COINIT_MULTITHREADED);
    if (list) return ListPhones();
    if (!forget.empty()) return ForgetPhone(forget);

    if (insecureDev) {
#ifdef DESKPAL_DEV_BUILD
        if (options.host.empty()) {
            std::printf("--insecure-dev needs --host\n");
            return 2;
        }
        std::printf("WARNING: --insecure-dev: %s traffic is not encrypted.\n", deskpal::kLinkName);
        options.insecureDev = true;
#else
        std::printf("This build has no unencrypted connection (--insecure-dev is for development builds).\n");
        return 2;
#endif
    }
    // Per-monitor DPI awareness: the picture maps 1:1 to physical pixels.
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    // Finer Sleep/timer granularity for the UI loop.
    timeBeginPeriod(1);

    int rc = 0;
    const bool interactive = argc == 1;
    for (;;) {
    if (interactive && !deskpal::ShowConnectionWindow(options)) break;
    HWND reconnectWindow = nullptr;
    int64_t reconnectDeadline = 0;
    while (true) {
        {
            deskpal::App app(options);
            rc = app.Run();
            if (interactive) options.lastConnectionError = app.ConnectionError();
            if (app.Connected()) reconnectDeadline = 0;
            if (rc == 4) options = app.RetryOptions();
        }
        MSG stale;
        while (PeekMessageW(&stale, nullptr, WM_QUIT, WM_QUIT, PM_REMOVE)) {}
        if (rc != 4) break;
        if (!reconnectDeadline) reconnectDeadline = deskpal::NowUs() + 290'000'000;
        if (!reconnectWindow) {
            reconnectWindow = CreateWindowExW(0, L"STATIC",
                L"Koneksi terputus. Mencoba memulihkan desktop...\nTutup jendela ini untuk berhenti.",
                WS_OVERLAPPEDWINDOW | WS_VISIBLE | SS_CENTER, CW_USEDEFAULT, CW_USEDEFAULT, 480, 140,
                nullptr, nullptr, GetModuleHandleW(nullptr), nullptr);
        }
        ShowWindow(reconnectWindow, SW_SHOW);
        options.recoveryWindow = reconnectWindow;
        const int64_t nextTry = deskpal::NowUs() + 2'000'000;
        while (IsWindow(reconnectWindow) && deskpal::NowUs() < nextTry) {
            MSG message;
            while (PeekMessageW(&message, nullptr, 0, 0, PM_REMOVE)) { TranslateMessage(&message); DispatchMessageW(&message); }
            Sleep(50);
        }
        if (!IsWindow(reconnectWindow) || deskpal::NowUs() >= reconnectDeadline) { rc = 0; break; }
        // Keep the small recovery window while bounded TCP/TLS attempts run; recreated video windows
        // attach to the same Android display instead of launching applications again.
    }
    if (IsWindow(reconnectWindow)) DestroyWindow(reconnectWindow);
    if (!interactive) break;
    }
    timeEndPeriod(1);
    CoUninitialize();
    return rc;
}

int WINAPI wWinMain(HINSTANCE, HINSTANCE, PWSTR, int) {
    int argc = 0;
    wchar_t** argv = CommandLineToArgvW(GetCommandLineW(), &argc);
    if (!argv) return 1;
    const int result = RunClient(argc, argv);
    LocalFree(argv);
    return result;
}
