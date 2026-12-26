#include "net/Discovery.h"

#include <winsock2.h>
#include <windows.h>
#include <windns.h>
#include <ws2tcpip.h>

#include <algorithm>
#include <chrono>
#include <condition_variable>
#include <mutex>
#include <set>
#include <thread>

namespace deskpal {

namespace {

constexpr wchar_t kServiceQuery[] = L"_deskpal._tcp.local";

std::string Utf8(const wchar_t* s) {
    if (!s) return {};
    int n = WideCharToMultiByte(CP_UTF8, 0, s, -1, nullptr, 0, nullptr, nullptr);
    std::string out(n > 0 ? n - 1 : 0, '\0');
    if (n > 1) WideCharToMultiByte(CP_UTF8, 0, s, -1, out.data(), n, nullptr, nullptr);
    return out;
}

struct BrowseState {
    std::mutex mutex;
    std::set<std::wstring> instances;
};

VOID WINAPI OnBrowse(DWORD status, PVOID context, PDNS_RECORD records) {
    auto* state = static_cast<BrowseState*>(context);
    if (status == ERROR_SUCCESS) {
        std::lock_guard lock(state->mutex);
        for (PDNS_RECORD r = records; r; r = r->pNext) {
            if (r->wType == DNS_TYPE_PTR && r->Data.PTR.pNameHost) state->instances.insert(r->Data.PTR.pNameHost);
        }
    }
    if (records) DnsRecordListFree(records, DnsFreeRecordList);
}

struct ResolveState {
    std::mutex mutex;
    std::condition_variable done;
    bool finished = false;
    DiscoveredPhone phone;
    bool ok = false;
};

VOID WINAPI OnResolve(DWORD status, PVOID context, PDNS_SERVICE_INSTANCE instance) {
    auto* state = static_cast<ResolveState*>(context);
    {
        std::lock_guard lock(state->mutex);
        if (status == ERROR_SUCCESS && instance) {
            DiscoveredPhone& p = state->phone;
            p.instance = Utf8(instance->pszInstanceName);
            p.port = instance->wPort;
            if (instance->ip4Address) {
                char text[INET_ADDRSTRLEN] = {};
                in_addr a{};
                a.S_un.S_addr = *instance->ip4Address;
                inet_ntop(AF_INET, &a, text, sizeof(text));
                p.host = text;
            } else {
                p.host = Utf8(instance->pszHostName);  // *.local, resolved by Windows' mDNS resolver
            }
            for (DWORD i = 0; i < instance->dwPropertyCount; ++i) {
                const std::string key = Utf8(instance->keys[i]);
                const std::string value = Utf8(instance->values[i]);
                if (key == "name") p.name = value;
                else if (key == "id") p.id = value;
                else if (key == "fp") p.fpPrefix = value;
                else if (key == "proto") p.proto = std::atoi(value.c_str());
            }
            state->ok = !p.host.empty() && p.port != 0;
        }
        state->finished = true;
    }
    if (instance) DnsServiceFreeInstance(instance);
    state->done.notify_all();
}

bool Resolve(const std::wstring& instance, DiscoveredPhone& out) {
    // Shared with the callback, which may still run after a cancel; never freed early.
    auto* state = new ResolveState();
    DNS_SERVICE_RESOLVE_REQUEST request{};
    request.Version = DNS_QUERY_REQUEST_VERSION1;
    request.QueryName = const_cast<PWSTR>(instance.c_str());
    request.pResolveCompletionCallback = &OnResolve;
    request.pQueryContext = state;
    DNS_SERVICE_CANCEL cancel{};
    if (DnsServiceResolve(&request, &cancel) != DNS_REQUEST_PENDING) {
        delete state;
        return false;
    }
    std::unique_lock lock(state->mutex);
    if (!state->done.wait_for(lock, std::chrono::milliseconds(2000), [&] { return state->finished; })) {
        lock.unlock();
        DnsServiceResolveCancel(&cancel);  // the callback still fires (with a cancel status)
        lock.lock();
        state->done.wait_for(lock, std::chrono::milliseconds(500), [&] { return state->finished; });
        if (!state->finished) return false;  // leak rather than risk a late callback on freed memory
    }
    const bool ok = state->ok;
    if (ok) out = state->phone;
    lock.unlock();
    delete state;
    return ok;
}

}  // namespace

std::vector<DiscoveredPhone> DiscoverPhones(int timeoutMs, std::string& error) {
    static BrowseState state;  // the browse callback may fire until the cancel completes
    {
        std::lock_guard lock(state.mutex);
        state.instances.clear();
    }
    DNS_SERVICE_BROWSE_REQUEST request{};
    request.Version = DNS_QUERY_REQUEST_VERSION1;
    request.QueryName = kServiceQuery;
    request.pBrowseCallback = &OnBrowse;
    request.pQueryContext = &state;
    DNS_SERVICE_CANCEL cancel{};
    const DNS_STATUS status = DnsServiceBrowse(&request, &cancel);
    if (status != DNS_REQUEST_PENDING) {
        error = "DNS-SD browse failed (" + std::to_string(status) + ")";
        return {};
    }
    std::this_thread::sleep_for(std::chrono::milliseconds(timeoutMs));
    DnsServiceBrowseCancel(&cancel);

    std::set<std::wstring> instances;
    {
        std::lock_guard lock(state.mutex);
        instances = state.instances;
    }
    std::vector<DiscoveredPhone> phones;
    for (const auto& instance : instances) {
        DiscoveredPhone p;
        if (Resolve(instance, p)) {
            if (p.name.empty()) p.name = p.instance;
            phones.push_back(std::move(p));
        }
    }
    return phones;
}

}  // namespace deskpal
