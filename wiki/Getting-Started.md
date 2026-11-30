# Getting Started

These instructions target the **0.7.1-dev.1 development checkpoint** and
controlled qualification. A compiled public release is still gated on real-game
acceptance. The real Mods tree remains the source of truth; generated packages,
cache, snapshots and logs belong in a separate workspace.

## Build and identify the artifact

Use Windows x64 with Visual Studio C++ build tools/Windows SDK, CMake 3.24 or
newer, the Rust toolchain selected by `rust-toolchain.toml`, PowerShell 7 and
Python 3.10 or newer with the pinned `blake3` validation dependency used by CI.
From the repository root:

```powershell
.\scripts\build.ps1 -Configuration Release
.\out\ts4accel.exe --version
```

The build script runs format, lint, tests, independent validators, the MSVC DLL
build and CTest before copying artifacts into `out`. It writes a build receipt
and compares the DLL version with the CLI version. A failing required command
stops the build. Keep the receipt and artifact hashes with any test evidence.

## Inspect without launching

Set these variables to the actual selected paths. For game qualification, `$Mods`
must belong to the separately verified disposable test profile; selecting a
different Mods directory alone does not isolate Sims Saves, Tray or Documents.

```powershell
$Game = '<full path to TS4_x64.exe or TS4_x64_fpb.exe>'
$Mods = '<full path to the selected test Mods folder>'
$Workspace = '<separate accelerator-owned workspace>'

.\out\ts4accel.exe analyze-game --game $Game
.\out\ts4accel.exe doctor --game $Game --mods $Mods --workspace $Workspace
.\out\ts4accel.exe scan --mods $Mods --workspace $Workspace
.\out\ts4accel.exe build --mods $Mods --workspace $Workspace
```

`analyze-game` reads the chosen EXE and same-directory standard/FPB Simulation
companion and prints JSON with SHA-256 identities, PE metadata and declared
imports/exports. Close update/repair operations first. The report does not load
either file or establish game compatibility. `doctor` checks inputs;
`scan` records metadata; `build` generates and verifies the physical shadow.
None of these commands starts the game.

Use `--resource-cfg <path>` on scan/build/launch when an explicit configuration
is required. A supplied missing configuration is an error. `--full-hash` forces
content hashing where the supported identity shortcut would otherwise apply.

## Controlled game qualification

Before a launch, verify disposable user-data isolation, preserve a recoverable
baseline of all protected roots, and run the same profile normally. The existing
Mods audit can capture and compare that root:

```powershell
.\scripts\safety-audit.ps1 -Mods $Mods -Workspace $Workspace
.\scripts\run.ps1 -Game $Game -Mods $Mods -Workspace $Workspace -CachePolicy observe
# After the game has exited:
.\scripts\safety-audit.ps1 -Mods $Mods -Workspace $Workspace -Compare
```

That script audits Mods; it does not by itself back up or validate Saves, Tray,
Screenshots or the installation. Include those roots in the broader qualification
record. `start.ps1` is a convenience entry point with path discovery; use explicit
paths for controlled tests.

The launcher builds/reuses the verified shadow, starts the selected game
suspended, loads the DLL, waits for session-specific readiness, performs the
mandatory final source/configuration check, and only then resumes. A lease,
freshness or handshake failure must be resolved or followed by an ordinary
non-accelerated launch; do not bypass it.

## Stop and roll back

Close the test game and use its ordinary EA/Steam shortcut for a baseline launch.
The runtime is process-local; it does not install replacement game DLLs or edit
the original Mods configuration on disk. Retain the workspace and failed-run
evidence until reviewed. Remove only positively identified generated workspace
data when no accelerated process holds it. Follow
[Troubleshooting](https://github.com/Herbertofury/TS4-Accelerator/wiki/Troubleshooting)
for specific failures and
[Performance Acceptance](https://github.com/Herbertofury/TS4-Accelerator/wiki/Performance-Acceptance)
for matched measurements.
