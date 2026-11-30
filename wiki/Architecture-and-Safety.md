# Architecture & Safety

## Source of truth

The real Sims 4 Mods/Saves/Tray/game installation remains authoritative and must not be rewritten by the accelerator.

Generated state belongs under `%LOCALAPPDATA%\TS4Accelerator` or another explicitly safe accelerator workspace.

The current source lineage is recovered 0.7.0 plus the 0.7.1-dev.1 changes.
Architecture described here is implemented source behavior; current-game
qualification is tracked separately in
[Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint).

## Redirect scope

The runtime may redirect only accelerator-owned package namespace/Resource.cfg paths required for the accelerated view. Original `.ts4script`, mod config/data and normal user files must remain visible.

The six Win32 detours cover CreateFileA/W, GetFileAttributesW,
GetFileAttributesExW and FindFirstFileW/ExW. The classifier recognizes the exact
root Resource.cfg and reserved `__TS4Accel` subtree; ambiguous dot components,
streams, device names and prefix collisions are not reinterpreted as owned
paths. Redirected files permit only supported read-only opens with
`OPEN_EXISTING`. Other file activity retains the original API route.

Each detour preserves the original API's error state and forwarding parameters.
The `observe` cache policy remains default. Opt-in `normalize` removes only
explicit no-buffering/write-through flags from immutable generated-package
reads and retries the original flags if that attempt fails. The first-use log
messages remain synchronous and bounded; their cost is a measurement target,
not an established cause of game stutter.

## Suspended startup

The launcher keeps the primary game thread suspended through runtime readiness
and final source proof. A freshly created Windows process may not yet map the
system loader needed for the verified DLL-load call. The owned minimal-thread
bootstrap initializes loader state, then the launcher repeats its full image
identity, address-range and code-byte checks. It does not substitute the local
process's function address for an unverified remote address.

Primary-thread suspension does not prevent normal loader and DLL/TLS
initialization. Microsoft documents these
[remote-thread side effects](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-createremotethread).
The synthetic startup test checks readiness before its application body; exact
game qualification must also examine game-owned initialization and any earlier
mod-file access. No claim of compatibility follows from bootstrap success alone.

## Source freshness and publication

Preparation captures Resource.cfg bytes, source identities, complete package
inventory and load order. The final check is mandatory before publishing new
shadow/snapshot state and before resuming a suspended game. An unavailable
journal is an optional-shortcut failure, not permission to skip source proof.

On Windows, source/configuration file handles deny writers and replacement
during this boundary. Known ancestor directory handles deny renames. New
children can still appear, so full inventory enumeration and any supported
journal fence remain necessary. The directory tree is not claimed to be an
atomic filesystem snapshot. Leases are retained through successful resume;
optional checkpoint writes and success diagnostics follow it.

Generated state is published only after its validation and final source check.
The workspace lease prevents a second accelerated process or rebuild from
changing a generation in use. A failure must preserve the prior usable state
and the original user files.

## Fail-closed rules

- Hook/handshake uncertainty -> do not resume into a partially active accelerator.
- DBPF parse uncertainty -> passthrough or reject; never silently reinterpret.
- Resource.cfg ordering ambiguity -> stop instead of guessing.
- Source changed during generation -> invalidate/abort.
- Workspace intersects protected/reparse-escaped path -> block writes.

## Release architecture

Physical generated DBPF shadow units + narrow redirection remain the conservative release path. No-copy virtual DBPF, decompression interposition and arbitrary hot activation stay experimental until the conservative path has real proof.

The compiled TGI snapshot is mapped read-only as staged adapter data. Its
presence does not mean the game uses it instead of parsing packages. No private
resource-manager addresses, structures, allocators, interpreter replacements
or decompression ABI are inferred from exported names or static strings.
