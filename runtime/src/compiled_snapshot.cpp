#include "compiled_snapshot.h"

#include <windows.h>

#include <array>
#include <cstdint>
#include <cstring>
#include <limits>
#include <string>

namespace {
constexpr std::array<unsigned char, 8> kMagic = {'T', 'S', '4', 'A', 'R', 'S', 'N', 0};
constexpr std::uint32_t kVersion = 2;
constexpr std::uint32_t kHeaderSize = 128;
constexpr std::uint32_t kSourceRecordSize = 64;
constexpr std::uint32_t kResourceRecordSize = 48;
constexpr std::uint32_t kChainRecordSize = 32;
constexpr std::uint32_t kFlagExactChains = 0x00000001u;
constexpr std::uint32_t kFlagPathsUtf16Le = 0x00000002u;
constexpr std::uint32_t kFlagPathsUtf8 = 0x00000004u;

HANDLE g_snapshotFile = INVALID_HANDLE_VALUE;
HANDLE g_snapshotMapping = nullptr;
const unsigned char* g_snapshotView = nullptr;
std::uint64_t g_snapshotSize = 0;
std::uint32_t g_snapshotFlags = 0;
std::uint64_t g_sourceCount = 0;
std::uint64_t g_resourceCount = 0;
std::uint64_t g_chainCount = 0;
std::uint64_t g_sourceOffset = 0;
std::uint64_t g_resourceOffset = 0;
std::uint64_t g_chainOffset = 0;
std::uint64_t g_stringOffset = 0;
std::uint64_t g_stringSize = 0;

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

template <typename T>
bool ReadScalar(const unsigned char* bytes, std::uint64_t size, std::uint64_t offset, T* value) {
    if (!bytes || !value || offset > size || sizeof(T) > size - offset) {
        return false;
    }
    std::memcpy(value, bytes + static_cast<std::size_t>(offset), sizeof(T));
    return true;
}

bool CheckedTableEnd(
    std::uint64_t offset,
    std::uint64_t count,
    std::uint64_t recordSize,
    std::uint64_t fileSize,
    std::uint64_t* end) {
    if (offset < kHeaderSize || (offset & 7u) != 0) {
        return false;
    }
    if (count != 0 && recordSize > std::numeric_limits<std::uint64_t>::max() / count) {
        return false;
    }
    const std::uint64_t bytes = count * recordSize;
    if (offset > fileSize || bytes > fileSize - offset) {
        return false;
    }
    if (end) {
        *end = offset + bytes;
    }
    return true;
}

int CompareTgi(
    std::uint32_t leftType,
    std::uint32_t leftGroup,
    std::uint64_t leftInstance,
    std::uint32_t rightType,
    std::uint32_t rightGroup,
    std::uint64_t rightInstance) {
    if (leftType != rightType) {
        return leftType < rightType ? -1 : 1;
    }
    if (leftGroup != rightGroup) {
        return leftGroup < rightGroup ? -1 : 1;
    }
    if (leftInstance != rightInstance) {
        return leftInstance < rightInstance ? -1 : 1;
    }
    return 0;
}

struct Tgi {
    std::uint32_t type = 0;
    std::uint32_t group = 0;
    std::uint64_t instance = 0;
};

bool ReadTgi(const unsigned char* bytes, std::uint64_t size, std::uint64_t offset, Tgi* key) {
    return ReadScalar(bytes, size, offset, &key->type) &&
        ReadScalar(bytes, size, offset + 4, &key->group) &&
        ReadScalar(bytes, size, offset + 8, &key->instance);
}

int CompareKeys(const Tgi& left, const Tgi& right) {
    return CompareTgi(left.type, left.group, left.instance, right.type, right.group, right.instance);
}

bool ValidateTables(const unsigned char* bytes, std::uint64_t size,
    std::uint64_t sourceCount, std::uint64_t resourceCount, std::uint64_t chainCount,
    std::uint64_t sourceOffset, std::uint64_t resourceOffset, std::uint64_t chainOffset,
    std::uint64_t stringSize) {
    for (std::uint64_t index = 0; index < sourceCount; ++index) {
        const auto record = sourceOffset + index * kSourceRecordSize;
        std::uint64_t pathOffset = 0;
        std::uint32_t pathBytes = 0;
        if (!ReadScalar(bytes, size, record, &pathOffset) ||
            !ReadScalar(bytes, size, record + 8, &pathBytes) ||
            (pathOffset & 1u) != 0 || (pathBytes & 1u) != 0 ||
            pathOffset > stringSize || pathBytes > stringSize - pathOffset) {
            return false;
        }
    }
    Tgi previous{};
    std::uint32_t previousSource = 0;
    std::uint32_t previousEntry = 0;
    for (std::uint64_t index = 0; index < resourceCount; ++index) {
        const auto record = resourceOffset + index * kResourceRecordSize;
        Tgi key{};
        std::uint32_t source = 0;
        std::uint32_t entry = 0;
        if (!ReadTgi(bytes, size, record, &key) ||
            !ReadScalar(bytes, size, record + 16, &source) ||
            !ReadScalar(bytes, size, record + 20, &entry) || source >= sourceCount) {
            return false;
        }
        const int order = CompareKeys(previous, key);
        if (index != 0 && (order > 0 || (order == 0 &&
            (source < previousSource || (source == previousSource && entry < previousEntry))))) {
            return false;
        }
        previous = key;
        previousSource = source;
        previousEntry = entry;
    }
    std::uint64_t nextExpected = 0;
    for (std::uint64_t index = 0; index < chainCount; ++index) {
        const auto record = chainOffset + index * kChainRecordSize;
        Tgi key{}, firstKey{}, lastKey{};
        std::uint64_t first = 0;
        std::uint32_t count = 0;
        if (!ReadTgi(bytes, size, record, &key) ||
            !ReadScalar(bytes, size, record + 16, &first) ||
            !ReadScalar(bytes, size, record + 24, &count) || count == 0 ||
            first != nextExpected || first > resourceCount || count > resourceCount - first ||
            (index != 0 && CompareKeys(previous, key) >= 0)) {
            return false;
        }
        const auto end = first + count; // Checked by subtraction above.
        if (!ReadTgi(bytes, size, resourceOffset + first * kResourceRecordSize, &firstKey) ||
            !ReadTgi(bytes, size, resourceOffset + (end - 1) * kResourceRecordSize, &lastKey) ||
            CompareKeys(firstKey, key) != 0 || CompareKeys(lastKey, key) != 0) {
            return false;
        }
        previous = key;
        nextExpected = end;
    }
    return nextExpected == resourceCount;
}

bool ValidateHeader(const unsigned char* bytes, std::uint64_t size, CompiledSnapshotStats* stats) {
    if (!bytes || size < kHeaderSize || std::memcmp(bytes, kMagic.data(), kMagic.size()) != 0) {
        return false;
    }

    std::uint32_t version = 0;
    std::uint32_t headerSize = 0;
    std::uint32_t flags = 0;
    std::uint64_t sourceCount = 0;
    std::uint64_t resourceCount = 0;
    std::uint64_t chainCount = 0;
    std::uint64_t sourceOffset = 0;
    std::uint64_t resourceOffset = 0;
    std::uint64_t chainOffset = 0;
    std::uint64_t stringOffset = 0;
    std::uint64_t stringSize = 0;
    std::uint32_t sourceRecordSize = 0;
    std::uint32_t resourceRecordSize = 0;
    std::uint32_t chainRecordSize = 0;
    std::uint64_t totalSize = 0;

    if (!ReadScalar(bytes, size, 8, &version)
        || !ReadScalar(bytes, size, 12, &headerSize)
        || !ReadScalar(bytes, size, 16, &flags)
        || !ReadScalar(bytes, size, 24, &sourceCount)
        || !ReadScalar(bytes, size, 32, &resourceCount)
        || !ReadScalar(bytes, size, 40, &chainCount)
        || !ReadScalar(bytes, size, 48, &sourceOffset)
        || !ReadScalar(bytes, size, 56, &resourceOffset)
        || !ReadScalar(bytes, size, 64, &chainOffset)
        || !ReadScalar(bytes, size, 72, &stringOffset)
        || !ReadScalar(bytes, size, 80, &stringSize)
        || !ReadScalar(bytes, size, 88, &sourceRecordSize)
        || !ReadScalar(bytes, size, 92, &resourceRecordSize)
        || !ReadScalar(bytes, size, 96, &chainRecordSize)
        || !ReadScalar(bytes, size, 104, &totalSize)) {
        return false;
    }

    const std::uint32_t pathEncoding = flags & (kFlagPathsUtf16Le | kFlagPathsUtf8);
    if (version != kVersion || headerSize != kHeaderSize || totalSize != size
        || (flags & kFlagExactChains) == 0
        || pathEncoding != kFlagPathsUtf16Le
        || sourceRecordSize != kSourceRecordSize
        || resourceRecordSize != kResourceRecordSize
        || chainRecordSize != kChainRecordSize) {
        return false;
    }

    std::uint64_t sourceEnd = 0;
    std::uint64_t resourceEnd = 0;
    std::uint64_t chainEnd = 0;
    if (!CheckedTableEnd(sourceOffset, sourceCount, sourceRecordSize, size, &sourceEnd)
        || !CheckedTableEnd(resourceOffset, resourceCount, resourceRecordSize, size, &resourceEnd)
        || !CheckedTableEnd(chainOffset, chainCount, chainRecordSize, size, &chainEnd)) {
        return false;
    }
    if (sourceEnd > resourceOffset || resourceEnd > chainOffset || chainEnd > stringOffset
        || stringOffset > size || (stringOffset & 1u) != 0 || stringSize != size - stringOffset) {
        return false;
    }

    if (!ValidateTables(bytes, size, sourceCount, resourceCount, chainCount,
            sourceOffset, resourceOffset, chainOffset, stringSize)) {
        return false;
    }

    g_snapshotFlags = flags;
    g_sourceCount = sourceCount;
    g_resourceCount = resourceCount;
    g_chainCount = chainCount;
    g_sourceOffset = sourceOffset;
    g_resourceOffset = resourceOffset;
    g_chainOffset = chainOffset;
    g_stringOffset = stringOffset;
    g_stringSize = stringSize;

    if (stats) {
        stats->sourceCount = sourceCount;
        stats->resourceCount = resourceCount;
        stats->uniqueTgiCount = chainCount;
        stats->mappedBytes = size;
    }
    return true;
}
} // namespace

bool InstallCompiledSnapshot(CompiledSnapshotStats* stats) {
    RemoveCompiledSnapshot();
    const std::wstring path = ReadEnvironment(L"TS4ACCEL_SNAPSHOT");
    if (path.empty()) {
        return false;
    }

    g_snapshotFile = CreateFileW(
        path.c_str(),
        GENERIC_READ,
        FILE_SHARE_READ | FILE_SHARE_DELETE,
        nullptr,
        OPEN_EXISTING,
        FILE_ATTRIBUTE_NORMAL | FILE_FLAG_RANDOM_ACCESS,
        nullptr);
    if (g_snapshotFile == INVALID_HANDLE_VALUE) {
        return false;
    }

    LARGE_INTEGER size{};
    if (!GetFileSizeEx(g_snapshotFile, &size) || size.QuadPart < 0) {
        RemoveCompiledSnapshot();
        return false;
    }
    g_snapshotSize = static_cast<std::uint64_t>(size.QuadPart);

    g_snapshotMapping = CreateFileMappingW(g_snapshotFile, nullptr, PAGE_READONLY, 0, 0, nullptr);
    if (!g_snapshotMapping) {
        RemoveCompiledSnapshot();
        return false;
    }
    g_snapshotView = static_cast<const unsigned char*>(
        MapViewOfFile(g_snapshotMapping, FILE_MAP_READ, 0, 0, 0));
    if (!g_snapshotView) {
        RemoveCompiledSnapshot();
        return false;
    }

    if (!ValidateHeader(g_snapshotView, g_snapshotSize, stats)) {
        RemoveCompiledSnapshot();
        return false;
    }
    return true;
}

void RemoveCompiledSnapshot() {
    if (g_snapshotView) {
        UnmapViewOfFile(g_snapshotView);
        g_snapshotView = nullptr;
    }
    if (g_snapshotMapping) {
        CloseHandle(g_snapshotMapping);
        g_snapshotMapping = nullptr;
    }
    if (g_snapshotFile != INVALID_HANDLE_VALUE) {
        CloseHandle(g_snapshotFile);
        g_snapshotFile = INVALID_HANDLE_VALUE;
    }
    g_snapshotSize = 0;
    g_snapshotFlags = 0;
    g_sourceCount = 0;
    g_resourceCount = 0;
    g_chainCount = 0;
    g_sourceOffset = 0;
    g_resourceOffset = 0;
    g_chainOffset = 0;
    g_stringOffset = 0;
    g_stringSize = 0;
}

bool FindCompiledResource(
    std::uint32_t typeId,
    std::uint32_t groupId,
    std::uint64_t instanceId,
    CompiledResourceLocation* location) {
    if (!g_snapshotView || !location) {
        return false;
    }

    std::uint64_t low = 0;
    std::uint64_t high = g_chainCount;
    while (low < high) {
        const std::uint64_t middle = low + (high - low) / 2;
        const std::uint64_t record = g_chainOffset + middle * kChainRecordSize;
        std::uint32_t currentType = 0;
        std::uint32_t currentGroup = 0;
        std::uint64_t currentInstance = 0;
        if (!ReadScalar(g_snapshotView, g_snapshotSize, record, &currentType)
            || !ReadScalar(g_snapshotView, g_snapshotSize, record + 4, &currentGroup)
            || !ReadScalar(g_snapshotView, g_snapshotSize, record + 8, &currentInstance)) {
            return false;
        }
        const int comparison = CompareTgi(
            currentType, currentGroup, currentInstance, typeId, groupId, instanceId);
        if (comparison < 0) {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    if (low >= g_chainCount) {
        return false;
    }

    const std::uint64_t chain = g_chainOffset + low * kChainRecordSize;
    std::uint32_t currentType = 0;
    std::uint32_t currentGroup = 0;
    std::uint64_t currentInstance = 0;
    std::uint64_t firstResource = 0;
    std::uint32_t resourceCount = 0;
    if (!ReadScalar(g_snapshotView, g_snapshotSize, chain, &currentType)
        || !ReadScalar(g_snapshotView, g_snapshotSize, chain + 4, &currentGroup)
        || !ReadScalar(g_snapshotView, g_snapshotSize, chain + 8, &currentInstance)
        || !ReadScalar(g_snapshotView, g_snapshotSize, chain + 16, &firstResource)
        || !ReadScalar(g_snapshotView, g_snapshotSize, chain + 24, &resourceCount)
        || resourceCount == 0
        || firstResource > g_resourceCount
        || resourceCount > g_resourceCount - firstResource
        || CompareTgi(currentType, currentGroup, currentInstance, typeId, groupId, instanceId) != 0) {
        return false;
    }

    const std::uint64_t winnerIndex = firstResource + static_cast<std::uint64_t>(resourceCount) - 1;
    if (winnerIndex >= g_resourceCount) {
        return false;
    }
    const std::uint64_t resource = g_resourceOffset + winnerIndex * kResourceRecordSize;
    CompiledResourceLocation result{};
    if (!ReadScalar(g_snapshotView, g_snapshotSize, resource, &result.typeId)
        || !ReadScalar(g_snapshotView, g_snapshotSize, resource + 4, &result.groupId)
        || !ReadScalar(g_snapshotView, g_snapshotSize, resource + 8, &result.instanceId)
        || !ReadScalar(g_snapshotView, g_snapshotSize, resource + 16, &result.sourceIndex)
        || !ReadScalar(g_snapshotView, g_snapshotSize, resource + 20, &result.sourceEntryIndex)
        || !ReadScalar(g_snapshotView, g_snapshotSize, resource + 24, &result.sourceOffset)
        || !ReadScalar(g_snapshotView, g_snapshotSize, resource + 28, &result.storedSize)
        || !ReadScalar(g_snapshotView, g_snapshotSize, resource + 32, &result.uncompressedSize)
        || !ReadScalar(g_snapshotView, g_snapshotSize, resource + 36, &result.compressionType)
        || !ReadScalar(g_snapshotView, g_snapshotSize, resource + 38, &result.committed)
        || result.sourceIndex >= g_sourceCount
        || CompareTgi(
               result.typeId,
               result.groupId,
               result.instanceId,
               typeId,
               groupId,
               instanceId)
            != 0) {
        return false;
    }
    *location = result;
    return true;
}

bool GetCompiledSourcePathUtf16(
    std::uint32_t sourceIndex,
    const char16_t** path,
    std::size_t* characterCount) {
    if (!g_snapshotView || !path || !characterCount || sourceIndex >= g_sourceCount
        || (g_snapshotFlags & kFlagPathsUtf16Le) == 0) {
        return false;
    }
    const std::uint64_t source = g_sourceOffset + static_cast<std::uint64_t>(sourceIndex) * kSourceRecordSize;
    std::uint64_t pathOffset = 0;
    std::uint32_t pathBytes = 0;
    if (!ReadScalar(g_snapshotView, g_snapshotSize, source, &pathOffset)
        || !ReadScalar(g_snapshotView, g_snapshotSize, source + 8, &pathBytes)
        || (pathOffset & 1u) != 0
        || (pathBytes & 1u) != 0
        || pathOffset > g_stringSize
        || pathBytes > g_stringSize - pathOffset) {
        return false;
    }
    const auto* address = g_snapshotView + g_stringOffset + pathOffset;
    *path = reinterpret_cast<const char16_t*>(address);
    *characterCount = static_cast<std::size_t>(pathBytes / sizeof(char16_t));
    return true;
}

#ifdef _WIN32
bool GetCompiledSourcePath(std::uint32_t sourceIndex, const wchar_t** path, std::size_t* characterCount) {
    static_assert(sizeof(wchar_t) == sizeof(char16_t));
    if (!path) {
        return false;
    }
    const char16_t* utf16 = nullptr;
    if (!GetCompiledSourcePathUtf16(sourceIndex, &utf16, characterCount)) {
        return false;
    }
    *path = reinterpret_cast<const wchar_t*>(utf16);
    return true;
}
#endif
