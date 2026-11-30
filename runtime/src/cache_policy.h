#pragma once

#include <cstdint>
#include <string_view>

namespace ts4accel {

enum class CachePolicyMode : std::uint8_t {
    Off,
    Observe,
    NormalizeReadOnly,
};

struct CachePolicyDecision {
    std::uint32_t effectiveFlags;
    bool sawNoBuffering;
    bool sawWriteThrough;
    bool changed;
};

CachePolicyMode ParseCachePolicyMode(std::wstring_view value);

CachePolicyDecision DecideGeneratedPackageCachePolicy(
    CachePolicyMode mode,
    bool generatedPackage,
    std::uint32_t desiredAccess,
    std::uint32_t creationDisposition,
    std::uint32_t flagsAndAttributes) noexcept;

} // namespace ts4accel
