#include "cache_policy.h"
#include "readonly_open.h"

#include <algorithm>
#include <cwctype>
#include <string>

namespace ts4accel {
namespace {
constexpr std::uint32_t kFileFlagNoBuffering = 0x20000000u;
constexpr std::uint32_t kFileFlagWriteThrough = 0x80000000u;

std::wstring Lower(std::wstring_view value) {
    std::wstring result(value);
    std::transform(result.begin(), result.end(), result.begin(), [](wchar_t c) {
        return static_cast<wchar_t>(std::towlower(c));
    });
    return result;
}
} // namespace

CachePolicyMode ParseCachePolicyMode(std::wstring_view value) {
    const std::wstring normalized = Lower(value);
    if (normalized == L"off") {
        return CachePolicyMode::Off;
    }
    if (normalized.empty() || normalized == L"observe") {
        return CachePolicyMode::Observe;
    }
    if (normalized == L"normalize") {
        return CachePolicyMode::NormalizeReadOnly;
    }
    // Missing or unknown external values fail closed to observation rather than mutation.
    return CachePolicyMode::Observe;
}

CachePolicyDecision DecideGeneratedPackageCachePolicy(
    CachePolicyMode mode,
    bool generatedPackage,
    std::uint32_t desiredAccess,
    std::uint32_t creationDisposition,
    std::uint32_t flagsAndAttributes) noexcept {
    const bool sawNoBuffering = (flagsAndAttributes & kFileFlagNoBuffering) != 0;
    const bool sawWriteThrough = (flagsAndAttributes & kFileFlagWriteThrough) != 0;
    CachePolicyDecision result{
        flagsAndAttributes,
        sawNoBuffering,
        sawWriteThrough,
        false,
    };

    if (mode != CachePolicyMode::NormalizeReadOnly || !generatedPackage ||
        !IsReadOnlyRedirectedOpen(desiredAccess, creationDisposition, flagsAndAttributes)) {
        return result;
    }

    result.effectiveFlags &= ~(kFileFlagNoBuffering | kFileFlagWriteThrough);
    result.changed = result.effectiveFlags != flagsAndAttributes;
    return result;
}

} // namespace ts4accel
