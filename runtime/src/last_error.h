#pragma once

#include <windows.h>

#include <utility>

namespace ts4accel {
// Construct before path conversions and other temporaries. The caller's error
// reaches each real API call, and that API's error survives all local cleanup.
// Some successful Win32 calls leave LastError unchanged, so preserving only
// failure codes or clearing it to ERROR_SUCCESS would change their contract.
class LastErrorState final {
public:
    LastErrorState() noexcept : incoming_(GetLastError()), result_(incoming_) {}
    ~LastErrorState() noexcept { SetLastError(result_); }

    LastErrorState(const LastErrorState&) = delete;
    LastErrorState& operator=(const LastErrorState&) = delete;

    template <typename Operation>
    auto Invoke(Operation&& operation) {
        SetLastError(incoming_);
        const auto result = std::forward<Operation>(operation)();
        result_ = GetLastError();
        return result;
    }

    DWORD Result() const noexcept { return result_; }

private:
    const DWORD incoming_;
    DWORD result_;
};
} // namespace ts4accel
