#include "path_policy.h"

#include <algorithm>
#include <cwctype>

namespace ts4accel {
namespace {
bool IsDosDeviceName(std::wstring_view component) {
    const auto stem = component.substr(0, component.find(L'.'));
    if (stem == L"con" || stem == L"prn" || stem == L"aux" || stem == L"nul") {
        return true;
    }
    if (stem.size() == 4 && (stem.starts_with(L"com") || stem.starts_with(L"lpt"))) {
        const wchar_t digit = stem.back();
        return (digit >= L'1' && digit <= L'9') || digit == L'\u00b9' ||
            digit == L'\u00b2' || digit == L'\u00b3';
    }
    return false;
}
} // namespace
std::wstring NormalizeRedirectComparisonPath(std::wstring value) {
    if (value.rfind(L"\\\\?\\UNC\\", 0) == 0) {
        value.erase(0, 7);
        value.insert(value.begin(), L'\\');
    } else if (value.rfind(L"\\\\?\\", 0) == 0) {
        value.erase(0, 4);
    }
    std::replace(value.begin(), value.end(), L'/', L'\\');
    while (value.size() > 3 && value.back() == L'\\') {
        value.pop_back();
    }
    std::transform(value.begin(), value.end(), value.begin(), [](wchar_t c) {
        return static_cast<wchar_t>(std::towlower(c));
    });
    return value;
}

bool HasRedirectPrefixBoundary(std::wstring_view path, std::wstring_view prefix) {
    return !prefix.empty() && path.starts_with(prefix) &&
        (path.size() == prefix.size() || path[prefix.size()] == L'\\');
}

std::optional<RedirectedPath> ClassifyRedirectPath(
    std::wstring_view raw,
    std::wstring_view normalizedRealMods,
    std::wstring_view shadowMods) {
    if (raw.empty() || normalizedRealMods.empty() || shadowMods.empty() ||
        raw.back() == L'\\' || raw.back() == L'/') {
        return std::nullopt;
    }
    // Verbatim paths do not share ordinary Win32 slash/dot normalization.
    // Decline ambiguous forms rather than changing their meaning.
    if (raw.starts_with(L"\\\\?\\") && raw.find(L'/') != raw.npos) {
        return std::nullopt;
    }
    const std::wstring normalized = NormalizeRedirectComparisonPath(std::wstring(raw));
    if (!HasRedirectPrefixBoundary(normalized, normalizedRealMods)) {
        return std::nullopt;
    }
    const std::wstring_view relative(normalized.data() + normalizedRealMods.size(),
        normalized.size() - normalizedRealMods.size());
    constexpr std::wstring_view reserved = L"\\__ts4accel";
    const bool owned = HasRedirectPrefixBoundary(relative, reserved);
    if (relative != L"\\resource.cfg" && !owned) {
        return std::nullopt;
    }
    // A lexical prefix is not ownership proof when Windows can resolve dot
    // components, aliases with trailing dots/spaces, or alternate data streams.
    bool wildcard = false;
    for (std::size_t start = 1; start < relative.size();) {
        const auto separator = relative.find(L'\\', start);
        const auto end = separator == relative.npos ? relative.size() : separator;
        const auto component = relative.substr(start, end - start);
        if (component.empty() || component == L"." || component == L".." ||
            component.back() == L'.' || component.back() == L' ' ||
            component.find(L':') != component.npos || IsDosDeviceName(component) ||
            std::any_of(component.begin(), component.end(), [](wchar_t c) { return c < 32; })) {
            return std::nullopt;
        }
        if (component.find_first_of(L"*?") != component.npos) {
            // Enumeration patterns are permitted only in the final component;
            // they never qualify as a generated-package file open.
            if (end != relative.size()) {
                return std::nullopt;
            }
            wildcard = true;
        }
        start = end + 1;
    }
    std::wstring target(shadowMods);
    while (target.size() > 3 && (target.back() == L'\\' || target.back() == L'/')) {
        target.pop_back();
    }
    target.append(relative);
    return RedirectedPath{std::move(target), owned && !wildcard && relative.ends_with(L".package")};
}
} // namespace ts4accel
