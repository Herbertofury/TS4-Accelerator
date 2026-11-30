#include "cache_policy.h"
#include "readonly_open.h"

#include <stdexcept>

#define CHECK(condition) do { if (!(condition)) throw std::runtime_error(#condition); } while (false)
#include <cstdint>
#include <initializer_list>

namespace {
constexpr std::uint32_t kGenericRead = 0x80000000u;
constexpr std::uint32_t kGenericWrite = 0x40000000u;
constexpr std::uint32_t kMaximumAllowed = 0x02000000u;
constexpr std::uint32_t kOpenExisting = 3u;
constexpr std::uint32_t kOpenAlways = 4u;
constexpr std::uint32_t kNoBuffering = 0x20000000u;
constexpr std::uint32_t kWriteThrough = 0x80000000u;
constexpr std::uint32_t kOverlapped = 0x40000000u;
constexpr std::uint32_t kRandomAccess = 0x10000000u;
}

int main() {
    using namespace ts4accel;
    CHECK(ParseCachePolicyMode(L"off") == CachePolicyMode::Off);
    CHECK(ParseCachePolicyMode(L"OBSERVE") == CachePolicyMode::Observe);
    CHECK(ParseCachePolicyMode(L"normalize") == CachePolicyMode::NormalizeReadOnly);
    CHECK(ParseCachePolicyMode(L"") == CachePolicyMode::Observe);
    CHECK(ParseCachePolicyMode(L"unexpected") == CachePolicyMode::Observe);

    const auto normalized = DecideGeneratedPackageCachePolicy(
        CachePolicyMode::NormalizeReadOnly,
        true,
        kGenericRead,
        kOpenExisting,
        kNoBuffering | kWriteThrough | kOverlapped | kRandomAccess);
    CHECK(normalized.sawNoBuffering);
    CHECK(normalized.sawWriteThrough);
    CHECK(normalized.changed);
    CHECK((normalized.effectiveFlags & kNoBuffering) == 0);
    CHECK((normalized.effectiveFlags & kWriteThrough) == 0);
    CHECK((normalized.effectiveFlags & kOverlapped) != 0);
    CHECK((normalized.effectiveFlags & kRandomAccess) != 0);

    const auto observe = DecideGeneratedPackageCachePolicy(
        CachePolicyMode::Observe,
        true,
        kGenericRead,
        kOpenExisting,
        kNoBuffering);
    CHECK(observe.sawNoBuffering);
    CHECK(!observe.changed);
    CHECK(observe.effectiveFlags == kNoBuffering);

    const auto writeIntent = DecideGeneratedPackageCachePolicy(
        CachePolicyMode::NormalizeReadOnly,
        true,
        kGenericWrite,
        kOpenExisting,
        kNoBuffering | kWriteThrough);
    CHECK(!writeIntent.changed);

    const auto maximumAllowed = DecideGeneratedPackageCachePolicy(
        CachePolicyMode::NormalizeReadOnly,
        true,
        kMaximumAllowed,
        kOpenExisting,
        kNoBuffering);
    CHECK(!maximumAllowed.changed);

    const auto createIntent = DecideGeneratedPackageCachePolicy(
        CachePolicyMode::NormalizeReadOnly,
        true,
        kGenericRead,
        kOpenAlways,
        kNoBuffering);
    CHECK(!createIntent.changed);

    const auto nonGenerated = DecideGeneratedPackageCachePolicy(
        CachePolicyMode::NormalizeReadOnly,
        false,
        kGenericRead,
        kOpenExisting,
        kNoBuffering);
    CHECK(!nonGenerated.changed);

    // Every write/delete/security mutation bit must independently decline normalization.
    for (const std::uint32_t access : {0x40000000u, 0x10000000u, 0x00010000u,
             0x00040000u, 0x00080000u, 0x02000000u, 0x00000002u, 0x00000004u,
             0x00000010u, 0x00000040u, 0x00000100u}) {
        const auto decision = DecideGeneratedPackageCachePolicy(
            CachePolicyMode::NormalizeReadOnly, true, kGenericRead | access,
            kOpenExisting, kNoBuffering | kWriteThrough);
        CHECK(!decision.changed);
        CHECK(decision.effectiveFlags == (kNoBuffering | kWriteThrough));
    }
    for (const std::uint32_t creation : {0u, 1u, 2u, 4u, 5u}) {
        CHECK(!DecideGeneratedPackageCachePolicy(CachePolicyMode::NormalizeReadOnly,
            true, kGenericRead, creation, kNoBuffering).changed);
    }
    // All unrelated flags remain bit-exact, including unknown future bits.
    for (unsigned bit = 0; bit < 32; ++bit) {
        const std::uint32_t flags = (std::uint32_t{1} << bit) | kNoBuffering | kWriteThrough;
        const auto decision = DecideGeneratedPackageCachePolicy(CachePolicyMode::NormalizeReadOnly,
            true, kGenericRead, kOpenExisting, flags);
        const auto expected = IsReadOnlyRedirectedOpen(kGenericRead, kOpenExisting, flags)
            ? flags & ~(kNoBuffering | kWriteThrough) : flags;
        CHECK(decision.effectiveFlags == expected);
        for (const auto mode : {CachePolicyMode::Off, CachePolicyMode::Observe}) {
            const auto unchanged = DecideGeneratedPackageCachePolicy(mode,
                true, kGenericRead, kOpenExisting, flags);
            CHECK(!unchanged.changed && unchanged.effectiveFlags == flags);
        }
    }
    return 0;
}
