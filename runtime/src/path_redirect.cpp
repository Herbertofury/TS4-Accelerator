#include "path_redirect.h"
#include "cache_policy.h"
#include "last_error.h"
#include "path_policy.h"
#include "readonly_open.h"
#include <MinHook.h>
#include <windows.h>

#include <algorithm>
#include <atomic>
#include <cwctype>
#include <filesystem>
#include <fstream>
#include <mutex>
#include <optional>
#include <string>

namespace {
using CreateFileWFn = decltype(&CreateFileW);
using CreateFileAFn = decltype(&CreateFileA);
using GetFileAttributesWFn = decltype(&GetFileAttributesW);
using GetFileAttributesExWFn = decltype(&GetFileAttributesExW);
using FindFirstFileWFn = decltype(&FindFirstFileW);
using FindFirstFileExWFn = decltype(&FindFirstFileExW);

CreateFileWFn RealCreateFileW = nullptr;
CreateFileAFn RealCreateFileA = nullptr;
GetFileAttributesWFn RealGetFileAttributesW = nullptr;
GetFileAttributesExWFn RealGetFileAttributesExW = nullptr;
FindFirstFileWFn RealFindFirstFileW = nullptr;
FindFirstFileExWFn RealFindFirstFileExW = nullptr;

std::wstring g_realMods;
std::wstring g_shadowMods;
std::wstring g_workspace;
std::wstring g_sessionId;
std::wstring g_gameBuildId;
HANDLE g_gameLeaseFile = INVALID_HANDLE_VALUE;
std::mutex g_logMutex;
bool g_hooksActive = false;
ts4accel::CachePolicyMode g_cachePolicyMode = ts4accel::CachePolicyMode::Observe;
std::atomic<std::uint64_t> g_generatedPackageOpens{0};
std::atomic<std::uint64_t> g_noBufferingSeen{0};
std::atomic<std::uint64_t> g_writeThroughSeen{0};
std::atomic<std::uint64_t> g_cacheFlagsNormalized{0};
std::atomic<std::uint64_t> g_cachePolicyRetries{0};
std::atomic<bool> g_loggedObservedCacheFlags{false};
std::atomic<bool> g_loggedNormalization{false};
std::atomic<bool> g_loggedRetry{false};
using ts4accel::RedirectedPath;

std::wstring ReadEnvironment(const wchar_t* name) {
    const DWORD required = GetEnvironmentVariableW(name, nullptr, 0);
    if (required == 0) {
        return {};
    }
    std::wstring value(required, L'\0');
    const DWORD written = GetEnvironmentVariableW(name, value.data(), required);
    if (written == 0 || written >= required) {
        return {};
    }
    value.resize(written);
    return value;
}

bool IsSafeSessionId(const std::wstring& value) {
    if (value.empty() || value.size() > 64) {
        return false;
    }
    return std::all_of(value.begin(), value.end(), [](wchar_t c) {
        return (c >= L'a' && c <= L'z') || (c >= L'A' && c <= L'Z') ||
               (c >= L'0' && c <= L'9') || c == L'_' || c == L'-';
    });
}

std::optional<std::wstring> AnsiToWide(LPCSTR value) {
    if (!value) {
        return std::nullopt;
    }
    const UINT codePage = AreFileApisANSI() ? CP_ACP : CP_OEMCP;
    const int required = MultiByteToWideChar(codePage, MB_ERR_INVALID_CHARS, value, -1, nullptr, 0);
    if (required <= 0) {
        return std::nullopt;
    }
    std::wstring result(static_cast<size_t>(required), L'\0');
    if (MultiByteToWideChar(codePage, MB_ERR_INVALID_CHARS, value, -1, result.data(), required) <= 0) {
        return std::nullopt;
    }
    if (!result.empty() && result.back() == L'\0') {
        result.pop_back();
    }
    return result;
}

std::optional<RedirectedPath> RedirectPath(LPCWSTR raw) {
    if (!raw) {
        return std::nullopt;
    }
    return ts4accel::ClassifyRedirectPath(raw, g_realMods, g_shadowMods);
}

void Log(const std::wstring& message) {
    if (g_workspace.empty()) {
        return;
    }
    std::lock_guard lock(g_logMutex);
    std::error_code ec;
    const auto logDir = std::filesystem::path(g_workspace) / L"logs";
    std::filesystem::create_directories(logDir, ec);
    std::wofstream stream(logDir / L"runtime.log", std::ios::app);
    if (stream) {
        stream << message << L'\n';
    }
}

HANDLE OpenReadOnlyRedirectedFile(
    const RedirectedPath& redirected,
    DWORD access,
    DWORD share,
    LPSECURITY_ATTRIBUTES security,
    DWORD creation,
    DWORD flags,
    HANDLE templateFile) {
    ts4accel::LastErrorState error;
    const auto decision = ts4accel::DecideGeneratedPackageCachePolicy(
        g_cachePolicyMode,
        redirected.generatedPackage,
        access,
        creation,
        flags);
    if (redirected.generatedPackage) {
        g_generatedPackageOpens.fetch_add(1, std::memory_order_relaxed);
    }
    if (decision.sawNoBuffering) {
        g_noBufferingSeen.fetch_add(1, std::memory_order_relaxed);
    }
    if (decision.sawWriteThrough) {
        g_writeThroughSeen.fetch_add(1, std::memory_order_relaxed);
    }
    // The benchmark consumer uses these bounded once-only diagnostics. Keep
    // their existing contract until a separately qualified exporter replaces
    // synchronous logging; the error guard isolates their Win32 side effects.
    if ((decision.sawNoBuffering || decision.sawWriteThrough) &&
        !g_loggedObservedCacheFlags.exchange(true, std::memory_order_relaxed)) {
        Log(L"Observed explicit no-buffering/write-through flags on a generated package open");
    }
    if (decision.changed) {
        g_cacheFlagsNormalized.fetch_add(1, std::memory_order_relaxed);
        if (!g_loggedNormalization.exchange(true, std::memory_order_relaxed)) {
            Log(L"Normalized explicit cache-bypass flags for immutable generated package reads");
        }
    }

    HANDLE result = error.Invoke([&]() {
        return RealCreateFileW(
            redirected.path.c_str(), access, share, security, creation,
            decision.effectiveFlags, templateFile);
    });
    if (result == INVALID_HANDLE_VALUE && decision.changed) {
        g_cachePolicyRetries.fetch_add(1, std::memory_order_relaxed);
        if (!g_loggedRetry.exchange(true, std::memory_order_relaxed)) {
            Log(L"Cache-policy open failed; retrying with the game's original CreateFile flags");
        }
        result = error.Invoke([&]() {
            return RealCreateFileW(
                redirected.path.c_str(), access, share, security, creation, flags, templateFile);
        });
    }
    return result;
}

HANDLE OpenRedirectedFile(
    const RedirectedPath& redirected,
    DWORD access,
    DWORD share,
    LPSECURITY_ATTRIBUTES security,
    DWORD creation,
    DWORD flags,
    HANDLE templateFile) {
    return ts4accel::GuardReadOnlyRedirectedOpen(access, creation, flags,
        [&]() {
            return OpenReadOnlyRedirectedFile(
                redirected, access, share, security, creation, flags, templateFile);
        },
        []() -> HANDLE {
            SetLastError(ERROR_ACCESS_DENIED);
            return INVALID_HANDLE_VALUE;
        });
}

HANDLE WINAPI HookCreateFileA(
    LPCSTR name,
    DWORD access,
    DWORD share,
    LPSECURITY_ATTRIBUTES security,
    DWORD creation,
    DWORD flags,
    HANDLE templateFile) {
    ts4accel::LastErrorState error;
    if (const auto wide = AnsiToWide(name)) {
        if (auto redirected = RedirectPath(wide->c_str())) {
            return error.Invoke([&]() {
                return OpenRedirectedFile(
                    *redirected, access, share, security, creation, flags, templateFile);
            });
        }
    }
    return error.Invoke([&]() {
        return RealCreateFileA(name, access, share, security, creation, flags, templateFile);
    });
}

HANDLE WINAPI HookCreateFileW(
    LPCWSTR name,
    DWORD access,
    DWORD share,
    LPSECURITY_ATTRIBUTES security,
    DWORD creation,
    DWORD flags,
    HANDLE templateFile) {
    ts4accel::LastErrorState error;
    if (auto redirected = RedirectPath(name)) {
        return error.Invoke([&]() {
            return OpenRedirectedFile(
                *redirected, access, share, security, creation, flags, templateFile);
        });
    }
    return error.Invoke([&]() {
        return RealCreateFileW(name, access, share, security, creation, flags, templateFile);
    });
}

DWORD WINAPI HookGetFileAttributesW(LPCWSTR name) {
    ts4accel::LastErrorState error;
    if (auto redirected = RedirectPath(name)) {
        return error.Invoke([&]() { return RealGetFileAttributesW(redirected->path.c_str()); });
    }
    return error.Invoke([&]() { return RealGetFileAttributesW(name); });
}

BOOL WINAPI HookGetFileAttributesExW(
    LPCWSTR name,
    GET_FILEEX_INFO_LEVELS level,
    LPVOID info) {
    ts4accel::LastErrorState error;
    if (auto redirected = RedirectPath(name)) {
        return error.Invoke([&]() {
            return RealGetFileAttributesExW(redirected->path.c_str(), level, info);
        });
    }
    return error.Invoke([&]() { return RealGetFileAttributesExW(name, level, info); });
}

HANDLE WINAPI HookFindFirstFileW(LPCWSTR pattern, LPWIN32_FIND_DATAW data) {
    ts4accel::LastErrorState error;
    if (auto redirected = RedirectPath(pattern)) {
        return error.Invoke([&]() { return RealFindFirstFileW(redirected->path.c_str(), data); });
    }
    return error.Invoke([&]() { return RealFindFirstFileW(pattern, data); });
}

HANDLE WINAPI HookFindFirstFileExW(
    LPCWSTR pattern,
    FINDEX_INFO_LEVELS level,
    LPVOID data,
    FINDEX_SEARCH_OPS operation,
    LPVOID filter,
    DWORD flags) {
    ts4accel::LastErrorState error;
    if (auto redirected = RedirectPath(pattern)) {
        const DWORD effectiveFlags = flags | FIND_FIRST_EX_LARGE_FETCH;
        HANDLE result = error.Invoke([&]() {
            return RealFindFirstFileExW(
                redirected->path.c_str(), level, data, operation, filter, effectiveFlags);
        });
        if (result == INVALID_HANDLE_VALUE && error.Result() == ERROR_INVALID_PARAMETER &&
            effectiveFlags != flags) {
            result = error.Invoke([&]() {
                return RealFindFirstFileExW(
                    redirected->path.c_str(), level, data, operation, filter, flags);
            });
        }
        return result;
    }
    return error.Invoke([&]() {
        return RealFindFirstFileExW(pattern, level, data, operation, filter, flags);
    });
}


template <typename T>
bool HookApi(const wchar_t* module, const char* name, void* detour, T* original) {
    const MH_STATUS status = MH_CreateHookApi(
        module, name, detour, reinterpret_cast<void**>(original));
    if (status != MH_OK) {
        Log(L"MinHook failed while creating an API hook");
        return false;
    }
    return true;
}
} // namespace

bool AcquireGameLease() {
    g_workspace = ReadEnvironment(L"TS4ACCEL_WORKSPACE");
    g_sessionId = ReadEnvironment(L"TS4ACCEL_SESSION_ID");
    g_gameBuildId = ReadEnvironment(L"TS4ACCEL_GAME_BUILD_ID");
    if (g_workspace.empty() || !IsSafeSessionId(g_sessionId)) {
        return false;
    }
    std::error_code ec;
    const auto stateDir = std::filesystem::path(g_workspace) / L"state";
    std::filesystem::create_directories(stateDir, ec);
    if (ec) {
        return false;
    }
    const auto leasePath = stateDir / L"game-running.lock";
    g_gameLeaseFile = CreateFileW(
        leasePath.c_str(),
        GENERIC_READ | GENERIC_WRITE,
        FILE_SHARE_READ | FILE_SHARE_WRITE,
        nullptr,
        OPEN_ALWAYS,
        FILE_ATTRIBUTE_NORMAL,
        nullptr);
    if (g_gameLeaseFile == INVALID_HANDLE_VALUE) {
        return false;
    }
    OVERLAPPED overlapped{};
    if (!LockFileEx(
            g_gameLeaseFile,
            LOCKFILE_EXCLUSIVE_LOCK | LOCKFILE_FAIL_IMMEDIATELY,
            0,
            MAXDWORD,
            MAXDWORD,
            &overlapped)) {
        CloseHandle(g_gameLeaseFile);
        g_gameLeaseFile = INVALID_HANDLE_VALUE;
        return false;
    }
    return true;
}

bool InstallPathRedirectHooks() {
    g_realMods = ts4accel::NormalizeRedirectComparisonPath(ReadEnvironment(L"TS4ACCEL_REAL_MODS"));
    g_shadowMods = ReadEnvironment(L"TS4ACCEL_SHADOW_MODS");
    g_workspace = ReadEnvironment(L"TS4ACCEL_WORKSPACE");
    g_sessionId = ReadEnvironment(L"TS4ACCEL_SESSION_ID");
    g_gameBuildId = ReadEnvironment(L"TS4ACCEL_GAME_BUILD_ID");
    g_cachePolicyMode = ts4accel::ParseCachePolicyMode(
        ReadEnvironment(L"TS4ACCEL_CACHE_POLICY"));

    if (g_realMods.empty() || g_shadowMods.empty() || g_workspace.empty() || !IsSafeSessionId(g_sessionId)) {
        Log(L"Missing accelerator environment variables; hooks disabled");
        return false;
    }
    const auto normalizedShadow = ts4accel::NormalizeRedirectComparisonPath(g_shadowMods);
    if (g_realMods == normalizedShadow || ts4accel::HasRedirectPrefixBoundary(normalizedShadow, g_realMods) ||
        ts4accel::HasRedirectPrefixBoundary(g_realMods, normalizedShadow)) {
        Log(L"Unsafe redirect configuration; hooks disabled");
        return false;
    }
    if (MH_Initialize() != MH_OK) {
        Log(L"MH_Initialize failed");
        return false;
    }

    bool ok = true;
    ok &= HookApi(L"kernel32.dll", "CreateFileW", reinterpret_cast<void*>(&HookCreateFileW), &RealCreateFileW);
    ok &= HookApi(L"kernel32.dll", "CreateFileA", reinterpret_cast<void*>(&HookCreateFileA), &RealCreateFileA);
    ok &= HookApi(L"kernel32.dll", "GetFileAttributesW", reinterpret_cast<void*>(&HookGetFileAttributesW), &RealGetFileAttributesW);
    ok &= HookApi(L"kernel32.dll", "GetFileAttributesExW", reinterpret_cast<void*>(&HookGetFileAttributesExW), &RealGetFileAttributesExW);
    ok &= HookApi(L"kernel32.dll", "FindFirstFileW", reinterpret_cast<void*>(&HookFindFirstFileW), &RealFindFirstFileW);
    ok &= HookApi(L"kernel32.dll", "FindFirstFileExW", reinterpret_cast<void*>(&HookFindFirstFileExW), &RealFindFirstFileExW);

    if (!ok || MH_EnableHook(MH_ALL_HOOKS) != MH_OK) {
        MH_DisableHook(MH_ALL_HOOKS);
        MH_Uninitialize();
        Log(L"Hook activation failed");
        return false;
    }
    g_hooksActive = true;
    switch (g_cachePolicyMode) {
    case ts4accel::CachePolicyMode::Off:
        Log(L"TS4 Accelerator package redirect active; generated-package cache policy off");
        break;
    case ts4accel::CachePolicyMode::Observe:
        Log(L"TS4 Accelerator package redirect active; generated-package cache policy observe-only");
        break;
    case ts4accel::CachePolicyMode::NormalizeReadOnly:
        Log(L"TS4 Accelerator package redirect active; generated-package cache policy normalize-with-retry");
        break;
    }
    return true;
}

void RemovePathRedirectHooks() {
    if (!g_hooksActive) {
        return;
    }
    MH_DisableHook(MH_ALL_HOOKS);
    MH_Uninitialize();
    g_hooksActive = false;
}

void WriteRuntimeStatus(bool ready, const wchar_t* message) {
    if (g_workspace.empty()) {
        g_workspace = ReadEnvironment(L"TS4ACCEL_WORKSPACE");
    }
    if (g_sessionId.empty()) {
        g_sessionId = ReadEnvironment(L"TS4ACCEL_SESSION_ID");
    }
    if (g_workspace.empty() || !IsSafeSessionId(g_sessionId)) {
        return;
    }

    std::error_code ec;
    const auto stateDir = std::filesystem::path(g_workspace) / L"state";
    std::filesystem::create_directories(stateDir, ec);
    if (ec) {
        return;
    }
    const std::wstring suffix = ready ? L".ready" : L".failed";
    const auto target = stateDir / (L"runtime-" + g_sessionId + suffix);
    const auto temp = stateDir / (L".runtime-" + g_sessionId + suffix + L".tmp");
    std::filesystem::remove(temp, ec);
    {
        std::wofstream stream(temp, std::ios::trunc);
        if (!stream) {
            return;
        }
        stream << (message ? message : L"") << L'\n';
        if (!g_gameBuildId.empty()) {
            stream << L"build=" << g_gameBuildId << L'\n';
        }
        stream.flush();
        if (!stream) {
            std::filesystem::remove(temp, ec);
            return;
        }
    }
    if (!MoveFileExW(
            temp.c_str(),
            target.c_str(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH)) {
        std::filesystem::remove(temp, ec);
        return;
    }
    Log(message ? message : L"runtime status changed");
}

