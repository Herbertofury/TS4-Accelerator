# Troubleshooting

## Accelerator refuses the workspace

Treat this as a safety feature. Verify the workspace does not intersect Documents\Electronic Arts\The Sims 4, Mods/Saves/Tray, the game installation, or a reparse/symlink path that escapes the workspace.

Use the exact paths printed by `doctor` and the launcher. Keep portable or
explicit workspace choices outside all protected roots. Do not edit a guard
merely to make an unsafe path pass.

## Package becomes passthrough

Inspect the parser reason. Corrupt/ambiguous DBPF structures, duplicate TGIs inside one source package, unsupported layout, or range/size violations should not be force-merged merely to improve the “merged count.”

## Game does not resume

Inspect injection/handshake diagnostics. Never bypass the handshake and resume with a half-installed runtime.

Check the session-specific `state/runtime-<session>.ready` or `.failed` file
and `logs/runtime.log`. An old session's marker cannot authorize a new launch.
A ready marker confirms the runtime initialization path, not menu readiness or
game compatibility. A failed launch attempts to terminate its own suspended
child and confirm exit; if that confirmation fails, inspect that exact reported
PID before trying again. Do not close unrelated game processes.

## Source read lease or final freshness check fails

Close editors/updaters that hold write access and retry preparation on a stable
profile. A changed/added/deleted package, changed Resource.cfg, renamed ancestor
or ambiguous identity must not resume an obsolete generated view. An unavailable
journal does not disable the mandatory full inventory/configuration check.
If the original game works, use its ordinary launch while preserving the error
and workspace evidence for diagnosis.

## Game analysis fails or reports an unknown pair

Select the actual standard or FPB executable and keep its exact matching
Simulation DLL alongside it. Finish an EA/Steam update or repair before
inspection. `analyze-game` errors on unsupported or malformed declared PE data;
it does not unpack protected code. Unavailable declared import names remain
unresolved. Unknown hashes are identities to qualify, not evidence that a guessed
hook is safe.

## “Faster” result changes content

That benchmark fails. Compare Resource.cfg ordering and conflict winners first; do not tune further until equivalence is restored.

## Cache seems stale

Use source path/size/write-time/parser-version/index metadata and content-addressed generated identity to determine why reuse occurred. A one-package change should rebuild only what its dependency/conflict plan requires.

Use `--full-hash` when an explicit content recheck is needed. Corrupt parsed
metadata is reparsed from the unchanged source; do not modify source packages
or erase unrelated user caches as a diagnostic shortcut.

## Build or test fails

Run `scripts/build.ps1` from a Windows x64 developer environment and retain the
first failed required command. Missing Python, PowerShell, the checksum module,
MSVC/SDK or CMake is a concrete prerequisite failure, not a skipped green gate.
Native fixture failures retain their disposable directory for diagnosis. Compare
the CLI version, DLL version and `out/BUILD-INFO.json` before reusing an artifact.
