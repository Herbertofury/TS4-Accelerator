# Runtime audit and portable regression results, 2026-10-11

## Fixed in this pass

- `path_redirect.cpp` previously classified a reserved-name prefix as ownership without checking path components. A request such as `Mods\\__TS4Accel\\..\\outside.package` could escape the reserved output directory after Win32 normalization and incorrectly receive generated-package policy. The new `path_policy.cpp` rejects dot components, trailing-dot/space aliases, duplicate separators, alternate streams, reserved DOS device names, control characters, wildcard directory components, and ambiguous extended-path slash forms. Unrecognized paths are passed through unchanged, not remapped.
- Redirected output now retains the configured shadow root's extended-length prefix, instead of stripping it before opening. Comparison normalization remains separate from the output root.
- ANSI redirects respect the process's ANSI/OEM file-API mode via `AreFileApisANSI`.
- The default runtime variable is observe, matching environment parsing and documentation.
- Cache-policy tests used `assert`, removing their verification under the Release configuration used by Windows CI. They now use always-active checks. A dedicated path-policy test is registered with CTest, and portable tests also execute both policies with `NDEBUG`.

Tests include valid config/package/directory/enumeration paths, regular/extended/UNC roots, ordinary slash forms, ASCII case differences, ownership prefix collisions, traversal/alias/stream rejection, all mutating access bits, non-OPEN_EXISTING dispositions, and bit-exact preservation of unrelated flags in each cache mode.

- Snapshot installation now checks every source-path range, sorted resources and source-entry precedence, strictly sorted contiguous chains, complete resource coverage, and chain/resource TGI agreement. Lookup independently checks chain bounds before addition. The wrapped-winner bug was reproduced before fixing it: `UINT64_MAX + 3 - 1` incorrectly selected valid resource index 1.
- The snapshot fixture now writes explicit 16-bit little-endian code units, including a surrogate-pair path. `GetCompiledSourcePathUtf16` exposes the portable wire view; the original native Windows `wchar_t` API remains available unchanged through a checked wrapper. Malformed fixtures exercise overflow, truncation, invalid offsets/counts, ordering, coverage, and stale-state failure.

## Executed evidence

`bash tools/test_snapshot_runtime_posix.sh` passes snapshot shim, cache-policy, Release cache-policy, and Release path-policy tests with `-Wall -Wextra -Werror`.

Negative-control builds with `NDEBUG` fail as intended when component rejection or cache-flag normalization is removed. This verifies the regression checks actually run in Release mode.

Both pure policy suites and the snapshot suite pass AddressSanitizer and UndefinedBehaviorSanitizer. LeakSanitizer cannot run under this sandbox's ptrace environment; `ASAN_OPTIONS=detect_leaks=0` was used for those runs. No claim of a leak check is made.

## Remaining native gates and audit observations

1. The initial audit found an unbounded injection wait, ignored wait/termination errors, and pointer-sized module return interpreted through a 32-bit thread exit code. The launcher has since been updated with bounded waits, explicit cleanup verification, safe retention of an in-flight loader argument, and readiness-handshake activation proof. Those changes still need native failure-injection tests.
2. Injection now resolves the system export using mapped-image backing-path/PE identity, checked RVA relocation, executable region/full entry bounds and 16-byte entry parity, without relying on initialized Toolhelp loader lists. Uncertain or absent pre-loader mappings fail closed. This is an entry compatibility check, not whole-module authentication or signature proof: MEM_IMAGE can still describe copy-on-write-modified pages. Native suspended-launch and cleanup behavior remain unverified.
3. Lexical path checks do not prove filesystem reparse-point containment. Native fixtures must test redirects, reparse points, Unicode/case behavior, relative paths, long paths, original-open fallback flags, access/share/security parameters, last-error behavior, and injected suspended-process cleanup. Do not infer real TS4 call patterns from these unit tests.

## Windows cross-compilation and execution limits

A workspace-local toolchain was assembled from official Debian repository packages, with each package SHA-256 checked against Debian's package metadata. No system packages, admin settings, or security settings were changed. CMake 3.31.6 and MinGW GCC 14 successfully built the complete runtime DLL and all three Windows test executables in Release mode with `-Wall -Wextra -Werror` for C++.

The cross-build exposed and fixed a MinGW test linkage issue: the snapshot test's `wmain` requires `-municode`. CMake now enables that only under MinGW and uses the intended unprefixed DLL filename on both Windows compilers. MinHook remains pinned to official tag v1.3.4, commit `c3fcafdc10146beb5919319d0683e44e3c30d537`.

All outputs were inspected as PE32+ x86-64 binaries. These are compile-test artifacts, not certified release binaries. The MinGW DLL imports `libwinpthread-1.dll`, `libgcc_s_seh-1.dll`, and `libstdc++-6.dll` in addition to Windows libraries.

Official Debian Wine 10 packages were also extracted locally for fixture-only execution. Initial bootstrap aborted with `free(): invalid pointer` (exit 134). Static source/dependency inspection identified and repaired two workspace-only setup defects:

- Debian's temporary-directory patch retrieves `TMPDIR` using `secure_getenv` but later frees that pointer. Running only the Wine child with `TMPDIR` unset selects its allocated `/tmp` fallback and removes the abort. No global environment was changed.
- Wine prefers its adjacent `wineserver` wrapper before the `WINESERVER` override. The extracted wrapper hardcoded system `/usr/lib/wine` paths. Those two paths were relocated to the workspace's verified official binaries; the original wrapper and exact diff were preserved. No ELF binary was modified.

With both fixes, bootstrap reaches `wineserver: socket: Operation not permitted` (exit 1). This explicit sandbox denial is the final blocker. No tracing/security settings were changed, no escalation or alternate transport was attempted, and no further Wine execution is planned in this environment. A diagnostic `strace` attempt was also denied before launching the child. Core ELF dependencies/relocations and vendor version/help commands checked successfully, but no Windows fixture or CLI actually executed. Native Windows and Wine execution remain unverified.

Raw bootstrap logs, dependency diagnosis, original wrapper, and relocation diff are retained in the validation evidence. The exact Wine invocation and child-only environment are recorded in `WINE_BOOTSTRAP_DIAGNOSIS.txt`. The Wine diagnosis involved brief activity during approximately 19:15–19:17 UTC; the separate performance worker was notified to discard affected timing pairs and confirmed that Wine activity had ended.

Primary bootstrap sources: [Debian temporary-directory patch](https://sources.debian.org/src/wine/10.0~repack-6/debian/patches/fixes/temporary-directory.patch) and [Wine loader server-search order](https://raw.githubusercontent.com/wine-mirror/wine/wine-10.0/dlls/ntdll/unix/loader.c).

Existing `windows-2022` GitHub Actions configuration remains a viable native build/CTest route if an authorized repository/runner is available. Cross-compilation or Wine cannot certify native Windows behavior. Real TS4 launch/save/conflict benchmarks still require an actual Windows game environment. Full runtime snapshot validation is linear in the snapshot size; its safety cost must be included in real launch timings.

## Primary API references

- https://learn.microsoft.com/en-us/windows/win32/api/synchapi/nf-synchapi-waitforsingleobject
- https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-createremotethread
- https://learn.microsoft.com/en-us/windows/win32/api/libloaderapi/nf-libloaderapi-loadlibraryw
- https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-arefileapisansi
- https://learn.microsoft.com/en-us/windows/win32/fileio/naming-a-file
