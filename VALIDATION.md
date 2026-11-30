# Validation — 0.7.1-dev.1

Date: 2026-11-30. **Development validation is distinct from current-game qualification.**

## Observed development evidence

The complete native-launch checkpoint is branch commit `92a0a3bb585c62dec594726bc7586a7e088f0944`, tested through PR merge commit `e5230510c6371d844254c22c94c17bc4d8ea40e8` in [Windows CI run 46480580716](https://github.com/Herbertofury/TS4-Accelerator/actions/runs/46480580716). Both jobs, all native tests and packaging succeeded. Later documentation/notice packaging and release artifacts must pass their own exact-commit gates; this pass is not a blanket certificate for changed artifacts.

| Gate | Observed evidence |
| --- | --- |
| Verified source recovery | All 103 recovered files and complete manifest match; see SOURCE_RECOVERY_STATUS.md. |
| Linux Rust | 132 tests passed after the loader/path-safety changes; one explicit sorting benchmark is excluded from ordinary tests and was run separately. Formatting and warnings-denied Clippy passed. |
| Windows Rust | 131 tests passed: 30 CLI, 94 core, four publication-freshness and three writer-differential tests; one explicit benchmark ignored. Formatting, Clippy and release build passed under pinned Rust 1.100.1. Platform-specific test counts differ intentionally. |
| Independent DBPF | 10,000-resource fixture, deep package/compact-index checks, 58 differential structural cases and three winner scenarios passed, including on Windows. |
| Python / PowerShell | Windows suites: 30 unattended cases (11 explicit platform skips), nine packaging cases, two optimized-mode validator cases and 19 PresentMon cases. Native PowerShell parsing/execution passed. Linux subprocess fixtures run in the portable lane. |
| Portable native contracts | Snapshot, policy and redirected-read callback shim checks passed. |
| MSVC runtime | Release build and all nine native CTests passed, including production hooks, actual DLL loading in observe/normalize child fixtures, the actual Rust launcher and native PE analysis. |
| Build/package identity | CLI/DLL version agreement, exact Release configuration, source-set completeness, build receipts and staged package checks passed. Every new draft reruns these gates and verifies uploaded asset readback. |
| Full Rust suspended launcher | Passed in the same run: primary-thread suspension, bounded loader bootstrap, verified remote injection, ready handshake before the application body, exact config/package reads, enumeration, mapped reads, write refusal, original-file preservation and owned-process exit. |
| Physical path protection | Windows regressions for ordinary/canonical and short-path overlap passed, along with absent-workspace and ambiguous-name checks. Linux alias, dangling-link and changed-destination checks passed locally. |
| Third-party notices | All 127 locked registry archives verified; exact notices, source availability and native/standard-library provenance independently reviewed. Complete notice files join subsequent package manifests. |
| Actual Sims 4 | Not executed. Current vendor binary pair and an accessible game-test host remain unavailable. |

Cargo 1.100.1 reports existing manifest advisories for unused `notify` and `thiserror` declarations. Warnings-denied Clippy succeeds; these declarations were not removed as an artificial shrink operation.

The full launcher test exposed two production defects that direct DLL-loading fixtures had not covered: an unmapped system-loader image in the suspended child and ordinary/canonical Windows path mismatches in protected-root comparison. Both were repaired and passed the native checkpoint above. Two additional fixture corrections preserved exact checks: generated Resource.cfg uses CRLF bytes, and native filesystem calls use backslashes when joined to verbatim Windows paths. No assertion was relaxed to obtain the pass.

The loader helper keeps the primary application thread suspended; Windows may run DLL/TLS initialization on the helper thread. This distinction remains a real-game acceptance requirement.

## Current required build command

```powershell
.\scripts\build.ps1 -Configuration Release
.\scripts\package-release.ps1 -Name ts4-accelerator-0.7.1-dev.1-windows-x64
```

The build must check every native exit code and cannot skip formatting, lint, Rust regressions, independent validators, the DBPF matrix, the MSVC build or configured CTests. Packaging verifies exact binary hashes, source identity and the complete bundled file set. The draft workflow reruns both CI lanes, checks source ZIP parity against the native build manifest, and downloads uploaded assets again to verify readback. It cannot publish/promote a release.

## Public release remains blocked

Required evidence still includes current standard/FPB game launch and pre-resume handshake, real mod conflict/script equivalence, Sims 4 Studio and Tray Importer, save/load/restart, protected-data before/after manifests, and repeated comparable cold/warm/incremental performance plus CPU/memory/disk use. Native synthetic hosts do not establish those outcomes.

The launch guard verifies whole inventories/configuration and holds Windows known-file handles; directory namespaces are not atomically frozen. Added guard work changes preparation cost. The historical journal-only timing cannot be reused as evidence for this implementation.

The safety and promotion requirements in AGENTS.md, the accelerator safety skill and docs/CODEX_MASTER_EXECUTION.md remain in force. A public prerelease label is not an exception to missing required game evidence.

## Historical validation record

Everything below belongs to the original recovered checkpoint and retains its original scope. Its "this environment" wording is historical, not a description of the current Windows CI work.

> **2026-10-11 recovery development candidate:** the exact v8.4 source was recovered and hardened. See [recovery report](docs/RECOVERY_VALIDATION_2026_10_11.md), [Rust/offline validation](docs/OFFLINE_VALIDATION_2026-10-11.md), [runtime audit](docs/RUNTIME_AUDIT_2026_10_11.md), and [unattended benchmark integration](docs/UNATTENDED_BENCHMARK.md). This is source/test evidence, not a native Windows or Sims 4 release. Historical statements below describe their original checkpoints.

# Validation v8.4

## Completed in this source environment

- Independent 10,000-resource DBPF fixture: passed.
- Independent compact DBPF index (`flags=0x7`) self-test: passed.
- Deep DBPF audit self-test covering raw, zlib, deletion marker, corrupt zlib, header overlap, and resource overlap: passed.
- Three real CAS packages: 84 resources structurally validated; all 68 zlib streams reached exact EOF/size; all 16 raw resources matched declared sizes.
- Independent 84-resource byte-copy round trip: ordered TGI, metadata, stored-byte hash, and decoded-byte hash parity passed.
- Cross-package TGI collisions in the three samples: zero.
- TS4 DBPF 2.1 reserved header bytes 48–59: recorded without legacy hole-table interpretation; all three samples contain zeroes.
- Exact shared payload-range fixture: accepted; partial-overlap fixture: rejected.
- Obsolete and deliberately corrupted parsed-metadata cache rows: rejected and converted to safe cache misses.
- Independent snapshot contract self-test: passed.
- Independent NTFS USN contract validator: passed.
- Portable C++ compiled-snapshot runtime test with warnings denied: passed.
- Portable C++ generated-package cache-policy test with warnings denied: passed.
- Python source validators compile successfully.
- Compact-index test proves constants reconstruct the original ordered TGI keys and exact index boundary.
- Rust regression coverage rejects trailing bytes inside a declared DBPF index rather than accepting ambiguous metadata.
- Static delimiter audit across Rust/C++ sources: passed.
- Shard reuse is explicitly format-version gated; v8.3 physical outputs cannot be hard-linked into v8.4 even when source fingerprints match.
- Cache-policy test proves:
  - missing policy, unknown policy, off, and observe do not mutate flags;
  - only no-buffering/write-through are removed;
  - asynchronous/random-access flags survive;
  - write intent, create intent, and non-generated paths are untouched.

## Rust and Windows CI coverage added

The repository requires:

```text
PowerShell parser validation for every scripts/*.ps1
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets
cargo build --release --workspace
independent deep DBPF + compact + 10,000-resource validators
snapshot validator
USN validator
MSVC runtime build
CTest snapshot + cache-policy tests
```

The Rust test suite includes generated-index full-constant and partial-constant cases plus stale shard-format reuse rejection. The Windows launcher exposes `--cache-policy off|observe|normalize`, defaults to observe-only, and passes the selected mode through the suspended process environment.

## Not completed in this container

Rust, MSVC, the Windows SDK, NTFS change-journal access, and The Sims 4 runtime are not available here. Therefore this package does not claim:

- a successful native Windows v8.4 build;
- an injected standard or FPB launch;
- a measured main-menu speedup;
- save/Tray Importer parity;
- evidence that the current TS4 build actually requests no-buffering or write-through for generated packages;
- a PowerShell parser/runtime execution of the new benchmark harness in this Linux container.

Use `scripts/build.ps1`, then `scripts/benchmark-launch.ps1 -CachePolicy compare`. A release candidate is acceptable only if the source safety audit passes and the accelerated median is materially better without new errors, conflicts, save changes, or tool incompatibility.
