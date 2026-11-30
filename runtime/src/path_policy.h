#pragma once

#include <optional>
#include <string>
#include <string_view>

namespace ts4accel {
struct RedirectedPath {
    std::wstring path;
    bool generatedPackage;
};

std::wstring NormalizeRedirectComparisonPath(std::wstring value);
bool HasRedirectPrefixBoundary(std::wstring_view path, std::wstring_view prefix);
std::optional<RedirectedPath> ClassifyRedirectPath(
    std::wstring_view raw,
    std::wstring_view normalizedRealMods,
    std::wstring_view shadowMods);
} // namespace ts4accel
