> **2026-10-11 recovery development candidate:** the exact v8.4 source was recovered and hardened. See [recovery report](docs/RECOVERY_VALIDATION_2026_10_11.md), [Rust/offline validation](docs/OFFLINE_VALIDATION_2026-10-11.md), [runtime audit](docs/RUNTIME_AUDIT_2026_10_11.md), and [unattended benchmark integration](docs/UNATTENDED_BENCHMARK.md). This is source/test evidence, not a native Windows or Sims 4 release. Historical statements below describe their original checkpoints.

# TS4 Accelerator v8.4

**Proof-driven, journal-certified Precompiled Resource Runtime alpha for The Sims 4 DX11/FPB**

TS4 Accelerator reduces the package-discovery and DBPF-index work caused by very large Sims 4 Mods folders. The real Mods tree remains the read-only source of truth. Generated packages, manifests, snapshots, runtime state, and logs are confined to a separate workspace, normally `%LOCALAPPDATA%\TS4Accelerator`.

The production-safe path remains a verified physical shadow: TS4 sees a small deterministic set of generated packages while `.ts4script` files and other mod-owned data stay at their real locations. A precompiled global TGI snapshot is also generated and memory-mapped, but direct installation into undocumented TS4 resource-manager structures remains disabled.


## What v8.4 adds

### Real-world CAS package hardening

Three real custom-content packages covering CASP, LRLE, GEOM, geometry-reference, and thumbnail resources were audited byte-for-byte. Their payloads are not redistributed; `fixtures/real-world-package-contracts.json` retains only hashes and structural facts. See `docs/SAMPLE_PACKAGE_AUDIT.md`.

The DBPF parser now refuses merging and uses byte-for-byte passthrough when a nonempty resource payload overlaps the header, overlaps the index, partially overlaps another payload, or claims uncompressed storage with inconsistent sizes. The parser-cache domain was bumped, so packages accepted by an older parser are not trusted under this stricter contract.

The load-order proof now independently proves that every generated merge shard contains unique TGIs. Generated-shadow verification repeats that check after writing. This is deliberately redundant: a future planner regression cannot silently produce an ambiguous duplicate-TGI shard merely because the final override winner would appear unchanged.

`tools/deep_package_audit.py` adds read-only structural inspection, bounded zlib verification, type/compression reports, payload hashes, duplicate detection, and an optional independent byte-copy round-trip oracle. Its self-test covers raw, zlib, deleted-resource, header-overlap, payload-overlap, and corrupt-zlib cases.

The current Sims 4 DBPF 2.1 format documents header bytes 48–59 as reserved/unknown. v8.4 records those words for diagnostics but does not import older DBPF 1.x hole-table semantics into the TS4 parser.

Exact shared payload ranges under different TGIs are accepted because they can be copied losslessly; only partial overlaps are rejected.

The generated-shard format and parser-cache domains were bumped again. Old cache decisions and old generated outputs rebuild instead of crossing the new safety boundary.

Obsolete or damaged parsed-metadata rows are treated as cache misses. The original package is reparsed read-only instead of failing startup or trusting undecodable metadata.

## What v8.3 added

### Compact legal DBPF indexes

Generated packages now use DBPF index constant-field flags when every resource shares the same type, group, or high 32 bits of the instance ID. The writer emits only fields that are genuinely constant, the existing parser reads all eight valid flag combinations, and the independent validator now tests compact indexes separately.

This reduces the metadata TS4 must read and parse without deleting resources, changing compressed payload bytes, or changing conflict winners. The generated-shard format version was bumped, so older outputs are rejected and rebuilt rather than silently reused.

### Measurement-driven generated-package cache policy

The runtime exposes three policies:

- `off`: preserve every original `CreateFile` flag;
- `observe` (default): record explicit cache-bypass flags but do not alter them;
- `normalize`: for accelerator-owned `.package` files opened read-only with `OPEN_EXISTING`, remove only `FILE_FLAG_NO_BUFFERING` and `FILE_FLAG_WRITE_THROUGH`.

Normalization never applies to the real Mods tree, `Resource.cfg`, writable/create requests, or arbitrary TS4 files. All other access, sharing, asynchronous, random/sequential, security, and attribute flags remain unchanged. If the normalized open fails, the runtime immediately retries the exact original request.

### Proof instead of placebo

Every launch writes `state/last-launch-preparation.json` with the actual preparation path, timings, package/resource counts, rebuild/reuse counts, conflict count, prewarm result, and selected cache policy.

`scripts/benchmark-launch.ps1` performs rotating three-way baseline, accelerated-observe, and accelerated-normalize runs by default. It records process-start-to-interactive-menu timing, calculates medians, exports CSV/JSON, reports whether cache-bypass flags were actually observed/changed/retried, applies a 3% noise margin before recommending normalization, and hashes the real Mods tree before and after by default.

See `docs/WEB_RESEARCH_V8_3.md` for the external loader research and the reasons several tempting techniques remain disabled.

## What v8.2 retained

### NTFS journal-certified unchanged launch

After a fully verified build, v8.2 seals a compact checkpoint containing:

- the exact manifest summary and accelerator format contract;
- the canonical Mods root and parsed `Resource.cfg` semantics;
- NTFS volume serial, Mods-root file reference, journal identifier, and checkpoint USN;
- the file references of every verified package and every directory in the Mods tree;
- a BLAKE3-protected binary envelope.

On a later unchanged launch, v8.2 can avoid rediscovering and strongly identifying 10,000 package files. It instead:

1. validates the checkpoint envelope and accelerator contract;
2. confirms the same Mods directory identity and NTFS journal instance;
3. verifies that the saved USN is still inside the retained journal range;
4. reads only journal records since the checkpoint and rejects any record affecting a tracked package file, tracked directory, or a tracked directory's children;
5. validates the exact content-addressed snapshot and strongly sealed shadow;
6. reads a second journal fence after snapshot/shadow validation;
7. creates TS4 suspended, injects the runtime, and waits for session-specific hook readiness;
8. reads a final journal fence and calls `ResumeThread` immediately after that proof;
9. advances the checkpoint afterward, using the already-proven USN, so checkpoint I/O cannot widen the authorization window.

A journal reset, truncated history, malformed record, unsupported record version, non-NTFS filesystem, mounted/non-drive-letter volume, inaccessible volume, changed `Resource.cfg`, changed Mods root, oversized delta, or any ambiguity automatically falls back to the existing per-package strong-identity verifier. The journal shortcut is never required for correctness.

### Allocation-safe DBPF preflight

Before reading or mapping a DBPF index, the parser reads its four-byte flags and proves that the declared index size is possible for the declared resource count and constant-field layout. Impossible giant declarations are rejected before allocation and remain passthrough rather than risking a memory spike.

### Mapped DBPF-index prefetch

Generated package prewarming now validates each DBPF header and index range, then on Windows:

- creates a read-only file mapping for the exact index range;
- calls `PrefetchVirtualMemory` when available;
- touches one byte per mapped page and the final byte so the request is not left purely advisory;
- unmaps immediately;
- falls back to bounded read-only I/O if mapping or prefetch is unavailable.

This warms the Windows file cache without parsing resources, copying payloads into a second heap buffer, or modifying generated packages.

## Complete acceleration pipeline

```text
real Mods tree, read-only
  -> deterministic Resource.cfg discovery and precedence
  -> header + DBPF-index-only parsing
  -> strong NTFS file identity or full BLAKE3 fallback
  -> SQLite incremental metadata cache
  -> exact ordered manifest identity
  -> immutable resource-map-<hash>.bin
  -> stable conflict-aware shard plan
  -> compact legal DBPF index fields
  -> exact duplicate-TGI winner proof
  -> byte-for-byte compressed-payload verification
  -> strongly sealed transactional shadow
  -> compact NTFS no-change certificate
  -> mapped generated-index prefetch
  -> suspended TS4 launch + runtime-ready handshake
  -> final NTFS fence immediately before resume
  -> narrow path redirect
  -> read-only generated-package cache-policy guard
  -> structured diagnostics + paired benchmark proof
```

## Existing integrity protections retained

- Exact executable/Simulation DLL pairing for the supplied `1.125.59.1030` / `1.200.0.711` standard and FPB builds.
- Mixed or partially updated Bin pairs abort before launch.
- Unknown game builds stay on verified physical-shadow mode.
- Same-size and restored-timestamp source or cache modifications are detected.
- Every generated resource is checked against the original compressed payload bytes and DBPF index fields.
- A bad or missing shadow seal triggers transactional self-repair with no output reuse.
- Shadow swaps are crash-recoverable and preserve the last known-good generation.
- Preparation and accelerated gameplay use separate OS-held workspace leases.
- Runtime readiness/failure state is unique per launch session.
- `CreateFileW` and `CreateFileA` are both covered by the narrow redirect layer.
- Explicit generated `PackedFile` entries remove wildcard enumeration dependence.
- Packages that cannot be proven merge-safe remain byte-for-byte passthrough.
- `--full-hash` bypasses all NTFS identity and journal shortcuts.

## Absolute data-safety contract

The accelerator must never move, delete, rename, overwrite, truncate, reorganize, or write generated data into:

- the real `Documents\Electronic Arts\The Sims 4` tree;
- real Mods, Saves, Tray, Screenshots, options, or `Resource.cfg` files;
- original `.package` or `.ts4script` files;
- the game installation or EA App/Steam/Epic directories;
- `TS4_x64.exe`, `TS4_x64_fpb.exe`, or any game DLL or asset.

A workspace that contains, is contained by, or intersects protected data is rejected before use. Source packages are opened read-only.

## What v8.4 deliberately does not do

- It does not claim nanosecond loading or remove unavoidable engine, Python, simulation, graphics, audio, UI, and save initialization.
- It does not patch TS4's private resource manager or inject guessed TGI-table addresses.
- It does not virtualize original payload offsets through broad `ReadFile`/`NtReadFile` hooks.
- It does not cache unknown Maxis decompression outputs.
- It does not use winner-only compaction for resource classes whose side effects have not been proven.
- It does not claim real-game speedups until paired Windows measurements are recorded on the same game build, hardware, Mods tree, and save.
- It does not force process priority, CPU affinity, timer resolution, or power-throttling overrides; Windows remains free to manage foreground scheduling normally.

## Build on Windows 11

Requirements:

- stable Rust x64 MSVC toolchain with Rustfmt and Clippy (minimum Rust 1.85 for the committed lockfile);
- Visual Studio 2022 Build Tools with Desktop development with C++ and the Windows SDK;
- CMake 3.24+;
- Python 3.10+ with `blake3==1.0.11` installed for independent checksum validation;
- PowerShell 7 (`pwsh` on PATH) for the executable wrapper/packaging regression suite;
- Git, because CMake fetches pinned MinHook `v1.3.4`.

```powershell
Set-ExecutionPolicy -Scope Process Bypass
.\scripts\build.ps1
```

Expected outputs:

```text
out\ts4accel.exe
out\ts4accel_runtime.dll
```

## Start

```powershell
Set-ExecutionPolicy -Scope Process Bypass
.\scripts\start.ps1
```

Explicit paths:

```powershell
.\scripts\start.ps1 `
  -Game "D:\Games\The Sims 4\Game\Bin\TS4_x64_fpb.exe" `
  -Mods "D:\Sims 4 User Data\Mods"
```

## Useful CLI modes

Normal accelerated launch:

```powershell
.\out\ts4accel.exe launch `
  --mods "$([Environment]::GetFolderPath('MyDocuments'))\Electronic Arts\The Sims 4\Mods" `
  --game "C:\Program Files\EA Games\The Sims 4\Game\Bin\TS4_x64_fpb.exe" `
  --runtime-dll ".\out\ts4accel_runtime.dll" `
  --workspace "$env:LOCALAPPDATA\TS4Accelerator"
```

Force complete content hashing and bypass the USN shortcut:

```powershell
.\out\ts4accel.exe launch <same arguments> --full-hash
```

Force generated-index prewarming even on a warm launch:

```powershell
.\out\ts4accel.exe launch <same arguments> --prewarm-indexes
```

The normal launch defaults to observing cache-bypass flags without changing them:

```powershell
.\out\ts4accel.exe launch <same arguments> --cache-policy observe
```

Use normalization only after the three-way benchmark repeatedly shows a material improvement with no retry:

```powershell
.\out\ts4accel.exe launch <same arguments> --cache-policy normalize
```

Disable the cache policy completely:

```powershell
.\out\ts4accel.exe launch <same arguments> --cache-policy off
```

Inspect a compiled snapshot:

```powershell
.\out\ts4accel.exe inspect-snapshot `
  --snapshot "$env:LOCALAPPDATA\TS4Accelerator\cache\snapshots\resource-map-<hash>.bin"
```

## Benchmark the real game

```powershell
.\scripts\benchmark-launch.ps1 `
  -Game "D:\Games\The Sims 4\Game\Bin\TS4_x64_fpb.exe" `
  -RunsPerMode 3 `
  -CachePolicy compare
```

Do not load a save during these runs. Press Enter only when the main menu is fully interactive, then close TS4 normally. Compare mode rotates baseline, observe-only, and normalization order, reports normalization separately from the accelerator as a whole, and performs a full source Mods hash audit unless explicitly disabled. Keep the default observe policy unless normalization wins repeatedly by more than the report's noise margin and never triggers an original-request retry.

## Validation status

The independent deep-package, compact-index, 10,000-resource, snapshot, C++ lookup, C++ cache-policy, and USN contract validators pass in this source environment. The Rust changes are also covered by repository unit tests and Windows CI, but this container does not include Rust/MSVC, so a native Windows build and real-game launch matrix remain mandatory before distributing a compiled release. See `VALIDATION.md`, `BENCHMARKS.md`, and `docs/WEB_RESEARCH_V8_3.md`.
