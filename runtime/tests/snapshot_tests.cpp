#include "compiled_snapshot.h"

#include <windows.h>

#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <limits>
#include <utility>
#include <stdexcept>
#include <string>
#include <vector>

namespace {
template <typename T>
void Put(std::vector<unsigned char>& bytes, std::size_t offset, T value) {
    if (offset + sizeof(T) > bytes.size()) {
        throw std::runtime_error("test snapshot write overflow");
    }
    std::memcpy(bytes.data() + offset, &value, sizeof(T));
}

void PutUtf16(
    std::vector<unsigned char>& bytes,
    std::size_t offset,
    const std::u16string& value) {
    const std::size_t byteCount = value.size() * 2;
    if (offset + byteCount > bytes.size()) {
        throw std::runtime_error("test snapshot UTF-16 write overflow");
    }
    for (std::size_t index = 0; index < value.size(); ++index) {
        const auto unit = static_cast<std::uint16_t>(value[index]);
        bytes[offset + index * 2] = static_cast<unsigned char>(unit & 0xffu);
        bytes[offset + index * 2 + 1] = static_cast<unsigned char>(unit >> 8);
    }
}

std::vector<unsigned char> MakeSnapshotBytes() {
    constexpr std::uint32_t headerSize = 128;
    constexpr std::uint32_t sourceRecordSize = 64;
    constexpr std::uint32_t resourceRecordSize = 48;
    constexpr std::uint32_t chainRecordSize = 32;
    constexpr std::uint64_t sourceOffset = 128;
    constexpr std::uint64_t resourceOffset = 256;
    constexpr std::uint64_t chainOffset = 352;
    constexpr std::uint64_t stringOffset = 384;

    const std::u16string weakPath = u"C:\\Mods\\Weak.package";
    const std::u16string winnerPath = u"C:\\Mods\\Winner\U0001F600.package";
    const std::uint64_t weakBytes = weakPath.size() * 2;
    const std::uint64_t winnerBytes = winnerPath.size() * 2;
    const std::uint64_t stringSize = weakBytes + winnerBytes;
    const std::uint64_t totalSize = stringOffset + stringSize;
    std::vector<unsigned char> bytes(static_cast<std::size_t>(totalSize), 0);

    const unsigned char magic[8] = {'T', 'S', '4', 'A', 'R', 'S', 'N', 0};
    std::memcpy(bytes.data(), magic, sizeof(magic));
    Put<std::uint32_t>(bytes, 8, 2);
    Put<std::uint32_t>(bytes, 12, headerSize);
    Put<std::uint32_t>(bytes, 16, 0x00000001u | 0x00000002u);
    Put<std::uint64_t>(bytes, 24, 2);
    Put<std::uint64_t>(bytes, 32, 2);
    Put<std::uint64_t>(bytes, 40, 1);
    Put<std::uint64_t>(bytes, 48, sourceOffset);
    Put<std::uint64_t>(bytes, 56, resourceOffset);
    Put<std::uint64_t>(bytes, 64, chainOffset);
    Put<std::uint64_t>(bytes, 72, stringOffset);
    Put<std::uint64_t>(bytes, 80, stringSize);
    Put<std::uint32_t>(bytes, 88, sourceRecordSize);
    Put<std::uint32_t>(bytes, 92, resourceRecordSize);
    Put<std::uint32_t>(bytes, 96, chainRecordSize);
    Put<std::uint64_t>(bytes, 104, totalSize);

    Put<std::uint64_t>(bytes, sourceOffset, 0);
    Put<std::uint32_t>(bytes, sourceOffset + 8, static_cast<std::uint32_t>(weakBytes));
    Put<std::uint64_t>(bytes, sourceOffset + sourceRecordSize, weakBytes);
    Put<std::uint32_t>(
        bytes,
        sourceOffset + sourceRecordSize + 8,
        static_cast<std::uint32_t>(winnerBytes));

    constexpr std::uint32_t typeId = 0x12345678u;
    constexpr std::uint32_t groupId = 0x90ABCDEFu;
    constexpr std::uint64_t instanceId = 0x1122334455667788ull;
    for (std::uint32_t index = 0; index < 2; ++index) {
        const std::uint64_t record = resourceOffset + index * resourceRecordSize;
        Put<std::uint32_t>(bytes, record, typeId);
        Put<std::uint32_t>(bytes, record + 4, groupId);
        Put<std::uint64_t>(bytes, record + 8, instanceId);
        Put<std::uint32_t>(bytes, record + 16, index);
        Put<std::uint32_t>(bytes, record + 20, index + 10);
        Put<std::uint32_t>(bytes, record + 24, 1000 + index * 100);
        Put<std::uint32_t>(bytes, record + 28, 64 + index);
        Put<std::uint32_t>(bytes, record + 32, 128 + index);
        Put<std::uint16_t>(bytes, record + 36, static_cast<std::uint16_t>(index));
        Put<std::uint16_t>(bytes, record + 38, 1);
    }

    Put<std::uint32_t>(bytes, chainOffset, typeId);
    Put<std::uint32_t>(bytes, chainOffset + 4, groupId);
    Put<std::uint64_t>(bytes, chainOffset + 8, instanceId);
    Put<std::uint64_t>(bytes, chainOffset + 16, 0);
    Put<std::uint32_t>(bytes, chainOffset + 24, 2);

    PutUtf16(bytes, stringOffset, weakPath);
    PutUtf16(bytes, stringOffset + weakBytes, winnerPath);

    return bytes;
}

std::wstring WriteSnapshot(const std::vector<unsigned char>& bytes) {
    wchar_t tempDirectory[MAX_PATH]{};
    if (GetTempPathW(MAX_PATH, tempDirectory) == 0) {
        throw std::runtime_error("GetTempPathW failed");
    }
    const std::wstring path = std::wstring(tempDirectory)
        + L"ts4accel-snapshot-test-" + std::to_wstring(GetCurrentProcessId()) + L".bin";
    std::ofstream output(std::filesystem::path(path), std::ios::binary | std::ios::trunc);
    output.write(
        reinterpret_cast<const char*>(bytes.data()),
        static_cast<std::streamsize>(bytes.size()));
    output.close();
    if (!output) {
        throw std::runtime_error("failed to write test snapshot");
    }
    return path;
}

int Fail(const char* message) {
    std::cerr << message << '\n';
    RemoveCompiledSnapshot();
    return 1;
}
} // namespace

int wmain() {
    std::wstring snapshot;
    try {
        snapshot = WriteSnapshot(MakeSnapshotBytes());
    } catch (const std::exception& error) {
        std::cerr << error.what() << '\n';
        return 1;
    }
    _wputenv_s(L"TS4ACCEL_SNAPSHOT", snapshot.c_str());

    CompiledSnapshotStats stats{};
    if (!InstallCompiledSnapshot(&stats)) {
        DeleteFileW(snapshot.c_str());
        return Fail("InstallCompiledSnapshot rejected a valid v2 snapshot");
    }
    if (stats.sourceCount != 2 || stats.resourceCount != 2 || stats.uniqueTgiCount != 1) {
        DeleteFileW(snapshot.c_str());
        return Fail("compiled snapshot statistics are incorrect");
    }

    CompiledResourceLocation winner{};
    if (!FindCompiledResource(
            0x12345678u,
            0x90ABCDEFu,
            0x1122334455667788ull,
            &winner)) {
        DeleteFileW(snapshot.c_str());
        return Fail("winner lookup failed");
    }
    if (winner.sourceIndex != 1 || winner.sourceEntryIndex != 11 || winner.sourceOffset != 1100) {
        DeleteFileW(snapshot.c_str());
        return Fail("lookup did not return the strongest override");
    }
    if (FindCompiledResource(1, 2, 3, &winner)) {
        DeleteFileW(snapshot.c_str());
        return Fail("lookup returned a resource for a missing TGI");
    }

    const char16_t* pathView = nullptr;
    std::size_t characterCount = 0;
    if (!GetCompiledSourcePathUtf16(1, &pathView, &characterCount)) {
        DeleteFileW(snapshot.c_str());
        return Fail("source path lookup failed");
    }
    if (std::u16string(pathView, characterCount) != u"C:\\Mods\\Winner\U0001F600.package") {
        DeleteFileW(snapshot.c_str());
        return Fail("source path lookup returned the wrong path");
    }

#ifdef _WIN32
    const wchar_t* nativePath = nullptr;
    if (!GetCompiledSourcePath(1, &nativePath, &characterCount) ||
        std::wstring(nativePath, characterCount) != L"C:\\Mods\\Winner\U0001F600.package") {
        return Fail("native wchar_t path view differs from UTF-16 wire format");
    }
#endif
    RemoveCompiledSnapshot();
    DeleteFileW(snapshot.c_str());

    std::vector<std::pair<std::string, std::vector<unsigned char>>> malformed;
    const auto add64 = [&](const char* label, std::size_t offset, std::uint64_t value) {
        auto bytes = MakeSnapshotBytes();
        Put(bytes, offset, value);
        malformed.emplace_back(label, std::move(bytes));
    };
    const auto add32 = [&](const char* label, std::size_t offset, std::uint32_t value) {
        auto bytes = MakeSnapshotBytes();
        Put(bytes, offset, value);
        malformed.emplace_back(label, std::move(bytes));
    };
    add64("overflowing chain start", 352 + 16, std::numeric_limits<std::uint64_t>::max());
    add32("overflowing chain count", 352 + 24, std::numeric_limits<std::uint32_t>::max());
    add32("empty chain", 352 + 24, 0);
    add64("chain gap", 352 + 16, 1);
    add32("uncovered resource", 352 + 24, 1);
    add32("chain key mismatch", 352, 1);
    add32("invalid source index", 256 + 16, 2);
    add32("descending resource TGI", 256 + 48, 1);
    add32("mixed keys within chain", 256 + 48, 0x12345679u);
    auto precedence = MakeSnapshotBytes();
    Put<std::uint32_t>(precedence, 256 + 16, 1);
    Put<std::uint32_t>(precedence, 256 + 48 + 16, 0);
    malformed.emplace_back("descending source precedence", std::move(precedence));
    auto entryOrder = MakeSnapshotBytes();
    Put<std::uint32_t>(entryOrder, 256 + 48 + 16, 0);
    Put<std::uint32_t>(entryOrder, 256 + 48 + 20, 9);
    malformed.emplace_back("descending source entry precedence", std::move(entryOrder));
    add64("out of range source path", 128, std::numeric_limits<std::uint64_t>::max());
    add64("unaligned source path", 128, 1);
    add32("odd UTF-16 byte count", 128 + 8, 1);
    add64("overflowing source table", 24, std::numeric_limits<std::uint64_t>::max());
    add64("overlapping tables", 56, 128);
    add64("unaligned string table", 72, 385);
    auto twoChains = MakeSnapshotBytes();
    twoChains.insert(twoChains.begin() + 384, 32, 0);
    Put<std::uint64_t>(twoChains, 40, 2);
    Put<std::uint64_t>(twoChains, 72, 416);
    Put<std::uint64_t>(twoChains, 104, twoChains.size());
    Put<std::uint32_t>(twoChains, 256 + 48, 0x12345679u);
    Put<std::uint32_t>(twoChains, 352 + 24, 1);
    Put<std::uint32_t>(twoChains, 384, 0x12345679u);
    Put<std::uint32_t>(twoChains, 384 + 4, 0x90ABCDEFu);
    Put<std::uint64_t>(twoChains, 384 + 8, 0x1122334455667788ull);
    Put<std::uint64_t>(twoChains, 384 + 16, 1);
    Put<std::uint32_t>(twoChains, 384 + 24, 1);
    snapshot = WriteSnapshot(twoChains);
    _wputenv_s(L"TS4ACCEL_SNAPSHOT", snapshot.c_str());
    if (!InstallCompiledSnapshot(&stats) || stats.uniqueTgiCount != 2 ||
        !FindCompiledResource(0x12345679u, 0x90ABCDEFu, 0x1122334455667788ull, &winner) ||
        winner.sourceIndex != 1) {
        return Fail("valid multi-chain snapshot failed");
    }
    RemoveCompiledSnapshot();
    DeleteFileW(snapshot.c_str());
    auto chainOrder = twoChains;
    Put<std::uint32_t>(chainOrder, 384, 0x12345677u);
    malformed.emplace_back("descending chain order", std::move(chainOrder));
    auto duplicateChain = twoChains;
    Put<std::uint32_t>(duplicateChain, 384, 0x12345678u);
    malformed.emplace_back("duplicate chain key", std::move(duplicateChain));
    auto overflow = MakeSnapshotBytes();
    Put<std::uint64_t>(overflow, 352 + 16, std::numeric_limits<std::uint64_t>::max());
    Put<std::uint32_t>(overflow, 352 + 24, 3);
    malformed.emplace_back("wrapped in-bounds winner", std::move(overflow));
    auto shortFile = MakeSnapshotBytes();
    shortFile.resize(127);
    malformed.emplace_back("truncated header", std::move(shortFile));
    for (const auto& [label, bytes] : malformed) {
        snapshot = WriteSnapshot(bytes);
        _wputenv_s(L"TS4ACCEL_SNAPSHOT", snapshot.c_str());
        if (InstallCompiledSnapshot(&stats)) {
            RemoveCompiledSnapshot();
            DeleteFileW(snapshot.c_str());
            std::cerr << "Accepted malformed snapshot: " << label << '\n';
            return 1;
        }
        if (FindCompiledResource(0x12345678u, 0x90ABCDEFu, 0x1122334455667788ull, &winner)) {
            return Fail("failed install left stale snapshot lookup available");
        }
        DeleteFileW(snapshot.c_str());
    }
    std::cout << "Rejected " << malformed.size() << " malformed snapshot fixtures\n";
    return 0;
}
