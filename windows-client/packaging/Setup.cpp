// Original, per-user installer. Only Windows SDK APIs; no elevated privileges.
#include "util/Common.h"
#include <shlobj.h>
#include <shobjidl.h>
#include <shellapi.h>
#include <filesystem>
#include <stdexcept>
#include <vector>

namespace fs = std::filesystem;
namespace {
constexpr wchar_t kUninstallKey[] = L"Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Laksa.Deskpal";
constexpr wchar_t kRemoveScript[] = LR"PS($ErrorActionPreference = 'Stop'
$product = '@PRODUCT@'
$expected = Join-Path (Join-Path $env:LOCALAPPDATA 'Programs') $product
if ([IO.Path]::GetFullPath($PSScriptRoot) -ne [IO.Path]::GetFullPath($expected)) { throw 'Unexpected install location' }
Add-Type -AssemblyName System.Windows.Forms
if ([Windows.Forms.MessageBox]::Show('Hapus aplikasi? Data pairing tetap disimpan.', $product, 'YesNo') -ne 'Yes') { exit }
try {
    # Explicit files only. A running client causes an error; no forced process termination.
    Remove-Item -LiteralPath (Join-Path $PSScriptRoot 'deskpal-client.exe') -Force -ErrorAction Stop
    $menu = Join-Path ([Environment]::GetFolderPath('Programs')) ($product + '.lnk')
    if (Test-Path -LiteralPath $menu) { Remove-Item -LiteralPath $menu -Force }
    Remove-Item -LiteralPath 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Laksa.Deskpal' -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath (Join-Path $PSScriptRoot 'NOTICE.txt') -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $PSCommandPath -Force
    # Non-recursive: never delete user-added files or the separate identity/trust folder.
    if (@(Get-ChildItem -LiteralPath $PSScriptRoot -Force).Count -eq 0) { Remove-Item -LiteralPath $PSScriptRoot }
} catch { [Windows.Forms.MessageBox]::Show(('Tutup client lalu coba lagi. ' + $_.Exception.Message), $product); exit 1 }
)PS";

void Check(bool ok, const char* message) { if (!ok) throw std::runtime_error(message); }
fs::path UserFolder(REFKNOWNFOLDERID id) {
    PWSTR raw = nullptr;
    Check(SUCCEEDED(SHGetKnownFolderPath(id, 0, nullptr, &raw)), "Cannot locate user folder");
    fs::path result(raw); CoTaskMemFree(raw); return result;
}
void Write(const fs::path& path, const void* bytes, DWORD size) {
    // CREATE_NEW avoids overwriting unrelated files during extraction.
    HANDLE file = CreateFileW(path.c_str(), GENERIC_WRITE, 0, nullptr, CREATE_NEW, FILE_ATTRIBUTE_NORMAL, nullptr);
    Check(file != INVALID_HANDLE_VALUE, "Cannot create file (close client or use an empty folder)");
    DWORD written = 0;
    const bool ok = WriteFile(file, bytes, size, &written, nullptr) && written == size;
    CloseHandle(file);
    Check(ok, "Cannot write payload");
}
void Extract(const fs::path& dir) {
    fs::create_directories(dir);
    for (auto [id, name] : {std::pair{101, L"deskpal-client.exe"}, std::pair{102, L"NOTICE.txt"}}) {
        HRSRC resource = FindResourceW(nullptr, MAKEINTRESOURCEW(id), RT_RCDATA);
        Check(resource != nullptr, "Missing embedded payload");
        HGLOBAL data = LoadResource(nullptr, resource);
        Check(data != nullptr, "Cannot load embedded payload");
        Write(dir / name, LockResource(data), SizeofResource(nullptr, resource));
    }
    std::wstring script = kRemoveScript;
    std::wstring product;
    for (wchar_t ch : std::wstring(deskpal::kProductName)) {
        product += ch;
        if (ch == L'\'') product += ch; // PowerShell single-quoted literal.
    }
    script.replace(script.find(L"@PRODUCT@"), std::wstring(L"@PRODUCT@").size(), product);
    script.insert(script.begin(), L'\uFEFF'); // Windows PowerShell 5.1 reads UTF-16 with BOM.
    Write(dir / L"uninstall.ps1", script.data(), static_cast<DWORD>(script.size() * sizeof(wchar_t)));
}
void Shortcut(const fs::path& dir) {
    deskpal::ComPtr<IShellLinkW> link;
    Check(SUCCEEDED(CoCreateInstance(CLSID_ShellLink, nullptr, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&link))), "Cannot create shortcut");
    Check(SUCCEEDED(link->SetPath((dir / L"deskpal-client.exe").c_str())), "Cannot set shortcut target");
    Check(SUCCEEDED(link->SetWorkingDirectory(dir.c_str())), "Cannot set working directory");
    deskpal::ComPtr<IPersistFile> file;
    Check(SUCCEEDED(link.As(&file)), "Cannot save shortcut");
    Check(SUCCEEDED(file->Save((UserFolder(FOLDERID_Programs) / (std::wstring(deskpal::kProductName) + L".lnk")).c_str(), TRUE)), "Cannot save shortcut");
}
void Register(const fs::path& dir) {
    HKEY key = nullptr;
    Check(RegCreateKeyExW(HKEY_CURRENT_USER, kUninstallKey, 0, nullptr, 0, KEY_SET_VALUE, nullptr, &key, nullptr) == ERROR_SUCCESS, "Cannot register uninstall");
    auto set = [&](const wchar_t* name, const std::wstring& value) {
        const auto rc = RegSetValueExW(key, name, 0, REG_SZ, reinterpret_cast<const BYTE*>(value.c_str()), static_cast<DWORD>((value.size() + 1) * sizeof(wchar_t)));
        if (rc != ERROR_SUCCESS) { RegCloseKey(key); throw std::runtime_error("Cannot write uninstall registration"); }
    };
    const fs::path powershell = UserFolder(FOLDERID_System) / L"WindowsPowerShell/v1.0/powershell.exe";
    set(L"DisplayName", deskpal::kProductName);
    set(L"DisplayVersion", L"0.9.0-m9");
    set(L"Publisher", L"Laksa");
    set(L"InstallLocation", dir.wstring());
    set(L"DisplayIcon", (dir / L"deskpal-client.exe").wstring());
    set(L"UninstallString", L"\"" + powershell.wstring() + L"\" -NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File \"" + (dir / L"uninstall.ps1").wstring() + L"\"");
    DWORD one = 1;
    RegSetValueExW(key, L"NoModify", 0, REG_DWORD, reinterpret_cast<BYTE*>(&one), sizeof(one));
    RegSetValueExW(key, L"NoRepair", 0, REG_DWORD, reinterpret_cast<BYTE*>(&one), sizeof(one));
    RegCloseKey(key);
}
}

int WINAPI wWinMain(HINSTANCE, HINSTANCE, PWSTR, int) {
    const HRESULT com = CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);
    int argc = 0;
    wchar_t** argv = CommandLineToArgvW(GetCommandLineW(), &argc);
    bool extract = argv && argc == 3 && std::wstring(argv[1]) == L"--extract-only";
    int result = 0;
    try {
        Check(SUCCEEDED(com), "COM initialization failed");
        Check(argv && (argc == 1 || extract), "Unknown installer argument");
        if (extract) {
            Extract(fs::absolute(argv[2])); // Packaging smoke test; no registry or shortcuts.
        } else if (MessageBoxW(nullptr, L"Pasang untuk pengguna ini? Tutup client sebelum memasang.\nShortcut akan tersedia di Start Menu. Data pairing tetap disimpan.", deskpal::kProductName, MB_YESNO | MB_ICONQUESTION) == IDYES) {
            const fs::path dir = UserFolder(FOLDERID_LocalAppData) / L"Programs" / deskpal::kProductName;
            // Stage first; replacing the executable fails cleanly while the client is running.
            const fs::path stage = dir / L"setup-stage";
            Check(!fs::exists(stage), "Previous setup-stage remains; inspect it before retrying");
            try {
                Extract(stage);
                Check(MoveFileExW((stage / L"deskpal-client.exe").c_str(), (dir / L"deskpal-client.exe").c_str(), MOVEFILE_REPLACE_EXISTING) != 0, "Close the client before installing");
                for (const auto* name : {L"NOTICE.txt", L"uninstall.ps1"})
                    Check(MoveFileExW((stage / name).c_str(), (dir / name).c_str(), MOVEFILE_REPLACE_EXISTING) != 0, "Cannot update install files; retry setup");
                fs::remove(stage);
                Shortcut(dir);
                Register(dir);
            } catch (...) {
                for (const auto* name : {L"deskpal-client.exe", L"NOTICE.txt", L"uninstall.ps1"}) fs::remove(stage / name);
                if (fs::exists(stage)) fs::remove(stage);
                throw;
            }
            MessageBoxW(nullptr, L"Terpasang. Buka aplikasi dari Start Menu.\nHP dan laptop harus berada pada jaringan Wi-Fi yang sama.", deskpal::kProductName, MB_OK);
        }
    } catch (const std::exception& error) {
        if (!extract) MessageBoxA(nullptr, error.what(), "Setup", MB_OK | MB_ICONERROR);
        result = 1;
    }
    if (argv) LocalFree(argv);
    if (SUCCEEDED(com)) CoUninitialize();
    return result;
}
