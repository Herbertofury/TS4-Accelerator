// Our own AMD64 executable and package corpus exercise the actual Rust launcher.
// They do not contain vendor code or establish Sims 4 compatibility.
#include <windows.h>

#include <algorithm>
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
constexpr char kOriginalConfig[] = "Priority 500\nPackedFile *.package\n";
constexpr char kGeneratedConfig[] =
    "Priority 500\r\nPackedFile __TS4Accel/P0000000500/00000000_shard.package\r\n";
// Resource.cfg uses forward slashes, but a filesystem path beneath the
// launcher's verbatim canonical root must use native Windows separators.
// ClassifyRedirectPath intentionally declines verbatim paths containing '/'.
constexpr wchar_t kGeneratedRelative[] = L"__TS4Accel\\P0000000500\\00000000_shard.package";
constexpr char kUnrelated[] = "Original unrelated fixture file.\n";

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

std::string Read(const fs::path& path) {
    Handle file(CreateFileW(path.c_str(), GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE,
        nullptr, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr));
    CHECK(file.get() != INVALID_HANDLE_VALUE);
    LARGE_INTEGER size{};
    CHECK(GetFileSizeEx(file.get(), &size));
    CHECK(size.QuadPart >= 0 && size.QuadPart <= 4 * 1024 * 1024);
    std::string bytes(static_cast<std::size_t>(size.QuadPart), '\0');
    DWORD read = 0;
    CHECK(ReadFile(file.get(), bytes.data(), static_cast<DWORD>(bytes.size()), &read, nullptr));
    CHECK(read == bytes.size());
    return bytes;
}

#ifdef TS4ACCEL_FIXTURE_GAME
std::wstring Environment(const wchar_t* name) {
    const DWORD needed = GetEnvironmentVariableW(name, nullptr, 0);
    CHECK(needed > 1);
    std::wstring value(needed, L'\0');
    const DWORD copied = GetEnvironmentVariableW(name, value.data(), needed);
    CHECK(copied == needed - 1);
    value.resize(copied);
    return value;
}

void CheckBody(const fs::path& root) {
    // This is the first application-body operation, before reading test content.
    CHECK(GetModuleHandleW(L"ts4accel_runtime.dll") != nullptr);
    const auto session = Environment(L"TS4ACCEL_SESSION_ID");
    const fs::path workspace(Environment(L"TS4ACCEL_WORKSPACE"));
    const auto ready = workspace / L"state" / (L"runtime-" + session + L".ready");
    const auto status = Read(ready);
    CHECK(status.find("Physical shadow redirect active") != std::string::npos);
    CHECK(status.find("build=unknown-") != std::string::npos);
    CHECK(!fs::exists(workspace / L"state" / (L"runtime-" + session + L".failed")));
    CHECK(Environment(L"TS4ACCEL_CACHE_POLICY") == L"observe");

    // Use the launcher's canonical paths, while proving they identify our
    // fixture. A runner's TEMP may contain an 8.3 alias; alias expansion is not
    // part of this lexical redirect contract.
    const fs::path mods(Environment(L"TS4ACCEL_REAL_MODS"));
    const fs::path shadow(Environment(L"TS4ACCEL_SHADOW_MODS"));
    CHECK(fs::equivalent(mods, root / L"UserData" / L"Mods"));
    CHECK(fs::equivalent(shadow, workspace / L"shadow" / L"Mods"));
    CHECK(Read(mods / L"Resource.cfg") == kGeneratedConfig);
    CHECK(Read(shadow / L"Resource.cfg") == kGeneratedConfig);
    const auto generated = Read(shadow / kGeneratedRelative);
    CHECK(generated.size() >= 96 && generated.substr(0, 4) == "DBPF");
    CHECK(Read(mods / kGeneratedRelative) == generated);
    CHECK(Read(mods / L"one.package") == Read(root / L"input.package"));
    CHECK(Read(mods / L"unrelated.txt") == kUnrelated);

    WIN32_FIND_DATAW data{};
    const auto pattern = mods / L"__TS4Accel" / L"P0000000500" / L"*.package";
    const HANDLE search = FindFirstFileW(pattern.c_str(), &data);
    CHECK(search != INVALID_HANDLE_VALUE);
    std::set<std::wstring> names;
    do { names.insert(data.cFileName); } while (FindNextFileW(search, &data));
    const DWORD findError = GetLastError();
    CHECK(FindClose(search));
    CHECK(findError == ERROR_NO_MORE_FILES);
    CHECK(names == std::set<std::wstring>{L"00000000_shard.package"});

    Handle file(CreateFileW((mods / kGeneratedRelative).c_str(), GENERIC_READ, FILE_SHARE_READ,
        nullptr, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr));
    CHECK(file.get() != INVALID_HANDLE_VALUE);
    Handle mapping(CreateFileMappingW(file.get(), nullptr, PAGE_READONLY, 0, 0, nullptr));
    CHECK(mapping.get() != nullptr);
    const void* view = MapViewOfFile(mapping.get(), FILE_MAP_READ, 0, 0, 0);
    CHECK(view != nullptr);
    const bool matching = std::equal(generated.begin(), generated.end(), static_cast<const char*>(view));
    CHECK(UnmapViewOfFile(view));
    CHECK(matching);

    for (const auto relative : {fs::path(L"Resource.cfg"), fs::path(kGeneratedRelative)}) {
        const HANDLE denied = CreateFileW((mods / relative).c_str(), GENERIC_WRITE, FILE_SHARE_READ,
            nullptr, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr);
        const DWORD error = GetLastError();
        CHECK(denied == INVALID_HANDLE_VALUE && error == ERROR_ACCESS_DENIED);
    }
}
#else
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

// All children are placed in this owned job before the CLI is allowed to run.
// Failure cleanup cannot leave a suspended fixture behind or affect other apps.
class OwnedJob {
public:
    OwnedJob() : job_(CreateJobObjectW(nullptr, nullptr)) {
        CHECK(job_.get() != nullptr);
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION limit{};
        limit.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        CHECK(SetInformationJobObject(job_.get(), JobObjectExtendedLimitInformation, &limit, sizeof(limit)));
    }
    HANDLE get() const { return job_.get(); }
    bool Empty() const {
        JOBOBJECT_BASIC_ACCOUNTING_INFORMATION account{};
        CHECK(QueryInformationJobObject(job_.get(), JobObjectBasicAccountingInformation,
            &account, sizeof(account), nullptr));
        return account.ActiveProcesses == 0;
    }
    void StopAndConfirm() const {
        CHECK(TerminateJobObject(job_.get(), 1));
        const auto deadline = std::chrono::steady_clock::now() + std::chrono::seconds(5);
        while (!Empty() && std::chrono::steady_clock::now() < deadline) Sleep(10);
        CHECK(Empty());
    }
private:
    Handle job_;
};

void Run(const fs::path& root, const fs::path& cli, const fs::path& runtime,
    const fs::path& host, const fs::path& companion, const fs::path& package) {
    const auto mods = root / L"UserData" / L"Mods";
    const auto workspace = root / L"Workspace";
    // The launch policy protects ancestors().nth(3), matching a real
    // <installation>/Game/Bin layout. Keep both source and workspace outside it.
    const auto bin = root / L"Installation" / L"Game" / L"Bin";
    fs::create_directories(bin);
    Write(mods / L"Resource.cfg", kOriginalConfig);
    Write(mods / L"unrelated.txt", kUnrelated);
    fs::copy_file(package, root / L"input.package");
    fs::copy_file(package, mods / L"one.package");
    fs::copy_file(host, bin / L"TS4_x64.exe");
    fs::copy_file(companion, bin / L"Simulation_x64.dll");
    const auto original = Read(package);

    const auto suffix = std::to_wstring(GetCurrentProcessId()) + L"." + std::to_wstring(GetTickCount64());
    const auto doneName = L"Local\\TS4Accel.LauncherFixture." + suffix + L".done";
    const auto exitName = L"Local\\TS4Accel.LauncherFixture." + suffix + L".exit";
    Handle done(CreateEventW(nullptr, TRUE, FALSE, doneName.c_str()));
    CHECK(done.get() != nullptr && GetLastError() != ERROR_ALREADY_EXISTS);
    Handle exitEvent(CreateEventW(nullptr, TRUE, FALSE, exitName.c_str()));
    CHECK(exitEvent.get() != nullptr && GetLastError() != ERROR_ALREADY_EXISTS);
    OwnedJob job;
    try {
        SECURITY_ATTRIBUTES inherit{sizeof(SECURITY_ATTRIBUTES), nullptr, TRUE};
        const auto logPath = root / L"launcher.log";
        Handle log(CreateFileW(logPath.c_str(), GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE,
            &inherit, CREATE_NEW, FILE_ATTRIBUTE_NORMAL, nullptr));
        CHECK(log.get() != INVALID_HANDLE_VALUE);
        Handle input(CreateFileW(L"NUL", GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE,
            &inherit, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr));
        CHECK(input.get() != INVALID_HANDLE_VALUE);
        std::wstring command = Quote(cli.wstring()) + L" launch";
        for (const auto& arg : std::vector<std::wstring>{
                L"--mods", mods.wstring(), L"--workspace", workspace.wstring(),
                L"--game", (bin / L"TS4_x64.exe").wstring(), L"--runtime-dll", runtime.wstring(),
                L"--full-hash", L"--", root.wstring(), doneName, exitName}) {
            command += L" " + Quote(arg);
        }
        STARTUPINFOW startup{};
        startup.cb = sizeof(startup);
        startup.dwFlags = STARTF_USESTDHANDLES;
        startup.hStdInput = input.get();
        startup.hStdOutput = log.get();
        startup.hStdError = log.get();
        PROCESS_INFORMATION process{};
        CHECK(CreateProcessW(cli.c_str(), command.data(), nullptr, nullptr, TRUE,
            CREATE_SUSPENDED, nullptr, root.c_str(), &startup, &process));
        Handle cliProcess(process.hProcess);
        Handle cliThread(process.hThread);
        if (!AssignProcessToJobObject(job.get(), cliProcess.get())) {
            const DWORD assignError = GetLastError();
            const BOOL terminated = TerminateProcess(cliProcess.get(), 1);
            const DWORD terminateError = terminated ? ERROR_SUCCESS : GetLastError();
            const DWORD waited = WaitForSingleObject(cliProcess.get(), 5000);
            if (waited != WAIT_OBJECT_0) {
                throw std::runtime_error("fixture CLI PID " + std::to_string(process.dwProcessId)
                    + " could not join its job and cleanup is unconfirmed; assignment error "
                    + std::to_string(assignError) + ", termination error " + std::to_string(terminateError));
            }
            throw std::runtime_error("cannot own fixture CLI process in job: " + std::to_string(assignError));
        }
        CHECK(ResumeThread(cliThread.get()) != static_cast<DWORD>(-1));
        const DWORD waited = WaitForSingleObject(cliProcess.get(), 45000);
        const auto launcherLog = Read(logPath);
        std::cout << "Actual launcher output:\n" << launcherLog << std::flush;
        CHECK(waited == WAIT_OBJECT_0);
        DWORD cliExit = STILL_ACTIVE;
        CHECK(GetExitCodeProcess(cliProcess.get(), &cliExit));
        if (cliExit != 0) {
            CHECK(WaitForSingleObject(done.get(), 0) == WAIT_TIMEOUT);
            CHECK(!fs::exists(root / L"host-result.txt"));
            throw std::runtime_error("actual Rust launcher exited " + std::to_string(cliExit)
                + "; synthetic application body did not run; see launcher.log");
        }
        CHECK(WaitForSingleObject(done.get(), 10000) == WAIT_OBJECT_0);
        const auto receipt = Read(root / L"host-result.txt");
        const auto separator = receipt.find('\n');
        CHECK(separator != std::string::npos && receipt.rfind("pid=", 0) == 0);
        const DWORD childId = std::stoul(receipt.substr(4, separator - 4));
        Handle child(OpenProcess(SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, FALSE, childId));
        CHECK(child.get() != nullptr);
        BOOL inJob = FALSE;
        CHECK(IsProcessInJob(child.get(), job.get(), &inJob) && inJob);
        CHECK(SetEvent(exitEvent.get()));
        CHECK(WaitForSingleObject(child.get(), 10000) == WAIT_OBJECT_0);
        DWORD hostExit = STILL_ACTIVE;
        CHECK(GetExitCodeProcess(child.get(), &hostExit));
        std::cout << "Synthetic host receipt:\n" << receipt << std::flush;
        CHECK(hostExit == 0 && receipt.substr(separator + 1) == "status=ok\n");
        // Freshly suspended native fixture processes have not loaded KernelBase
        // yet. Require the tested owned-thread bootstrap path, not just success
        // through a different already-initialized-process route.
        CHECK(launcherLog.find("Initialized suspended-process system loader; primary thread remains suspended")
            != std::string::npos);
        const auto exitDeadline = std::chrono::steady_clock::now() + std::chrono::seconds(2);
        while (!job.Empty() && std::chrono::steady_clock::now() < exitDeadline) Sleep(10);
        CHECK(job.Empty());
        CHECK(Read(mods / L"Resource.cfg") == kOriginalConfig);
        CHECK(Read(mods / L"one.package") == original);
        CHECK(Read(mods / L"unrelated.txt") == kUnrelated);
        CHECK(!fs::exists(mods / L"__TS4Accel"));
        CHECK(Read(workspace / L"shadow" / L"Mods" / L"Resource.cfg") == kGeneratedConfig);
    } catch (...) {
        // Report cleanup independently; never mistake a failed wait for exit.
        try { job.StopAndConfirm(); }
        catch (const std::exception& error) {
            std::cerr << "Fixture job cleanup could not be confirmed: " << error.what() << '\n';
        }
        throw;
    }
}
#endif
} // namespace

#ifdef TS4ACCEL_FIXTURE_GAME
extern "C" __declspec(dllimport) int ts4accel_fixture_identity();

int wmain(int argc, wchar_t** argv) {
    if (argc != 4) return 2;
    const fs::path root(argv[1]);
    int status = 0;
    std::string detail = "status=ok\n";
    try {
        CheckBody(root);
        CHECK(ts4accel_fixture_identity() == 37);
    } catch (const std::exception& error) {
        status = 1;
        detail = std::string("status=failed\ndetail=") + error.what() + '\n';
    }
    Handle done(OpenEventW(EVENT_MODIFY_STATE, FALSE, argv[2]));
    Handle exitEvent(OpenEventW(SYNCHRONIZE, FALSE, argv[3]));
    if (!done.get() || !exitEvent.get()) return 3;
    try {
        Write(root / L"host-result.txt", "pid=" + std::to_string(GetCurrentProcessId()) + '\n' + detail);
    } catch (...) { return 4; }
    if (!SetEvent(done.get())) return 5;
    if (WaitForSingleObject(exitEvent.get(), 90000) != WAIT_OBJECT_0) return 6;
    return status;
}
#else
int wmain(int argc, wchar_t** argv) {
    if (argc != 6) {
        std::cerr << "usage: launcher_tests CLI runtime-DLL synthetic-host synthetic-companion synthetic-package\n";
        return 2;
    }
    const auto root = fs::temp_directory_path() / (L"ts4accel launcher fixture "
        + std::to_wstring(GetCurrentProcessId()) + L" " + std::to_wstring(GetTickCount64()));
    try {
        CHECK(fs::create_directory(root));
        Run(root, fs::absolute(argv[1]), fs::absolute(argv[2]), fs::absolute(argv[3]),
            fs::absolute(argv[4]), fs::absolute(argv[5]));
        fs::remove_all(root);
        std::cout << "Actual launcher suspended-start/injection/handshake fixture passed (synthetic host only).\n";
        return 0;
    } catch (const std::exception& error) {
        std::cerr << "Actual launcher fixture failed: " << error.what() << '\n';
        std::wcerr << L"Fixture retained: " << root << L'\n';
        return 1;
    }
}
#endif
