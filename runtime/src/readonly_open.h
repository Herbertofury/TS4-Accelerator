#pragma once

#include <cstdint>
#include <utility>

namespace ts4accel {
// Redirected files are sealed inputs, including Resource.cfg and passthrough
// packages. Some generations share output hardlinks: no mutating handle may
// ever be issued, regardless of the optional generated-package cache policy.
constexpr bool IsReadOnlyRedirectedOpen(
    std::uint32_t access, std::uint32_t creation, std::uint32_t flags) noexcept {
    constexpr std::uint32_t openExisting = 3u;
    constexpr std::uint32_t deleteOnClose = 0x04000000u;
    constexpr std::uint32_t readOnlyAccess =
        0x80000000u | // GENERIC_READ
        0x20000000u | // GENERIC_EXECUTE
        0x00020000u | // READ_CONTROL
        0x00100000u | // SYNCHRONIZE
        0x00000001u | // FILE_READ_DATA / FILE_LIST_DIRECTORY
        0x00000008u | // FILE_READ_EA
        0x00000020u | // FILE_EXECUTE / FILE_TRAVERSE
        0x00000080u;  // FILE_READ_ATTRIBUTES
    // Fail closed for unknown access bits as well as all write/delete/security
    // rights, MAXIMUM_ALLOWED, and GENERIC_ALL. Metadata-only access=0 is safe.
    return creation == openExisting && (access & ~readOnlyAccess) == 0 &&
        (flags & deleteOnClose) == 0;
}

template <typename Open, typename Deny>
auto GuardReadOnlyRedirectedOpen(std::uint32_t access, std::uint32_t creation,
    std::uint32_t flags, Open&& open, Deny&& deny) {
    if (!IsReadOnlyRedirectedOpen(access, creation, flags)) {
        return std::forward<Deny>(deny)();
    }
    return std::forward<Open>(open)();
}
} // namespace ts4accel
