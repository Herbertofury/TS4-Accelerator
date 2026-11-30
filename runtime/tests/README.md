# Runtime validation layers

Run the Windows release configuration used for the distributable:

```powershell
cargo build --locked --release --workspace
cmake -S runtime -B build/runtime -A x64 -DTS4ACCEL_CLI="$((Get-Location).Path)/target/release/ts4accel.exe"
cmake --build build/runtime --config Release
ctest --test-dir build/runtime -C Release --output-on-failure
```

`production_hook_contracts` compiles the production detour bodies into a test
executable with deterministic original-API functions. It checks all six hooks,
redirected and unrelated paths, successful calls which preserve or explicitly
change last-error (including zero), failures, parameters and output pointers,
read-only denial, both CreateFile retry paths, FindFirstFileEx fallback, bounded
diagnostic messages, cleanup order and 4,000 concurrent calls. Assertions remain
active in Release builds. It does not install MinHook or execute the game.

`native_dll_observe` and `native_dll_normalize` launch a disposable child process
which loads the actual built `ts4accel_runtime.dll`. The child checks the runtime
ready handshake and calls real Windows APIs through installed MinHook detours:

- Resource.cfg and reserved package paths resolve to the shadow bytes.
- Both FindFirstFile variants enumerate the generated package directory.
- ReadFile and a read-only memory mapping consume the same package bytes.
- Write/create/delete-on-close requests for redirected files are rejected.
- Unrelated packages, scripts, nested config files, prefix-collision paths and
  ordinary writes retain their original routing.
- Unicode paths, ANSI opens where representable, file attributes, share modes,
  handle inheritance and native last-error behavior are preserved.
- The opt-in normalize policy permits a small unaligned read from a generated
  package originally opened with explicit cache-bypass flags.

The unhooked parent verifies original and generated fixture contents after the
child exits, then removes its own temporary directory. The DLL remains loaded
until process exit; this test does not pretend live unload is supported. Failed
fixture directories remain available for diagnosis. Fixtures contain only
synthetic test bytes and no vendor game assets.

The parent also reads the built DLL's native version resource and checks its
numeric version, full version text and prerelease flag against Cargo's workspace
version. CMake derives the resource and test expectations from that single
manifest, including reconfiguration when it changes.

## Actual Rust launcher fixture

`actual_rust_launcher` invokes the built Rust CLI with `launch --full-hash` and
an original test executable named `TS4_x64.exe`, an original test companion
named `Simulation_x64.dll`, and the repository's synthetic DBPF corpus. The
fixture checks the real suspended process, verified remote-loader address,
remote DLL load, session-specific readiness, final source proof, and resume
path. After resume, the host requires a loaded runtime and the matching ready
marker before inspecting content, then verifies the generated Resource.cfg,
package enumeration, ordinary and mapped reads, write denial, and unrelated
file passthrough. The unhooked parent verifies source bytes after exit.

The freshly suspended fixture also requires the exact diagnostic that an owned
return-zero thread initialized process-loader state while the primary thread
remained suspended. This covers the observed native case where KernelBase is
not yet mapped. The launcher must then repeat its complete loader identity and
code checks before loading the runtime; successful thread creation alone is
insufficient.

The primary-thread boundary is distinct from DLL initialization. Microsoft's
[CreateRemoteThread documentation](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-createremotethread)
describes serialized startup and DLL entry-point side effects. Loader and
DLL/TLS initialization can occur before the application's primary entry point;
the synthetic fixture does not establish that those game-owned callbacks are
compatible with the runtime or never access mod data before hooks are ready.

The parent assigns the CLI to an owned kill-on-close Windows job before allowing
it to run; the launched fixture inherits that job. Named events hold the host
alive while the parent obtains a process handle, checks job membership, releases
it, and verifies its exit. Failure cleanup checks that the job has no active
processes. A failed launcher leaves its exact output and fixture directory for
diagnosis and is a failing test, including if the required system loader is not
yet mapped in a freshly suspended process.

`scripts/build.ps1` always supplies `TS4ACCEL_CLI`, making this a required gate in
the complete Windows pipeline. An explicitly supplied missing CLI fails CMake
configuration. A standalone DLL-only configure may omit the parameter; CMake
then clearly reports that launcher coverage is not configured.

The same configured pipeline also runs `native_pe_analyzer`. It invokes the
actual `analyze-game` command on the compiler-produced fixture pair and checks
its SHA-256/size against independent Python reads, AMD64/PE32+ metadata, complete
declared imports, the known companion import/export and a native file API import.
Inputs must remain unchanged and the report must explicitly remain unqualified.
This checks real compiler-produced PE tables without executing vendor code.

## Error-state contract

Every detour constructs `LastErrorState` before allocating path/conversion
objects. Each original API attempt receives the entry last-error value, and the
final attempted API's result and error survive cleanup. An intentional denied
open returns `ERROR_ACCESS_DENIED`. Cache-policy diagnostics retain their exact
once-only messages because the launch benchmark consumes them; their first-use
filesystem I/O remains a separate performance investigation.

This follows Microsoft's [GetLastError contract](https://learn.microsoft.com/en-us/windows/win32/api/errhandlingapi/nf-errhandlingapi-getlasterror):
the value belongs to the calling thread, useful values must be captured
immediately, and success behavior varies between APIs. Tests compare a native
redirected open against the same physical target; they do not impose invented
success-error values on Windows.

## Proof boundary

Passing these tests proves bounded hook behavior and, when the actual launcher
fixture is configured and passes, the launch protocol in a synthetic Windows host.
It does not prove the Rust launcher's remote injection into Sims, current-game
compatibility, actual mod conflict winners, save/restart behavior, external
modding-tool interoperability, reparse-point race safety, or faster game loading.
Those exact-release game and protected-data acceptance gates remain separate.
