#pragma once

#include <cstddef>
#include <cstdint>

struct CompiledSnapshotStats {
    std::uint64_t sourceCount = 0;
    std::uint64_t resourceCount = 0;
    std::uint64_t uniqueTgiCount = 0;
    std::uint64_t mappedBytes = 0;
};

struct CompiledResourceLocation {
    std::uint32_t typeId = 0;
    std::uint32_t groupId = 0;
    std::uint64_t instanceId = 0;
    std::uint32_t sourceIndex = 0;
    std::uint32_t sourceEntryIndex = 0;
    std::uint32_t sourceOffset = 0;
    std::uint32_t storedSize = 0;
    std::uint32_t uncompressedSize = 0;
    std::uint16_t compressionType = 0;
    std::uint16_t committed = 0;
};

bool InstallCompiledSnapshot(CompiledSnapshotStats* stats);
void RemoveCompiledSnapshot();

// O(log n) lookup over the immutable sorted TGI chain table. The returned
// location is the strongest (winning) resource in the exact override chain.
bool FindCompiledResource(
    std::uint32_t typeId,
    std::uint32_t groupId,
    std::uint64_t instanceId,
    CompiledResourceLocation* location);

// Returns a non-null-terminated UTF-16 path view owned by the mapped snapshot.
// The view stays valid until process shutdown or RemoveCompiledSnapshot().
bool GetCompiledSourcePathUtf16(
    std::uint32_t sourceIndex,
    const char16_t** path,
    std::size_t* characterCount);

#ifdef _WIN32
// Preserve the existing native Windows wchar_t API (16-bit on Windows).
bool GetCompiledSourcePath(
    std::uint32_t sourceIndex,
    const wchar_t** path,
    std::size_t* characterCount);

#endif
