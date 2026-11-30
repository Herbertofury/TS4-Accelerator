// This is a disposable synthetic process, not a Sims 4 compatibility test.
// The parent owns cleanup; the child keeps the actual DLL loaded until exit,
// matching the runtime's explicit no-live-unload lifetime contract.
#include <windows.h>
#include <winver.h>

#include <algorithm>
#include <array>
#include <chrono>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <set>
#include <stdexcept>
#include <string>
#include <thread>
#include <vector>

namespace fs = std::filesystem;

namespace {
#define CHECK(condition) do { if (!(condition)) throw std::runtime_error(#condition); } while (false)

constexpr DWORD kSentinel = 0x12345678u;
constexpr char kRealConfig[] = "Priority 500\nPackedFile *.package\n# real original\n";
constexpr char kShadowConfig[] = "Priority 500\nPackedFile __ts4accel/*.package\n# shadow generated\n";
constexpr char kPackage[] = "DBPF synthetic fixture: generated package bytes, not game assets.\n";
constexpr char kOriginalPackage[] = "Original package must never be opened through the reserved redirect.\n";
constexpr char kUnrelated[] = "Original unrelated user content.\n";

class Handle {
public:
    explicit Handle(HANDLE value = INVALID_HANDLE_VALUE) : value_(value) {}
    ~Handle() { if (value_ && value_ != INVALID_HANDLE_VALUE) CloseHandle(value_); }
    Handle(const Handle&) = delete;
    Handle& operator=(const Handle&) = delete;
    HANDLE get() const { return value_; }
private:
    HANDLE value_;
};

void Write(const fs::path& path, const std::string& bytes) {
    fs::create_directories(path.parent_path());
    std::ofstream output(path, std::ios::binary | std::ios::trunc);
    CHECK(output.good());
    output.write(bytes.data(), static_cast<std::streamsize>(bytes.size()));
    CHECK(output.good());
}

std::string ReadHandle(HANDLE handle) {
    CHECK(handle != INVALID_HANDLE_VALUE && handle != nullptr);
    LARGE_INTEGER size{};
    CHECK(GetFileSizeEx(handle, &size));
    CHECK(size.QuadPart >= 0 && size.QuadPart < 1024 * 1024);
    std::string content(static_cast<std::size_t>(size.QuadPart), '\0');
    DWORD read = 0;
    CHECK(ReadFile(handle, content.data(), static_cast<DWORD>(content.size()), &read, nullptr));
    CHECK(read == content.size());
    return content;
}

std::string Read(const fs::path& path) {
    Handle handle(CreateFileW(path.c_str(), GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE,
        nullptr, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr));
    return ReadHandle(handle.get());
}

void Prepare(const fs::path& root) {
    Write(root / L"real" / L"Resource.cfg", kRealConfig);
    Write(root / L"real" / L"__ts4accel" / L"fixture.package", kOriginalPackage);
    Write(root / L"shadow" / L"Resource.cfg", kShadowConfig);
    Write(root / L"shadow" / L"__ts4accel" / L"fixture.package", kPackage);
    Write(root / L"shadow" / L"__ts4accel" / L"unicode-\u03a9.package", kPackage);
    Write(root / L"shadow" / L"__ts4accel" / L"note.txt", "not a package\n");
    Write(root / L"real" / L"unrelated.package", kUnrelated);
    Write(root / L"real" / L"script.ts4script", kUnrelated);
    Write(root / L"real" / L"nested" / L"Resource.cfg", kUnrelated);
    Write(root / L"real-extra" / L"Resource.cfg", kUnrelated);
    Write(root / L"shadow" / L"unrelated.package", "Must not redirect arbitrary package names.\n");
    fs::create_directories(root / L"workspace" / L"state");
}

std::wstring Quote(const std::wstring& value) {
    std::wstring result = L"\"";
    std::size_t slashes = 0;
    for (const wchar_t c : value) {
        if (c == L'\\') { ++slashes; continue; }
        result.append(slashes * (c == L'\"' ? 2 : 1), L'\\');
        if (c == L'\"') result.push_back(L'\\');
        result.push_back(c);
        slashes = 0;
    }
    result.append(slashes * 2, L'\\');
    result.push_back(L'\"');
    return result;
}

void CheckVersion(const fs::path& dll) {
    DWORD unused = 0;
    const DWORD size = GetFileVersionInfoSizeW(dll.c_str(), &unused);
    CHECK(size > 0);
    std::vector<unsigned char> bytes(size);
    CHECK(GetFileVersionInfoW(dll.c_str(), 0, size, bytes.data()));
    LPVOID value = nullptr;
    UINT valueBytes = 0;
    CHECK(VerQueryValueW(bytes.data(), L"\\", &value, &valueBytes));
    CHECK(valueBytes >= sizeof(VS_FIXEDFILEINFO));
    const auto& fixed = *static_cast<const VS_FIXEDFILEINFO*>(value);
    CHECK(fixed.dwSignature == 0xfeef04bdu);
    CHECK(HIWORD(fixed.dwFileVersionMS) == TS4ACCEL_EXPECTED_VERSION_MAJOR);
    CHECK(LOWORD(fixed.dwFileVersionMS) == TS4ACCEL_EXPECTED_VERSION_MINOR);
    CHECK(HIWORD(fixed.dwFileVersionLS) == TS4ACCEL_EXPECTED_VERSION_PATCH);
    CHECK(LOWORD(fixed.dwFileVersionLS) == 0);
    const std::string expected = TS4ACCEL_EXPECTED_VERSION;
    CHECK(((fixed.dwFileFlags & VS_FF_PRERELEASE) != 0) == (expected.find('-') != expected.npos));
    CHECK(VerQueryValueW(bytes.data(), L"\\StringFileInfo\\040904b0\\FileVersion", &value, &valueBytes));
    CHECK(valueBytes > 0);
    CHECK(std::wstring(static_cast<const wchar_t*>(value)) == std::wstring(expected.begin(), expected.end()));
}

void WaitForReady(const fs::path& workspace) {
    const auto deadline = std::chrono::steady_clock::now() + std::chrono::seconds(15);
    const auto ready = workspace / L"state" / L"runtime-native-fixture.ready";
    const auto failed = workspace / L"state" / L"runtime-native-fixture.failed";
    while (std::chrono::steady_clock::now() < deadline) {
        if (fs::exists(failed)) throw std::runtime_error("runtime reported failed initialization");
        if (fs::exists(ready)) {
            const auto content = Read(ready);
            CHECK(content.find("Physical shadow redirect active") != std::string::npos);
            CHECK(content.find("build=fixture-not-a-game") != std::string::npos);
            return;
        }
        std::this_thread::sleep_for(std::chrono::milliseconds(20));
    }
    throw std::runtime_error("runtime ready handshake timed out");
}

std::set<std::wstring> Enumerate(const fs::path& pattern, bool extended) {
    WIN32_FIND_DATAW data{};
    const HANDLE search = extended
        ? FindFirstFileExW(pattern.c_str(), FindExInfoBasic, &data, FindExSearchNameMatch, nullptr, 0)
        : FindFirstFileW(pattern.c_str(), &data);
    CHECK(search != INVALID_HANDLE_VALUE);
    std::set<std::wstring> names;
    do { names.insert(data.cFileName); } while (FindNextFileW(search, &data));
    const DWORD error = GetLastError();
    CHECK(FindClose(search));
    CHECK(error == ERROR_NO_MORE_FILES);
    return names;
}

void CheckNativeErrorsAndParameters(const fs::path& root) {
    const auto physical = root / L"shadow" / L"__ts4accel" / L"fixture.package";
    const auto redirected = root / L"real" / L"__ts4accel" / L"fixture.package";
    // Native APIs do not all document a meaningful error on success. Compare
    // the redirected call with the direct physical target under the same input.
    for (const DWORD access : std::array<DWORD, 3>{0, GENERIC_READ, FILE_READ_ATTRIBUTES}) {
        SetLastError(kSentinel);
        const HANDLE baseline = CreateFileW(physical.c_str(), access, FILE_SHARE_READ,
            nullptr, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr);
        const DWORD baselineError = GetLastError();
        CHECK(baseline != INVALID_HANDLE_VALUE);
        CHECK(CloseHandle(baseline));
        SetLastError(kSentinel);
        const HANDLE observed = CreateFileW(redirected.c_str(), access, FILE_SHARE_READ,
            nullptr, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr);
        const DWORD observedError = GetLastError();
        CHECK(observed != INVALID_HANDLE_VALUE);
        CHECK(CloseHandle(observed));
        CHECK(observedError == baselineError);
    }
    const auto missingPhysical = root / L"shadow" / L"__ts4accel" / L"missing.package";
    const auto missingRedirect = root / L"real" / L"__ts4accel" / L"missing.package";
    SetLastError(kSentinel);
    const HANDLE baseline = CreateFileW(missingPhysical.c_str(), GENERIC_READ, FILE_SHARE_READ,
        nullptr, OPEN_EXISTING, 0, nullptr);
    const DWORD expectedError = GetLastError();
    CHECK(baseline == INVALID_HANDLE_VALUE);
    SetLastError(kSentinel);
    const HANDLE observed = CreateFileW(missingRedirect.c_str(), GENERIC_READ, FILE_SHARE_READ,
        nullptr, OPEN_EXISTING, 0, nullptr);
    const DWORD observedError = GetLastError();
    CHECK(observed == INVALID_HANDLE_VALUE && observedError == expectedError);

    // Sharing and inheritable-handle settings must survive the detour.
    SECURITY_ATTRIBUTES security{sizeof(SECURITY_ATTRIBUTES), nullptr, TRUE};
    Handle exclusive(CreateFileW(redirected.c_str(), GENERIC_READ, 0, &security,
        OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr));
    CHECK(exclusive.get() != INVALID_HANDLE_VALUE);
    DWORD handleFlags = 0;
    CHECK(GetHandleInformation(exclusive.get(), &handleFlags));
    CHECK((handleFlags & HANDLE_FLAG_INHERIT) != 0);
    const HANDLE conflict = CreateFileW(physical.c_str(), GENERIC_READ, FILE_SHARE_READ,
        nullptr, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr);
    const DWORD sharingError = GetLastError();
    CHECK(conflict == INVALID_HANDLE_VALUE && sharingError == ERROR_SHARING_VIOLATION);
}

void CheckMappedRead(const fs::path& path) {
    Handle file(CreateFileW(path.c_str(), GENERIC_READ, FILE_SHARE_READ, nullptr,
        OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL | FILE_FLAG_RANDOM_ACCESS, nullptr));
    CHECK(file.get() != INVALID_HANDLE_VALUE);
    Handle mapping(CreateFileMappingW(file.get(), nullptr, PAGE_READONLY, 0, 0, nullptr));
    CHECK(mapping.get() != nullptr);
    const void* view = MapViewOfFile(mapping.get(), FILE_MAP_READ, 0, 0, 0);
    CHECK(view != nullptr);
    const std::string content(static_cast<const char*>(view), sizeof(kPackage) - 1);
    CHECK(UnmapViewOfFile(view));
    CHECK(content == kPackage);
}

void CheckDeniedWrites(const fs::path& root) {
    for (const auto relative : {L"Resource.cfg", L"__ts4accel\\fixture.package"}) {
        const auto path = root / L"real" / relative;
        for (const DWORD access : std::array<DWORD, 7>{GENERIC_WRITE, GENERIC_ALL, DELETE,
                 MAXIMUM_ALLOWED, FILE_WRITE_DATA, WRITE_DAC, WRITE_OWNER}) {
            const HANDLE handle = CreateFileW(path.c_str(), access, FILE_SHARE_READ,
                nullptr, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr);
            const DWORD error = GetLastError();
            CHECK(handle == INVALID_HANDLE_VALUE && error == ERROR_ACCESS_DENIED);
        }
        for (const DWORD creation : {CREATE_NEW, CREATE_ALWAYS, OPEN_ALWAYS, TRUNCATE_EXISTING}) {
            const HANDLE handle = CreateFileW(path.c_str(), GENERIC_READ, FILE_SHARE_READ,
                nullptr, creation, FILE_ATTRIBUTE_NORMAL, nullptr);
            const DWORD error = GetLastError();
            CHECK(handle == INVALID_HANDLE_VALUE && error == ERROR_ACCESS_DENIED);
        }
        const HANDLE deleting = CreateFileW(path.c_str(), GENERIC_READ, FILE_SHARE_READ,
            nullptr, OPEN_EXISTING, FILE_FLAG_DELETE_ON_CLOSE, nullptr);
        const DWORD error = GetLastError();
        CHECK(deleting == INVALID_HANDLE_VALUE && error == ERROR_ACCESS_DENIED);
    }
}

int Child(const fs::path& dll, const fs::path& root, const std::wstring& policy) {
    const auto real = root / L"real";
    const auto shadow = root / L"shadow";
    const auto workspace = root / L"workspace";
    CHECK(SetEnvironmentVariableW(L"TS4ACCEL_REAL_MODS", real.c_str()));
    CHECK(SetEnvironmentVariableW(L"TS4ACCEL_SHADOW_MODS", shadow.c_str()));
    CHECK(SetEnvironmentVariableW(L"TS4ACCEL_WORKSPACE", workspace.c_str()));
    CHECK(SetEnvironmentVariableW(L"TS4ACCEL_SESSION_ID", L"native-fixture"));
    CHECK(SetEnvironmentVariableW(L"TS4ACCEL_GAME_BUILD_ID", L"fixture-not-a-game"));
    CHECK(SetEnvironmentVariableW(L"TS4ACCEL_CACHE_POLICY", policy.c_str()));
    const auto missingSnapshot = workspace / L"no-snapshot.bin";
    CHECK(SetEnvironmentVariableW(L"TS4ACCEL_SNAPSHOT", missingSnapshot.c_str()));
    CHECK(LoadLibraryW(dll.c_str()) != nullptr);
    WaitForReady(workspace);

    CHECK(Read(real / L"Resource.cfg") == kShadowConfig);
    CHECK(Read(real / L"__ts4accel" / L"fixture.package") == kPackage);
    CHECK(Read(real / L"__ts4accel" / L"unicode-\u03a9.package") == kPackage);
    for (const auto path : {real / L"unrelated.package", real / L"script.ts4script",
             real / L"nested" / L"Resource.cfg", root / L"real-extra" / L"Resource.cfg"}) {
        CHECK(Read(path) == kUnrelated);
    }
    const std::set<std::wstring> expected{L"fixture.package", L"unicode-\u03a9.package"};
    CHECK(Enumerate(real / L"__ts4accel" / L"*.package", false) == expected);
    CHECK(Enumerate(real / L"__ts4accel" / L"*.package", true) == expected);
    CHECK(GetFileAttributesW((real / L"__ts4accel" / L"unicode-\u03a9.package").c_str()) != INVALID_FILE_ATTRIBUTES);
    WIN32_FILE_ATTRIBUTE_DATA attrs{};
    CHECK(GetFileAttributesExW((real / L"__ts4accel" / L"fixture.package").c_str(), GetFileExInfoStandard, &attrs));
    CHECK(attrs.nFileSizeHigh == 0 && attrs.nFileSizeLow == sizeof(kPackage) - 1);
    CheckMappedRead(real / L"__ts4accel" / L"fixture.package");
    CheckNativeErrorsAndParameters(root);
    CheckDeniedWrites(root);

    // Exercise the A entry point with a relative ASCII path independent of the
    // user's Windows profile name/code page. Relative paths deliberately pass
    // through, while an ANSI representation of the absolute path redirects.
    CHECK(SetCurrentDirectoryW(real.c_str()));
    Handle relative(CreateFileA("unrelated.package", GENERIC_READ, FILE_SHARE_READ,
        nullptr, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr));
    CHECK(ReadHandle(relative.get()) == kUnrelated);
    const auto absolute = (real / L"Resource.cfg").wstring();
    const UINT codePage = AreFileApisANSI() ? CP_ACP : CP_OEMCP;
    const bool utf8 = (codePage == CP_ACP ? GetACP() : GetOEMCP()) == CP_UTF8;
    const DWORD conversionFlags = utf8 ? WC_ERR_INVALID_CHARS : WC_NO_BEST_FIT_CHARS;
    BOOL usedDefault = FALSE;
    const int required = WideCharToMultiByte(codePage, conversionFlags,
        absolute.c_str(), -1, nullptr, 0, nullptr, utf8 ? nullptr : &usedDefault);
    CHECK(required > 0);
    std::string ansi(static_cast<std::size_t>(required), '\0');
    CHECK(WideCharToMultiByte(codePage, conversionFlags, absolute.c_str(), -1,
        ansi.data(), required, nullptr, utf8 ? nullptr : &usedDefault) > 0);
    if (!usedDefault) {
        Handle redirected(CreateFileA(ansi.c_str(), GENERIC_READ, FILE_SHARE_READ,
            nullptr, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr));
        CHECK(ReadHandle(redirected.get()) == kShadowConfig);
    }

    // Normalization is opt-in. A deliberately unaligned small read succeeds
    // only once our generated-package open has removed NO_BUFFERING.
    if (policy == L"normalize") {
        Handle buffered(CreateFileW((real / L"__ts4accel" / L"fixture.package").c_str(),
            GENERIC_READ, FILE_SHARE_READ, nullptr, OPEN_EXISTING,
            FILE_FLAG_NO_BUFFERING | FILE_FLAG_WRITE_THROUGH, nullptr));
        CHECK(ReadHandle(buffered.get()) == kPackage);
    }
    Handle writable(CreateFileW((real / L"user-note.txt").c_str(), GENERIC_WRITE, 0,
        nullptr, CREATE_NEW, FILE_ATTRIBUTE_NORMAL, nullptr));
    CHECK(writable.get() != INVALID_HANDLE_VALUE);
    DWORD written = 0;
    CHECK(WriteFile(writable.get(), "user", 4, &written, nullptr) && written == 4);
    std::cout << "Actual DLL fixture passed: ready handshake, redirects, enumeration, mapping, read-only guard, passthrough.\n";
    return 0;
}

int Parent(const fs::path& dll, const std::wstring& policy) {
    CheckVersion(dll);
    std::vector<wchar_t> buffer(32768);
    CHECK(GetTempPathW(static_cast<DWORD>(buffer.size()), buffer.data()) > 0);
    const auto root = fs::path(buffer.data()) / (L"ts4accel-native-" + std::to_wstring(GetCurrentProcessId()) +
        L"-" + std::to_wstring(GetTickCount64()));
    Prepare(root);
    const DWORD length = GetModuleFileNameW(nullptr, buffer.data(), static_cast<DWORD>(buffer.size()));
    CHECK(length > 0 && length < buffer.size());
    const std::wstring executable(buffer.data(), length);
    std::wstring command = Quote(executable) + L" --child " + Quote(fs::absolute(dll).wstring()) +
        L" " + Quote(root.wstring()) + L" " + Quote(policy);
    STARTUPINFOW startup{sizeof(STARTUPINFOW)};
    PROCESS_INFORMATION process{};
    CHECK(CreateProcessW(executable.c_str(), command.data(), nullptr, nullptr, FALSE,
        0, nullptr, nullptr, &startup, &process));
    Handle child(process.hProcess);
    Handle thread(process.hThread);
    const DWORD wait = WaitForSingleObject(child.get(), 30000);
    if (wait != WAIT_OBJECT_0) {
        std::wcerr << L"Fixture retained after child wait failure: " << root.wstring() << L'\n';
        if (!TerminateProcess(child.get(), 90)) {
            throw std::runtime_error("native fixture child wait failed; termination failed, child exit unconfirmed");
        }
        if (WaitForSingleObject(child.get(), 5000) != WAIT_OBJECT_0) {
            throw std::runtime_error("native fixture child wait failed; termination requested but exit unconfirmed");
        }
        throw std::runtime_error("native fixture child wait failed; disposable child terminated");
    }
    DWORD exit = 0;
    CHECK(GetExitCodeProcess(child.get(), &exit));
    if (exit != 0) {
        std::wcerr << L"Fixture retained for diagnosis: " << root.wstring() << L'\n';
        return static_cast<int>(exit);
    }
    // These reads run in the unhooked parent after the child exits. Prove that
    // the DLL's redirects and write guards did not mutate either source tree.
    CHECK(Read(root / L"real" / L"Resource.cfg") == kRealConfig);
    CHECK(Read(root / L"real" / L"__ts4accel" / L"fixture.package") == kOriginalPackage);
    CHECK(Read(root / L"shadow" / L"Resource.cfg") == kShadowConfig);
    CHECK(Read(root / L"shadow" / L"__ts4accel" / L"fixture.package") == kPackage);
    CHECK(Read(root / L"real" / L"unrelated.package") == kUnrelated);
    CHECK(Read(root / L"real" / L"user-note.txt") == "user");
    CHECK(!fs::exists(root / L"shadow" / L"user-note.txt"));
    fs::remove_all(root);
    return 0;
}
} // namespace

int wmain(int argc, wchar_t** argv) {
    try {
        if (argc == 5 && std::wstring(argv[1]) == L"--child") return Child(argv[2], argv[3], argv[4]);
        if (argc != 3) throw std::runtime_error("usage: native_runtime_tests <runtime.dll> <observe|normalize>");
        return Parent(argv[1], argv[2]);
    } catch (const std::exception& error) {
        std::cerr << "Native runtime test failed: " << error.what() << " (Win32 " << GetLastError() << ")\n";
        return 1;
    }
}
