# Unattended benchmark integration contract

## Status and release gate

This is a coordinator and a tested evidence protocol, **not a shipped main-menu detector**. No real game, native Windows process probe, separate Windows-account isolation, EA sign-in flow, or real-screen detector has been validated in this development environment. Synthetic mock timings do not prove a Sims 4 speedup. Retain `observe` as the default.

Unattended launch requires both:

1. A reviewed, separately configured disposable Windows test account and isolated Sims 4 Documents profile. The coordinator verifies the current account SID and Windows-resolved Documents folder against the supplied evidence file. It does not create accounts, install anything, rename/repoint original folders, copy saves, or invent a game command-line isolation switch.
2. An independently validated external detector/controller. It must identify this exact process's fully interactive main menu, preserve reviewable evidence, and close that exact game normally after the coordinator acknowledges the evidence. Process existence, a runtime injection `.ready` file, window creation, a fixed delay, or a generic screenshot is not proof that the main menu is interactive.

The isolated account, profile routing, EA authentication, graphics settings and menu detector must first be checked on the target Windows system by an authorized operator. A declaration file cannot prove unobserved game behavior. The runtime's existing game/build/injection guards are unchanged.

## Invocation

Python 3.10+ (standard library only) and Windows are required. From the repository/release root:

```powershell
.\scripts\benchmark-launch.ps1 `
  -Game 'C:\Games\The Sims 4\Game\Bin\TS4_x64.exe' `
  -Mods 'C:\Users\TS4Benchmark\Documents\Electronic Arts\The Sims 4\Mods' `
  -Workspace 'C:\TS4BenchmarkWorkspace' `
  -Unattended `
  -DetectorName 'reviewed-menu-detector v1' `
  -IsolationEvidence 'C:\TS4BenchmarkConfig\isolation.json' `
  -RunsPerMode 3 -CachePolicy compare
```

`-Python` selects the Python executable. `-DetectorTimeoutSeconds`, `-LaunchTimeoutSeconds`, `-MenuTimeoutSeconds`, and `-ExitTimeoutSeconds` default to 30, 300, 600 and 120 seconds. `-ProtectedTree` adds protected directories. Unattended mode refuses `-SkipSourceSafetyAudit`.

The independent detector should already be watching the chosen workspace's `benchmarks` directory. No detector process is automatically installed or started. A missing/stale handshake stops the experiment before a game is launched.

The interactive path remains available without `-Unattended`; its manual prompts require an operator. Its launcher/exit waits are now bounded, paths are quoted, and completed samples are saved incrementally. The stronger isolation and automatic evidence requirements below apply to unattended mode, not that legacy interactive path.

## Reviewed isolation evidence

Create this file only after checking a genuinely separate disposable Windows account and its game profile. Use actual paths and SIDs; these values are examples, not defaults:

```json
{
  "schema": "ts4accel-isolated-profile-v1",
  "method": "dedicated-disposable-windows-account",
  "test_account_sid": "S-1-5-21-111-222-333-1002",
  "original_account_sid": "S-1-5-21-111-222-333-1001",
  "test_documents": "C:\\Users\\TS4Benchmark\\Documents",
  "original_user_data": "C:\\Users\\Owner\\Documents\\Electronic Arts\\The Sims 4",
  "game_install_root": "C:\\Games\\The Sims 4",
  "game": "C:\\Games\\The Sims 4\\Game\\Bin\\TS4_x64.exe",
  "mods": "C:\\Users\\TS4Benchmark\\Documents\\Electronic Arts\\The Sims 4\\Mods",
  "verified_no_profile_redirection": true,
  "reviewed_by": "Operator and evidence reference"
}
```

The current Windows SID must equal `test_account_sid` and differ from `original_account_sid`. The current Windows Documents folder must equal `test_documents`; Mods must be exactly its `Electronic Arts/The Sims 4/Mods` directory. Game and Mods must match the invocation. Original and test user-data roots must be separate. The game must lie inside the stated install root. Workspace/protected-tree overlap and profile-route reparse points are rejected.

The test Mods corpus must already be prepared and representative. Baseline and accelerated runs both use the same disposable profile. No source data is copied automatically. The original data directory must remain readable for the audit; do not change security permissions just to satisfy the harness without explicit authorization. Whole original user-data and game-install trees, test Mods/Saves/Tray, and additional protected roots are SHA-256/metadata audited before, after each completed run, and on failure where the initial audit succeeded. Any mismatch stops further launches and invalidates comparison. Auditing is detection, not prevention of another process's writes. Protecting the original profile ultimately depends on validated account/profile isolation.

## Detector handshake, before launch

Each experiment gets a unique directory. The coordinator atomically publishes `detector-request.json`:

```json
{
  "schema": "ts4accel-detector-handshake-v1",
  "experiment_id": "unique-directory-name",
  "nonce": "fresh-random-value",
  "detector": "reviewed-menu-detector v1",
  "issued_utc": "2026-10-11T18:00:00+00:00"
}
```

The detector atomically writes `detector-ready.json` in the same directory, copying these identifying fields unchanged and adding `observed_utc` from the same host clock after receipt. This is only a live integration handshake, never a main-menu assertion. Old handshake files cannot authorize a new experiment.

## Per-run menu evidence

A unique run directory contains `request.json` after exact process identity is established. It supplies:

- `schema`: `ts4accel-menu-evidence-v1`
- `run_id`, a fresh random `nonce`
- `pid`, `process_created` (Windows FILETIME encoded as a string), `executable`
- `issued_utc`, `mode`, `endpoint`: `interactive-main-menu`
- `evidence_directory` and `ready_file` absolute paths

Baseline identity comes from the process the coordinator created. Accelerated identity requires exactly one launcher success/PID receipt, the expected executable, the launcher parent PID, and a creation time no earlier than the recorded launcher instance. A retained read/synchronize-only Windows process handle protects subsequent monitoring against PID reuse. A launcher that hands execution to an unrelated EA process is rejected rather than guessed.

Only after directly verifying the fully interactive menu, the external detector writes a screenshot/video/structured verification artifact inside that run's evidence directory. It then atomically publishes the requested `ready.json` with the exact schema/run/nonce/PID/creation/executable values plus:

```json
{
  "endpoint": "interactive-main-menu",
  "observed_utc": "2026-10-11T18:00:45+00:00",
  "detector": "reviewed-menu-detector v1",
  "artifact": "C:\\TS4BenchmarkWorkspace\\benchmarks\\EXPERIMENT\\RUN\\evidence\\menu.png",
  "artifact_sha256": "sha256-of-the-complete-artifact"
}
```

This is an example of the additional fields, not a complete valid file. JSON is capped at 64 KiB; each artifact is capped at 32 MiB. The observation must fall between request publication and acceptance. Stale IDs, wrong PIDs/start times, mismatched detector identity, future timestamps, missing/empty/changed artifacts, links or out-of-run artifact paths fail closed. The coordinator validates the contract and artifact hash, not the visual semantics. Detector code/evidence still needs independent review.

The detector must wait for `accepted.json`, verify its run/PID/creation values again, and then close only that game through its normal application UI. Never load/save a game or send unscoped foreground keystrokes. Do not force-terminate TS4. On a rejected/missing acceptance or any ambiguity, stop and let the recorded failure guide recovery.

## Timing and result interpretation

The timer is monotonic and measures command invocation to receipt/validation of fresh menu evidence. Accelerated timing includes preparation and injection; both modes include detector latency and polling overhead. This is **not** a pure process-start metric. Per-mode medians exist only when every requested run completed, every recorded game exit code is zero, and the protected-tree audit passed. Raw samples are always retained. `comparison_valid` refers only to that complete experiment, not independent validation of the detector or a proved speedup.

Three-way order rotates by round. The default is three runs per mode; more repeated cold/warm trials and noise analysis are needed before interpreting differences. The report sets `cache_condition` to safety-audited, warm-or-unspecified and never marks `real_game_speedup_verified` true. Protected-tree hashing reads the entire corpus and game installation and warms filesystem caches. Do not label these runs “cold boot” without a separate controlled cold-cache protocol. No cache flush, reboot, process-priority tweak, or policy-setting change occurs automatically.

`runtime-log-delta.bin` is only the byte interval appended during the run; it is explicitly not independently runtime-session-correlated. Preparation JSON is a workspace snapshot whose embedded timestamp must be reviewed. These artifacts must not support an automatic normalize recommendation on their own. This harness never changes the default policy or recommends a faster mode automatically.

## Failure, interruption and recovery

`report.json` is atomically replaced after each important state change; `runs.csv` is a recoverable projection. Reports include commands, launcher PID/identity, game PID/start time, raw menu evidence, errors, audit results and stdout/stderr. Before/after source snapshots remain in the experiment directory. Ctrl+C is caught so a partial report and final audit can be attempted. A hard process/OS termination can only preserve the latest already-written state.

All detector, launcher, menu and exit waits are bounded. On timeout/failure the experiment stops. It never kills a game or launcher, never proceeds into another run, and never touches an unrelated existing game. A launcher timeout can leave a live or suspended child; the failure is not declared recovered. The report identifies the relevant processes for authorized operator inspection.

An exclusive `.unattended.lock` prevents overlapping coordinator experiments in the workspace. Failures after process creation retain this lock. Only after checking the recorded process identities and normally closing the relevant game/launcher may the operator remove that lock and retry. Do not auto-clear a lock merely because its coordinator PID disappeared. Runs stopped before launching release their own lock; an existing foreign lock is never overwritten.

## Tests

```text
python tools/test_benchmark_unattended.py
pwsh -NoProfile -File tools/validate-powershell.ps1
```

`TS4ACCEL_PWSH` can point to PowerShell when it is not on PATH. Portable tests reject stale/wrong readiness and isolation evidence, absence of a detector, missing artifacts, source mutation and partial-run comparisons. Linux mock subprocesses exercise real spawning, paths with spaces, rotating runs, launcher failures/timeouts, menu/exit timeouts, nonzero game exit and evidence preservation. They launch Python fixtures only. PowerShell tests execute the real wrapper against a fixture to check argument boundaries, missing setup, audit enforcement and child failure propagation. Linux subprocess tests are explicitly skipped on Windows; Windows process/account API integration still requires native testing.
