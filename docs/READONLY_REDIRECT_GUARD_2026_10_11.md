# Read-only redirected opens: correction and regression evidence

## Defect and impact

The original cache policy declined flag normalization for writable requests but still passed those requests to the redirected shadow file. That allowed a caller to request writing, truncation, security changes, or deletion of a supposedly immutable generated/configuration/passthrough output.

Passthrough creation copies source files. Reuse can hardlink earlier shadow outputs, not original source files. The demonstrated boundary failure therefore concerned mutation of live or reused shadow generations, including rollback outputs. Original-source hardlink mutation was not established.

## Fix

Every recognized redirected CreateFileA/W request now passes the same read-only guard before cache-policy handling or any real open:

- Only OPEN_EXISTING is accepted.
- Access is limited to explicit read, execute, read-control, synchronize, and metadata-read rights; zero-access metadata opens remain valid.
- All write, append, delete, owner/DACL/SACL security access, MAXIMUM_ALLOWED, GENERIC_ALL, and unknown access bits are denied.
- FILE_FLAG_DELETE_ON_CLOSE is denied independently of access bits.
- Denial returns INVALID_HANDLE_VALUE with ERROR_ACCESS_DENIED and never retries the original path.
- Valid requests retain access/share/security/template/asynchronous parameters; the separately selected normalize policy may still remove only its two documented caching flags.

This gate applies to Resource.cfg and every recognized reserved-namespace redirect, independently of extension, generated-package classification, and cache mode. It is not an OS sandbox or a claim that every possible Windows mutation API has been intercepted.

## Evidence

`readonly_open_tests.cpp` uses a callback shim around the exact template guard used by the runtime. All rejected requests produce zero real-open callback invocations; valid requests invoke the callback once. The matrix covers all standard creation dispositions, write/delete/security rights, MAXIMUM_ALLOWED, unknown access bits, every individual flag bit, zero-access opens, and ordinary read/execute/metadata access.

The suite runs with NDEBUG, so checks remain active in Release. A negative-control build that bypasses the guard fails on the forbidden callback invocation. AddressSanitizer/UndefinedBehaviorSanitizer pass; LeakSanitizer remains unavailable under the sandbox's ptrace environment.

The complete DLL and four test executables cross-compile for Windows x64 Release with C++ warnings denied. Native Win32 constants are checked by compile-time assertions. No native Windows test execution is claimed; the previous Wine bootstrap failure remains unresolved.
