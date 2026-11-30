# Runtime validation layers

Run the Windows release configuration used for the distributable:

```powershell
cmake -S runtime -B build/runtime -A x64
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

Passing these tests proves bounded hook behavior in a synthetic Windows host.
It does not prove the Rust launcher's remote injection into Sims, current-game
compatibility, actual mod conflict winners, save/restart behavior, external
modding-tool interoperability, reparse-point race safety, or faster game loading.
Those exact-release game and protected-data acceptance gates remain separate.
