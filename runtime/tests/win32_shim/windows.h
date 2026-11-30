#pragma once

// Minimal test-only Win32 API shim used to execute the immutable snapshot
// reader on non-Windows CI. Production builds include the real Windows SDK.

#include <cerrno>
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <fcntl.h>
#include <string>
#include <sys/stat.h>
#include <unistd.h>

using BOOL = int;
using DWORD = std::uint32_t;
using HANDLE = void*;
using LPCWSTR = const wchar_t*;
using LPVOID = void*;

struct LARGE_INTEGER {
    long long QuadPart;
};

constexpr DWORD GENERIC_READ = 0x80000000u;
constexpr DWORD FILE_SHARE_READ = 0x00000001u;
constexpr DWORD FILE_SHARE_DELETE = 0x00000004u;
constexpr DWORD OPEN_EXISTING = 3u;
constexpr DWORD FILE_ATTRIBUTE_NORMAL = 0x00000080u;
constexpr DWORD FILE_FLAG_RANDOM_ACCESS = 0x10000000u;
constexpr DWORD PAGE_READONLY = 0x02u;
constexpr DWORD FILE_MAP_READ = 0x0004u;
constexpr DWORD MAX_PATH = 260u;

#define INVALID_HANDLE_VALUE reinterpret_cast<HANDLE>(static_cast<std::intptr_t>(-1))

namespace ts4accel_win32_shim {
enum class Kind { File, Mapping };

struct Handle {
    Kind kind;
    int fd;
};

inline std::string Narrow(const wchar_t* value) {
    std::string output;
    if (!value) {
        return output;
    }
    while (*value) {
        const auto code = static_cast<std::uint32_t>(*value++);
        output.push_back(code <= 0x7f ? static_cast<char>(code) : '?');
    }
    return output;
}

inline std::wstring Widen(const char* value) {
    std::wstring output;
    if (!value) {
        return output;
    }
    while (*value) {
        output.push_back(static_cast<unsigned char>(*value++));
    }
    return output;
}
} // namespace ts4accel_win32_shim

inline DWORD GetEnvironmentVariableW(LPCWSTR name, wchar_t* buffer, DWORD size) {
    const std::string narrowName = ts4accel_win32_shim::Narrow(name);
    const char* raw = std::getenv(narrowName.c_str());
    if (!raw) {
        return 0;
    }
    const std::wstring value = ts4accel_win32_shim::Widen(raw);
    const DWORD required = static_cast<DWORD>(value.size() + 1);
    if (!buffer || size == 0) {
        return required;
    }
    if (size < required) {
        return required;
    }
    std::memcpy(buffer, value.c_str(), required * sizeof(wchar_t));
    return static_cast<DWORD>(value.size());
}

inline int _wputenv_s(const wchar_t* name, const wchar_t* value) {
    const std::string narrowName = ts4accel_win32_shim::Narrow(name);
    const std::string narrowValue = ts4accel_win32_shim::Narrow(value);
    return ::setenv(narrowName.c_str(), narrowValue.c_str(), 1);
}

inline HANDLE CreateFileW(
    LPCWSTR path,
    DWORD,
    DWORD,
    void*,
    DWORD,
    DWORD,
    HANDLE) {
    const std::string narrowPath = ts4accel_win32_shim::Narrow(path);
    const int fd = ::open(narrowPath.c_str(), O_RDONLY);
    if (fd < 0) {
        return INVALID_HANDLE_VALUE;
    }
    return new ts4accel_win32_shim::Handle{ts4accel_win32_shim::Kind::File, fd};
}

inline BOOL GetFileSizeEx(HANDLE handle, LARGE_INTEGER* size) {
    if (!handle || handle == INVALID_HANDLE_VALUE || !size) {
        return 0;
    }
    const auto* typed = static_cast<ts4accel_win32_shim::Handle*>(handle);
    struct stat metadata {};
    if (::fstat(typed->fd, &metadata) != 0) {
        return 0;
    }
    size->QuadPart = metadata.st_size;
    return 1;
}

inline HANDLE CreateFileMappingW(HANDLE file, void*, DWORD, DWORD, DWORD, LPCWSTR) {
    if (!file || file == INVALID_HANDLE_VALUE) {
        return nullptr;
    }
    const auto* typed = static_cast<ts4accel_win32_shim::Handle*>(file);
    const int duplicated = ::dup(typed->fd);
    if (duplicated < 0) {
        return nullptr;
    }
    return new ts4accel_win32_shim::Handle{
        ts4accel_win32_shim::Kind::Mapping,
        duplicated,
    };
}

inline LPVOID MapViewOfFile(HANDLE mapping, DWORD, DWORD, DWORD, std::size_t) {
    if (!mapping || mapping == INVALID_HANDLE_VALUE) {
        return nullptr;
    }
    const auto* typed = static_cast<ts4accel_win32_shim::Handle*>(mapping);
    struct stat metadata {};
    if (::fstat(typed->fd, &metadata) != 0 || metadata.st_size < 0) {
        return nullptr;
    }
    const auto length = static_cast<std::size_t>(metadata.st_size);
    auto* bytes = static_cast<unsigned char*>(std::malloc(length == 0 ? 1 : length));
    if (!bytes) {
        return nullptr;
    }
    std::size_t completed = 0;
    while (completed < length) {
        const ssize_t read = ::pread(
            typed->fd,
            bytes + completed,
            length - completed,
            static_cast<off_t>(completed));
        if (read <= 0) {
            std::free(bytes);
            return nullptr;
        }
        completed += static_cast<std::size_t>(read);
    }
    return bytes;
}

inline BOOL UnmapViewOfFile(const void* view) {
    std::free(const_cast<void*>(view));
    return 1;
}

inline BOOL CloseHandle(HANDLE handle) {
    if (!handle || handle == INVALID_HANDLE_VALUE) {
        return 0;
    }
    auto* typed = static_cast<ts4accel_win32_shim::Handle*>(handle);
    ::close(typed->fd);
    delete typed;
    return 1;
}

inline DWORD GetTempPathW(DWORD size, wchar_t* buffer) {
    constexpr wchar_t value[] = L"/tmp/";
    constexpr DWORD length = static_cast<DWORD>((sizeof(value) / sizeof(value[0])) - 1);
    if (!buffer || size <= length) {
        return length + 1;
    }
    std::memcpy(buffer, value, sizeof(value));
    return length;
}

inline DWORD GetCurrentProcessId() {
    return static_cast<DWORD>(::getpid());
}

inline BOOL DeleteFileW(LPCWSTR path) {
    const std::string narrowPath = ts4accel_win32_shim::Narrow(path);
    return ::unlink(narrowPath.c_str()) == 0;
}
