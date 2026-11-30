// Exercise the production detour bodies directly. Originals are deterministic
// test functions, so retry/error/parameter contracts do not depend on a specific
// filesystem's incidental successful-call LastError behavior. The separate
// native host test loads the actual DLL and exercises real MinHook trampolines.
#include "../src/path_redirect.cpp"

#include <array>
#include <iostream>
#include <stdexcept>
#include <thread>
#include <vector>

namespace {
#define CHECK(condition) do { if (!(condition)) throw std::runtime_error(#condition); } while (false)

constexpr DWORD kIncoming = 0x12345678u;
constexpr DWORD kChanged = 0x34567890u;

struct Outcome {
    bool fail = false;
    bool setError = false;
    DWORD error = kChanged;
};
struct Call {
    std::wstring path;
    bool nullPath = false;
    bool ansi = false;
    DWORD incoming = 0;
    DWORD access = 0;
    DWORD share = 0;
    LPSECURITY_ATTRIBUTES security = nullptr;
    DWORD creation = 0;
    DWORD flags = 0;
    HANDLE templateFile = nullptr;
    LPVOID data = nullptr;
    int level = 0;
    FINDEX_SEARCH_OPS operation = FindExSearchNameMatch;
    LPVOID filter = nullptr;
};
thread_local std::vector<Call> calls;
thread_local std::vector<Outcome> outcomes;

Outcome Record(Call call) {
    const auto index = calls.size();
    calls.push_back(std::move(call));
    CHECK(index < outcomes.size());
    const auto outcome = outcomes[index];
    // Allocation in the recorder is deliberately outside the API contract.
    SetLastError(outcome.setError ? outcome.error : calls.back().incoming);
    return outcome;
}

HANDLE SuccessHandle() { return reinterpret_cast<HANDLE>(std::uintptr_t{0x1234}); }

HANDLE WINAPI StubCreateFileW(LPCWSTR path, DWORD access, DWORD share,
    LPSECURITY_ATTRIBUTES security, DWORD creation, DWORD flags, HANDLE templ) {
    const DWORD incoming = GetLastError();
    Call call{path ? path : L"", !path, false, incoming, access, share, security,
        creation, flags, templ};
    return Record(std::move(call)).fail ? INVALID_HANDLE_VALUE : SuccessHandle();
}
HANDLE WINAPI StubCreateFileA(LPCSTR path, DWORD access, DWORD share,
    LPSECURITY_ATTRIBUTES security, DWORD creation, DWORD flags, HANDLE templ) {
    const DWORD incoming = GetLastError();
    std::wstring wide;
    if (path) while (*path) wide.push_back(static_cast<unsigned char>(*path++));
    Call call{std::move(wide), !path, true, incoming, access, share, security,
        creation, flags, templ};
    return Record(std::move(call)).fail ? INVALID_HANDLE_VALUE : SuccessHandle();
}
DWORD WINAPI StubAttributes(LPCWSTR path) {
    const DWORD incoming = GetLastError();
    return Record(Call{path ? path : L"", !path, false, incoming}).fail
        ? INVALID_FILE_ATTRIBUTES : FILE_ATTRIBUTE_ARCHIVE;
}
BOOL WINAPI StubAttributesEx(LPCWSTR path, GET_FILEEX_INFO_LEVELS level, LPVOID data) {
    const DWORD incoming = GetLastError();
    Call call{path ? path : L"", !path, false, incoming};
    call.level = level;
    call.data = data;
    return Record(std::move(call)).fail ? FALSE : TRUE;
}
HANDLE WINAPI StubFind(LPCWSTR path, LPWIN32_FIND_DATAW data) {
    const DWORD incoming = GetLastError();
    Call call{path ? path : L"", !path, false, incoming};
    call.data = data;
    return Record(std::move(call)).fail ? INVALID_HANDLE_VALUE : SuccessHandle();
}
HANDLE WINAPI StubFindEx(LPCWSTR path, FINDEX_INFO_LEVELS level, LPVOID data,
    FINDEX_SEARCH_OPS operation, LPVOID filter, DWORD flags) {
    const DWORD incoming = GetLastError();
    Call call{path ? path : L"", !path, false, incoming};
    call.level = level;
    call.data = data;
    call.operation = operation;
    call.filter = filter;
    call.flags = flags;
    return Record(std::move(call)).fail ? INVALID_HANDLE_VALUE : SuccessHandle();
}

template <typename Operation>
auto Invoke(Operation&& operation, std::vector<Outcome> expected,
    DWORD incoming = kIncoming) {
    calls.clear();
    outcomes = std::move(expected);
    SetLastError(incoming);
    const auto result = operation();
    const DWORD actualError = GetLastError();
    CHECK(calls.size() == outcomes.size());
    const auto final = outcomes.back();
    CHECK(actualError == (final.setError ? final.error : incoming));
    for (const auto& call : calls) CHECK(call.incoming == incoming);
    return result;
}

void TestEveryHook() {
    SECURITY_ATTRIBUTES security{sizeof(SECURITY_ATTRIBUTES), nullptr, TRUE};
    const HANDLE templ = reinterpret_cast<HANDLE>(std::uintptr_t{0x9876});
    constexpr DWORD share = FILE_SHARE_READ | FILE_SHARE_DELETE;
    constexpr DWORD flags = FILE_ATTRIBUTE_NORMAL | FILE_FLAG_OVERLAPPED;
    WIN32_FIND_DATAW findData{};
    WIN32_FILE_ATTRIBUTE_DATA attributes{};
    int filter = 7;
    for (const bool redirect : {false, true}) {
        const std::wstring input = redirect ? L"C:\\Mods\\__ts4accel\\a.package" : L"C:\\Other\\a.package";
        const std::wstring expected = redirect ? L"D:\\Shadow\\__ts4accel\\a.package" : input;
        const std::string ansi(input.begin(), input.end());
        for (const auto outcome : {Outcome{}, Outcome{false, true, 0}, Outcome{false, true, kChanged},
                 Outcome{true, true, ERROR_SHARING_VIOLATION}}) {
            const HANDLE expectedHandle = outcome.fail ? INVALID_HANDLE_VALUE : SuccessHandle();
            CHECK(Invoke([&] { return HookCreateFileW(input.c_str(), GENERIC_READ,
                share, &security, OPEN_EXISTING, flags, templ); }, {outcome}) == expectedHandle);
            CHECK(calls[0].path == expected);
            CHECK(calls[0].access == GENERIC_READ && calls[0].share == share);
            CHECK(calls[0].security == &security && calls[0].creation == OPEN_EXISTING);
            CHECK(calls[0].flags == flags && calls[0].templateFile == templ);
            CHECK(Invoke([&] { return HookCreateFileA(ansi.c_str(), GENERIC_READ,
                share, &security, OPEN_EXISTING, flags, templ); }, {outcome}) == expectedHandle);
            CHECK(calls[0].path == expected && calls[0].ansi == !redirect);
            CHECK(calls[0].access == GENERIC_READ && calls[0].share == share);
            CHECK(calls[0].security == &security && calls[0].creation == OPEN_EXISTING);
            CHECK(calls[0].flags == flags && calls[0].templateFile == templ);

            CHECK(Invoke([&] { return HookGetFileAttributesW(input.c_str()); }, {outcome}) ==
                (outcome.fail ? INVALID_FILE_ATTRIBUTES : FILE_ATTRIBUTE_ARCHIVE));
            CHECK(calls[0].path == expected);
            CHECK(Invoke([&] { return HookGetFileAttributesExW(input.c_str(),
                GetFileExInfoStandard, &attributes); }, {outcome}) == (outcome.fail ? FALSE : TRUE));
            CHECK(calls[0].path == expected && calls[0].data == &attributes);
            CHECK(calls[0].level == GetFileExInfoStandard);
            CHECK(Invoke([&] { return HookFindFirstFileW(input.c_str(), &findData); }, {outcome}) == expectedHandle);
            CHECK(calls[0].path == expected && calls[0].data == &findData);
            CHECK(Invoke([&] { return HookFindFirstFileExW(input.c_str(), FindExInfoBasic,
                &findData, FindExSearchLimitToDirectories, &filter, FIND_FIRST_EX_CASE_SENSITIVE); },
                {outcome}) == expectedHandle);
            CHECK(calls[0].path == expected && calls[0].data == &findData);
            CHECK(calls[0].level == FindExInfoBasic && calls[0].filter == &filter);
            CHECK(calls[0].operation == FindExSearchLimitToDirectories);
            CHECK(calls[0].flags == (FIND_FIRST_EX_CASE_SENSITIVE |
                (redirect ? FIND_FIRST_EX_LARGE_FETCH : 0u)));
        }
    }
    CHECK(Invoke([] { return HookCreateFileA(nullptr, GENERIC_READ, 0, nullptr,
        OPEN_EXISTING, 0, nullptr); }, {{true, true, ERROR_INVALID_NAME}}) == INVALID_HANDLE_VALUE);
    CHECK(calls[0].nullPath && calls[0].ansi);
    CHECK(Invoke([] { return HookCreateFileW(nullptr, GENERIC_READ, 0, nullptr,
        OPEN_EXISTING, 0, nullptr); }, {{true, true, ERROR_INVALID_NAME}}) == INVALID_HANDLE_VALUE);
    CHECK(calls[0].nullPath);
}

void TestRetryContracts() {
    constexpr DWORD flags = FILE_ATTRIBUTE_NORMAL | FILE_FLAG_NO_BUFFERING | FILE_FLAG_WRITE_THROUGH;
    g_cachePolicyMode = ts4accel::CachePolicyMode::NormalizeReadOnly;
    for (const bool ansi : {false, true}) {
        for (const auto final : {Outcome{}, Outcome{false, true, 0}, Outcome{false, true, kChanged},
                 Outcome{true, true, ERROR_ACCESS_DENIED}}) {
            const auto result = Invoke([&] {
                return ansi
                    ? HookCreateFileA("C:\\Mods\\__ts4accel\\a.package", GENERIC_READ,
                        FILE_SHARE_READ, nullptr, OPEN_EXISTING, flags, nullptr)
                    : HookCreateFileW(L"C:\\Mods\\__ts4accel\\a.package", GENERIC_READ,
                        FILE_SHARE_READ, nullptr, OPEN_EXISTING, flags, nullptr);
            }, {{true, true, ERROR_INVALID_PARAMETER}, final});
            CHECK(result == (final.fail ? INVALID_HANDLE_VALUE : SuccessHandle()));
            CHECK(calls[0].flags == FILE_ATTRIBUTE_NORMAL && calls[1].flags == flags);
            CHECK(calls[0].path == calls[1].path);
        }
    }
    g_cachePolicyMode = ts4accel::CachePolicyMode::Observe;
    Invoke([&] { return HookCreateFileW(L"C:\\Mods\\__ts4accel\\a.package",
        GENERIC_READ, 0, nullptr, OPEN_EXISTING, flags, nullptr); },
        {{true, true, ERROR_INVALID_PARAMETER}});
    CHECK(calls[0].flags == flags);

    WIN32_FIND_DATAW data{};
    for (const auto final : {Outcome{}, Outcome{true, true, ERROR_FILE_NOT_FOUND}}) {
        Invoke([&] { return HookFindFirstFileExW(L"C:\\Mods\\__ts4accel\\*.package",
            FindExInfoBasic, &data, FindExSearchNameMatch, nullptr, 0); },
            {{true, true, ERROR_INVALID_PARAMETER}, final});
        CHECK(calls[0].flags == FIND_FIRST_EX_LARGE_FETCH && calls[1].flags == 0);
    }
    // A caller-supplied flag is never retried unchanged; unrelated errors do not retry.
    Invoke([&] { return HookFindFirstFileExW(L"C:\\Mods\\__ts4accel\\*.package",
        FindExInfoBasic, &data, FindExSearchNameMatch, nullptr, FIND_FIRST_EX_LARGE_FETCH); },
        {{true, true, ERROR_INVALID_PARAMETER}});
    Invoke([&] { return HookFindFirstFileExW(L"C:\\Mods\\__ts4accel\\*.package",
        FindExInfoBasic, &data, FindExSearchNameMatch, nullptr, 0); },
        {{true, true, ERROR_ACCESS_DENIED}});
    Invoke([&] { return HookFindFirstFileExW(L"C:\\Other\\*.package",
        FindExInfoBasic, &data, FindExSearchNameMatch, nullptr, 0); },
        {{true, true, ERROR_INVALID_PARAMETER}});
}

void TestDiagnosticSideEffects() {
    std::array<wchar_t, 32768> temp{};
    CHECK(GetTempPathW(static_cast<DWORD>(temp.size()), temp.data()) > 0);
    const auto workspace = std::filesystem::path(temp.data()) /
        (L"ts4accel-contract-no-io-" + std::to_wstring(GetCurrentProcessId()) +
         L"-" + std::to_wstring(GetTickCount64()));
    CHECK(!std::filesystem::exists(workspace));
    g_workspace = workspace.wstring();
    g_cachePolicyMode = ts4accel::CachePolicyMode::NormalizeReadOnly;
    g_loggedObservedCacheFlags = false;
    g_loggedNormalization = false;
    g_loggedRetry = false;
    // Unrelated opens and denied writes must not create diagnostic files.
    Invoke([] { return HookCreateFileW(L"C:\\Other\\a.package", GENERIC_READ,
        FILE_SHARE_READ, nullptr, OPEN_EXISTING,
        FILE_FLAG_NO_BUFFERING | FILE_FLAG_WRITE_THROUGH, nullptr); }, {Outcome{}});
    CHECK(HookCreateFileW(L"C:\\Mods\\Resource.cfg", GENERIC_WRITE, 0, nullptr,
        OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr) == INVALID_HANDLE_VALUE);
    CHECK(!std::filesystem::exists(workspace));
    Invoke([] { return HookCreateFileW(L"C:\\Mods\\__ts4accel\\a.package", GENERIC_READ,
        FILE_SHARE_READ, nullptr, OPEN_EXISTING,
        FILE_FLAG_NO_BUFFERING | FILE_FLAG_WRITE_THROUGH, nullptr); },
        {{true, true, ERROR_INVALID_PARAMETER}, Outcome{}});
    // Repeating the same conditions must not duplicate the first-use log.
    Invoke([] { return HookCreateFileW(L"C:\\Mods\\__ts4accel\\a.package", GENERIC_READ,
        FILE_SHARE_READ, nullptr, OPEN_EXISTING,
        FILE_FLAG_NO_BUFFERING | FILE_FLAG_WRITE_THROUGH, nullptr); },
        {{true, true, ERROR_INVALID_PARAMETER}, Outcome{}});
    g_workspace.clear();
    g_cachePolicyMode = ts4accel::CachePolicyMode::Observe;
    {
        std::wifstream log(workspace / L"logs" / L"runtime.log");
        CHECK(log.good());
        std::wstring line;
        std::vector<std::wstring> lines;
        while (std::getline(log, line)) lines.push_back(line);
        CHECK(lines.size() == 3);
        CHECK(lines[0].find(L"Observed explicit no-buffering/write-through") != line.npos);
        CHECK(lines[1].find(L"Normalized explicit cache-bypass flags") != line.npos);
        CHECK(lines[2].find(L"retrying with the game's original CreateFile flags") != line.npos);
    }
    std::filesystem::remove_all(workspace);
}

void TestDenyDoesNotCallOriginal() {
    for (const DWORD access : std::array<DWORD, 8>{GENERIC_WRITE, GENERIC_ALL, DELETE, MAXIMUM_ALLOWED,
             FILE_WRITE_DATA, FILE_APPEND_DATA, WRITE_DAC, WRITE_OWNER}) {
        calls.clear();
        outcomes.clear();
        SetLastError(kIncoming);
        const HANDLE handle = HookCreateFileW(L"C:\\Mods\\Resource.cfg", access,
            FILE_SHARE_READ, nullptr, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr);
        const DWORD error = GetLastError();
        CHECK(handle == INVALID_HANDLE_VALUE && error == ERROR_ACCESS_DENIED && calls.empty());
    }
    for (const DWORD creation : {CREATE_NEW, CREATE_ALWAYS, OPEN_ALWAYS, TRUNCATE_EXISTING}) {
        SetLastError(kIncoming);
        const HANDLE handle = HookCreateFileA("C:\\Mods\\__ts4accel\\a.package", GENERIC_READ,
            FILE_SHARE_READ, nullptr, creation, FILE_ATTRIBUTE_NORMAL, nullptr);
        const DWORD error = GetLastError();
        CHECK(handle == INVALID_HANDLE_VALUE && error == ERROR_ACCESS_DENIED && calls.empty());
    }
}

void TestCleanupAndThreadIsolation() {
    struct Cleanup { ~Cleanup() { SetLastError(ERROR_NOT_ENOUGH_MEMORY); } };
    SetLastError(kIncoming);
    {
        ts4accel::LastErrorState state;
        Cleanup cleanup;
        SetLastError(ERROR_INVALID_DATA);
        CHECK(state.Invoke([] { CHECK(GetLastError() == kIncoming); SetLastError(kChanged); return 9; }) == 9);
    }
    CHECK(GetLastError() == kChanged);
    std::atomic<unsigned> failures{0};
    std::vector<std::thread> threads;
    for (unsigned thread = 0; thread < 4; ++thread) {
        threads.emplace_back([&, thread] {
            try {
                for (unsigned iteration = 0; iteration < 1000; ++iteration) {
                    Invoke([] { return HookGetFileAttributesW(L"C:\\Mods\\Resource.cfg"); },
                        {Outcome{}}, kIncoming + thread);
                    CHECK(calls[0].path == L"D:\\Shadow\\resource.cfg");
                }
            } catch (...) { ++failures; }
        });
    }
    for (auto& thread : threads) thread.join();
    CHECK(failures == 0);
}
} // namespace

int main() {
    try {
        RealCreateFileW = StubCreateFileW;
        RealCreateFileA = StubCreateFileA;
        RealGetFileAttributesW = StubAttributes;
        RealGetFileAttributesExW = StubAttributesEx;
        RealFindFirstFileW = StubFind;
        RealFindFirstFileExW = StubFindEx;
        g_realMods = L"c:\\mods";
        g_shadowMods = L"D:\\Shadow";
        TestEveryHook();
        TestRetryContracts();
        TestDiagnosticSideEffects();
        TestDenyDoesNotCallOriginal();
        TestCleanupAndThreadIsolation();
        std::cout << "Production detour contracts passed, including 4000 concurrent calls.\n";
        return 0;
    } catch (const std::exception& error) {
        std::cerr << "Hook contract failure: " << error.what() << '\n';
        return 1;
    }
}
