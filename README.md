# TS4 Accelerator

**0.7.1-dev.1 — development build; current-game release qualification is pending.**

TS4 Accelerator is a Rust-first package-loading experiment for The Sims 4 on Windows x64. It builds a verified physical shadow of a Mods library in a separate workspace and uses a narrow native DLL to redirect the game to that generated view. The original packages, scripts, saves, Tray data, Resource.cfg and game installation stay in place.

The implementation targets repeated package discovery, DBPF index work, file-open overhead and incremental preparation. It does not replace the simulation engine or the embedded Python runtime. No Sims 4 launch-time or FPS improvement is claimed for this development build.

## Current state

The complete Cargo **0.7.0** checkpoint was recovered and verified before these changes. This revision adds:

- Mandatory complete inventory and exact Resource.cfg checks at publication and immediately before suspended-process resume, including paths without an NTFS journal.
- Windows source/configuration handles held through resume to reject pre-existing writers and prevent replacement or writes to known inputs during preparation.
- Physical path checks that reconcile ordinary, canonical and short Windows names before protecting game/user-data roots, including a workspace that has not been created yet.
- Fail-closed callback checks at shadow swap/seal and active snapshot publication, with prior generated state restored on failure.
- Allocation-free ASCII path comparisons with unchanged Unicode fallback and exact ordering. A paired 50,000-path Linux microbenchmark measures the sorting step only; see [optimization evidence](docs/evidence/optimization-review.md).
- Windows error-state preservation across the DLL's six file hooks, exact-original retries and preserved once-only cache-policy diagnostics.
- Native Windows fixtures that load the actual DLL in disposable child processes and test redirects, original-file visibility, write refusal, concurrency and version metadata.
- A required fixture that runs the actual Rust suspended launcher, including bounded system-loader initialization, verified remote injection, readiness before primary-thread resume and generated-package reads.
- A read-only `analyze-game` command for exact executable/Simulation DLL hashes and bounded PE metadata, imports and exports.
- Pinned Rust 1.100.1, an immutable MinHook revision, shared Cargo/DLL version metadata, and hash-verified development packaging.

[Validation and release gates](VALIDATION.md) distinguish portable tests, native Windows fixtures and real-game acceptance. The draft/package must not be represented as a game-qualified public release. The required current-game binary pair and a working Windows game-test environment were not available during this recovery.

## How the conservative path works

1. Resolve an independent workspace and reject overlap with protected user/game paths.
2. Discover packages under Resource.cfg rules, preserve deterministic precedence, and reject ambiguous linked/reparse input routes.
3. Reuse verified metadata or parse DBPF indexes read-only. Unsupported or unprovable packages remain byte-for-byte passthrough.
4. Plan content-addressed shards, prove effective resource winners and unique generated TGIs, and verify every copied compressed payload.
5. Publish generated packages and a sealed compiled resource snapshot transactionally, checking complete source/configuration freshness at publication boundaries.
6. Start the selected game with its primary thread suspended, initialize and verify the system loader if necessary, inject the runtime and require the session-specific ready handshake.
7. Check the complete inventory/configuration again, apply an available NTFS journal fence, then resume while holding known-file leases.
8. Redirect only the intended Resource.cfg and reserved generated-package paths. Scripts and unrelated mod data retain their original paths.

Directory handles do not freeze new child creation. The final inventory/journal checks narrow the mutation window but are not an atomic filesystem snapshot of a concurrently changing Mods tree. Close mod editors/updaters during preparation. A failed freshness check refuses accelerated resume; launch normally or retry after the source tree is stable.

The optional loader-initialization step runs a small owned helper thread while the primary application thread remains suspended. Windows can execute DLL/TLS initialization during that step. The synthetic launcher fixture checks the primary application body; actual game initialization still requires separate qualification.

The compiled TGI snapshot is staged and validated. Direct installation into undocumented game resource-manager structures remains disabled. Recognized executable hashes identify historical binary pairs; they do not certify this build against a newer game patch.

## Build on Windows

Requirements: Windows x64, Visual Studio 2022 C++ Build Tools and Windows SDK, CMake 3.24+, Git, PowerShell 7, Python 3.10+ with `blake3==1.0.11`, and Rust **1.100.1** with Rustfmt/Clippy. `rust-toolchain.toml` pins the compiler; Cargo.lock pins dependencies. MinHook is pinned to the immutable v1.3.4 commit.

```powershell
python -m pip install blake3==1.0.11
.\scripts\build.ps1 -Configuration Release
.\scripts\package-release.ps1 -Name ts4-accelerator-0.7.1-dev.1-windows-x64
```

The build checks native command failures, formatting, warnings-denied Clippy, Rust regressions, independent Python contracts, the 10,000-resource fixture, the DBPF differential matrix, CMake and all native CTests before producing:

```text
out/ts4accel.exe
out/ts4accel_runtime.dll
out/BUILD-INFO.json
out/SOURCE-SHA256SUMS.txt
```

The package preserves the `out/`, `scripts/`, `tools/`, `docs/` and `wiki/` layout and adds `SHA256SUMS.txt`. Packaging refuses a missing receipt, swapped binaries, a mismatched source manifest, missing or extra bundled content, or an existing destination. `BUILD-INFO.json` records exact source/binary identity and explicitly records pending game qualification.

## Inspect the actual game binaries

This command reads the local binary pair without loading, executing, modifying or redistributing it:

```powershell
.\out\ts4accel.exe analyze-game --game 'C:\Games\The Sims 4\Game\Bin\TS4_x64_fpb.exe' > game-analysis.json
```

Use `TS4_x64.exe` for the standard executable. Keep its matching Simulation DLL in the same Bin directory. Static imports/exports describe potential API boundaries; they do not show which functions dominate loading or establish safe private-engine hook addresses.

## Development launch

Use a disposable, separately verified test profile for qualification. Keep generated output outside all game/user-data roots. An extracted package runs without installing anything into the game directory:

```powershell
.\scripts\start.ps1 `
  -Game 'C:\Games\The Sims 4\Game\Bin\TS4_x64_fpb.exe' `
  -Mods 'C:\TestProfile\Electronic Arts\The Sims 4\Mods' `
  -Workspace 'C:\TS4Accelerator-Test' `
  -NoBuild
```

The paths above are examples; choose the actual test-account locations. Without explicit paths, `start.ps1` discovers common game installations and the current account's Documents Mods directory. `-Workspace` also supports a portable workspace on another supported volume.

For direct control:

```powershell
.\out\ts4accel.exe launch `
  --game 'C:\Games\The Sims 4\Game\Bin\TS4_x64_fpb.exe' `
  --mods 'C:\TestProfile\Electronic Arts\The Sims 4\Mods' `
  --runtime-dll '.\out\ts4accel_runtime.dll' `
  --workspace 'C:\TS4Accelerator-Test' `
  --cache-policy observe
```

`--full-hash` bypasses NTFS identity and journal shortcuts. `--prewarm-indexes` explicitly requests index prewarming even for unchanged warm launches. Full freshness verification remains mandatory in all paths. Historical journal-only warm timing does not apply to this revision.

## Commands and diagnostics

| Command/option | Purpose |
| --- | --- |
| `doctor` | Inspect paths, prerequisites and recognized game-pair diagnostics. |
| `analyze-game --game <exe>` | Produce a read-only static report for the actual executable and matching Simulation DLL. |
| `scan --mods <path> --workspace <path>` | Build/reuse validated metadata and the compiled snapshot. |
| `build --mods <path> --workspace <path>` | Build verified physical shadows without starting the game. |
| `verify --package <file>` | Inspect one DBPF package. |
| `inspect-snapshot --snapshot <file>` | Inspect the compiled resource snapshot. |
| `--cache-policy off` | Preserve every original CreateFile flag. |
| `--cache-policy observe` | Default: observe explicit cache-bypass flags without changing them. |
| `--cache-policy normalize` | Experimental: remove only NO_BUFFERING/WRITE_THROUGH on accelerator-owned read-only existing packages, retrying the original request on failure. |

Use `--help` on a command for all arguments. Preparation diagnostics are written to `state/last-launch-preparation.json` in the selected workspace. Runtime readiness is unique to each launch session. The runtime is not designed for live DLL unloading; end the game normally before replacing a build.

## Real-game qualification

Run identical baseline, observe and normalize workloads on the same game build, hardware, profile and complete Mods content. Include preparation in the end-to-end timing. Keep observe as the default unless actual rotating comparisons justify normalization.

```powershell
.\scripts\benchmark-launch.ps1 `
  -Game 'C:\Games\The Sims 4\Game\Bin\TS4_x64_fpb.exe' `
  -Mods 'C:\TestProfile\Electronic Arts\The Sims 4\Mods' `
  -Workspace 'C:\TS4Accelerator-Test' `
  -RunsPerMode 3 -CachePolicy compare
```

For manual timing, press Enter only when the main menu is fully interactive, then close the game normally. The benchmark's startup runs are separate from save/load/restart acceptance. Unattended runs require a reviewed disposable-account isolation receipt and an independently validated menu detector; process presence alone is insufficient. See [unattended operation](docs/UNATTENDED_BENCHMARK.md), [performance acceptance](wiki/Performance-Acceptance.md) and [the execution contract](docs/CODEX_MASTER_EXECUTION.md).

Before public release, complete standard/FPB launch and injection checks, actual conflict/script parity, save/load/restart, Sims 4 Studio/Tray Importer workflows, protected-data audits, cold/warm/incremental benchmarks and resource-use comparisons on the exact proposed artifact.

## Rollback and removal

Close the accelerated game normally. Start The Sims 4 through its ordinary launcher to bypass the accelerator. No game DLL or original mod was replaced, so restoring a game installation is not part of normal rollback. Keep the previous development package/workspace available while validating a newer build. Remove only an explicitly verified accelerator-owned package/workspace after any needed diagnostics have been retained; never target the real Mods, Saves, Tray or game directories.

## Source and historical evidence

[Source recovery](SOURCE_RECOVERY_STATUS.md) records the exact verified archive lineage. [Changelog](CHANGELOG.md) retains historical changes, and [optimization review](docs/evidence/optimization-review.md) records the Fast Anything, Shrink Anything, Rust Anything and Google migration assessments. Older reports remain evidence for their original checkpoints. They do not certify this revision.

EA game binaries and the user's proprietary/custom-content inputs are not included in the source or development package.
