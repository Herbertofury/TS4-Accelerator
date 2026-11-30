#include "readonly_open.h"

#include <cstdint>
#include <initializer_list>
#include <stdexcept>

#ifdef _WIN32
#include <windows.h>
static_assert(ts4accel::IsReadOnlyRedirectedOpen(FILE_GENERIC_READ, OPEN_EXISTING, FILE_FLAG_OVERLAPPED));
static_assert(!ts4accel::IsReadOnlyRedirectedOpen(GENERIC_WRITE, OPEN_EXISTING, 0));
static_assert(!ts4accel::IsReadOnlyRedirectedOpen(ACCESS_SYSTEM_SECURITY, OPEN_EXISTING, 0));
static_assert(!ts4accel::IsReadOnlyRedirectedOpen(MAXIMUM_ALLOWED, OPEN_EXISTING, 0));
static_assert(!ts4accel::IsReadOnlyRedirectedOpen(GENERIC_READ, OPEN_EXISTING, FILE_FLAG_DELETE_ON_CLOSE));
#endif

#define CHECK(condition) do { if (!(condition)) throw std::runtime_error(#condition); } while (false)

namespace {
constexpr std::uint32_t read = 0x80000000u;
constexpr std::uint32_t openExisting = 3u;
constexpr std::uint32_t deleteOnClose = 0x04000000u;

// Callback shim for the same guard used by OpenRedirectedFile. Rejected
// requests must never reach a CreateFile callback or its optional retry.
void CheckDispatch(std::uint32_t access, std::uint32_t creation, std::uint32_t flags, bool allowed) {
    unsigned realCreateFileCalls = 0;
    unsigned denials = 0;
    unsigned lastError = 1234;
    const auto result = ts4accel::GuardReadOnlyRedirectedOpen(access, creation, flags,
        [&]() {
            ++realCreateFileCalls;
            return 42;
        },
        [&]() {
            ++denials;
            lastError = 5; // ERROR_ACCESS_DENIED, matching runtime denial.
            return -1; // INVALID_HANDLE_VALUE sentinel in this callback shim.
        });
    CHECK(realCreateFileCalls == (allowed ? 1u : 0u));
    CHECK(denials == (allowed ? 0u : 1u));
    CHECK(result == (allowed ? 42 : -1));
    CHECK(lastError == (allowed ? 1234u : 5u));
}
}

int main() {
    using namespace ts4accel;
    for (const std::uint32_t access : {0u, read, 0x20000000u, 0x00020000u, 0x00100000u,
             0x00000001u, 0x00000008u, 0x00000020u, 0x00000080u, 0x80120089u}) {
        CheckDispatch(access, openExisting, 0, true);
    }
    for (const std::uint32_t mutation : {0x40000000u, 0x10000000u, 0x00010000u,
             0x00040000u, 0x00080000u, 0x01000000u, 0x02000000u,
             0x00000002u, 0x00000004u, 0x00000010u, 0x00000040u, 0x00000100u}) {
        CheckDispatch(mutation, openExisting, 0, false);
        CheckDispatch(read | mutation, openExisting, 0, false);
    }
    for (const std::uint32_t creation : {0u, 1u, 2u, 4u, 5u, 0xffffffffu}) {
        CheckDispatch(read, creation, 0, false);
        CheckDispatch(0, creation, 0, false);
    }
    CheckDispatch(read, openExisting, deleteOnClose, false);
    CheckDispatch(0, openExisting, deleteOnClose, false);
    for (unsigned bit = 0; bit < 32; ++bit) {
        const auto flag = std::uint32_t{1} << bit;
        CheckDispatch(read, openExisting, flag, flag != deleteOnClose);
    }
    // The guard passes no rewritten parameters; the real-open closure captures
    // the original share/security/template and read/async flags unchanged.
    const std::uint32_t share = 7;
    const std::uintptr_t security = 0x1234;
    const std::uintptr_t templateFile = 0x5678;
    const std::uint32_t flags = 0xf0000080u; // buffering/write-through/overlapped/random/normal
    CHECK(GuardReadOnlyRedirectedOpen(read, openExisting, flags,
        [&]() {
            CHECK(share == 7 && security == 0x1234 && templateFile == 0x5678);
            CHECK(flags == 0xf0000080u);
            return true;
        }, []() { return false; }));
    // Unknown access bits cannot silently acquire new capabilities.
    CheckDispatch(read | 0x00000200u, openExisting, 0, false);
    return 0;
}
