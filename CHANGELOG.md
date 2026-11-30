# 0.7.1-dev.1 — 2026-11-30 development checkpoint

- Restored the complete verified Cargo 0.7.0 source before new development; preserved exact recovery evidence.
- Added mandatory complete source/configuration freshness guards at preparation, publication and suspended resume, with Windows known-file leases and rollback of prior generated metadata on rejected publication.
- Added allocation-free equivalent ASCII path ordering; retained Unicode fallback and original precedence semantics. Measured only the comparator workload, not game loading.
- Preserved Windows LastError across all six production file hooks and original-request retries, including successful calls that clear or retain the prior error.
- Added actual-DLL native fixtures, concurrent production-hook contracts and Cargo-derived native version metadata.
- Added the actual Rust suspended-launcher fixture and repaired the missing-system-loader startup case with a bounded owned-thread initialization step. The primary application thread stays suspended until runtime readiness and final source checks; DLL/TLS initialization remains a real-game qualification concern.
- Resolved protected roots and operation paths through existing physical filesystem ancestors, fixing Windows canonical/ordinary/short-path alias mismatches while supporting a new workspace outside protected roots.
- Added bounded read-only PE analysis of the executable/Simulation pair.
- Fixed the Windows short-path test fixture, pinned build inputs and added source/binary receipts plus package identity checks.
- Public release and actual Sims 4 performance remain pending exact-build game acceptance; no engine rewrite, unsupported private hook, resource deletion or fabricated benchmark was introduced.

## Historical changelog

The entries below refer to their original checkpoints. Historical timing and qualification statements do not apply automatically to 0.7.1-dev.1.

## 2026-10-11 — v8.4 recovery development candidate

- Full Linux Rust compilation/lint/tests and release build; Rust 1.85 minimum validated against the committed lockfile.
- Resource-verification buffers sized to actual payloads while retaining complete byte comparisons. Six alternating 10,000-package pairs show 1.31s to 0.60s median preparation; varied larger payloads show little clear gain. Neither is a Sims 4 launch/FPS result.
- Bounded suspended-launch/injection waits, verified cleanup outcomes and system-export address resolution using documented mapped-image APIs rather than a blind local pointer. Native pre-loader compatibility remains open.
- Runtime path/alias and snapshot structural hardening; always-active Release tests; real UTF-16 fixtures.
- Unattended benchmark coordination with explicit validated detector/isolation prerequisites, exact process identity, bounded waits and partial evidence preservation.
- Fail-closed build exit checks, usable release directory layout, locked dependencies, packaging regressions and optimized-Python validation regressions.
- Original CC inputs remain outside the source distribution. No EA files, private profile data, toolchains or compiled release binaries are included.

# Changelog

## v8.4 - Real-world package hardening

- Deep-audited three real CAS packages containing 84 total resources across CASP, LRLE, GEOM, geometry-reference, and thumbnail types.
- Verified every zlib stream to exact decoded size and EOF, every raw resource size, every payload/index range, every TGI, and every stored/decoded payload hash.
- Independently round-tripped all 84 resources through a front-indexed byte-copy shard with exact ordered metadata and payload parity.
- Added `tools/deep_package_audit.py` with structural, compression, duplicate, hash, and optional round-trip validation.
- Added hash-only real-world regression contracts without redistributing user package content.
- Record TS4 DBPF 2.1 header bytes 48–59 as reserved/unknown; do not apply legacy DBPF 1.x hole-table semantics to current Sims 4 packages.
- Accept exact shared payload ranges under distinct TGIs while rejecting partial overlaps; generated shards copy aliased bytes independently.
- Reject resource/header overlap, resource/index overlap, partial resource/resource overlap, and contradictory uncompressed sizes from merging; rejected packages remain exact passthrough.
- Added an independent per-generated-shard unique-TGI proof before writing and a repeated duplicate-TGI check after writing.
- Added tests for malformed resource layouts, uncompressed-size contradictions, special deletion/streamable/internal compression markers, and a deliberately invalid conflict-containing shard plan.
- Bumped the parser-cache domain to `v6:strict-layout:` and generated-shard format to v6 so older acceptance decisions and outputs cannot be reused.
- Treat obsolete or corrupt parsed-metadata rows as safe cache misses so schema changes and isolated database damage trigger read-only reparsing instead of startup failure.
- Added the deep package validator and contract JSON checks to Windows and Ubuntu CI.

## v8.3 - Proof-driven loader optimization

- Added legal DBPF constant-field compaction for generated indexes.
- Bumped generated-shard format to v5 so v8.2 outputs cannot be reused under the new layout.
- Added Rust tests for full and partial constant-field compaction.
- Extended the independent DBPF validator with a compact-index self-test.
- Tightened DBPF parsing so the declared index must be consumed exactly; authenticated-looking trailing bytes now force passthrough instead of being silently accepted.
- Added generated-package cache policy modes: `off`, default-safe `observe`, and opt-in fail-safe `normalize`.
- Limited normalization to read-only `OPEN_EXISTING` requests for accelerator-owned generated packages.
- Preserved every unrelated CreateFile flag and added exact-original retry after a normalized-open failure.
- Added portable C++ cache-policy tests and integrated them into CTest and POSIX contract checks.
- Added a PowerShell parser gate for every shipping script in local builds and Windows CI.
- Added structured `last-launch-preparation.json` diagnostics.
- Added rotating baseline/accelerated-observe/accelerated-normalize real-game benchmark tooling with CSV/JSON output, a 3% recommendation noise margin, and default source Mods hash auditing.
- Removed unconditional Above Normal priority and process power-throttling overrides; scheduler behavior remains system-managed unless future ETW evidence justifies a narrowly timed change.
- Added a current loader-research report covering Unreal Zen Loader, RAPID, load-time profiling, Windows cache semantics, and rejected placebo/risky approaches.

## 0.5.0-alpha - v8.2 Journal-Certified Runtime

### Warm-launch acceleration

- Added a compact, sealed NTFS USN change-journal checkpoint.
- An unchanged Windows NTFS launch can now prove the Mods tree remained unchanged without rediscovering and strongly identifying every package file.
- Checkpoints bind the canonical Mods root, parsed `Resource.cfg` semantics, accelerator/snapshot format contract, volume serial, root file reference, journal ID, checkpoint USN, all verified package-file and directory file references, and the exact warm manifest summary.
- Added strict journal continuity checks against `FirstUsn`, `LowestValidUsn`, `NextUsn`, and journal ID.
- Added a bounded 64 MiB delta reader with V2-only record parsing and fail-closed malformed/unknown-record handling.
- Added package-file, directory, and direct-child file-reference coverage, so additions, removals, renames, moves, and writes under the verified tree invalidate reuse.
- Checkpoint creation now starts a journal fence and then performs a fresh exact package-inventory comparison, closing the pre-checkpoint add/delete/rename race that a known-file-only recheck cannot detect.
- Added a second journal fence after snapshot/shadow validation and a third/final fence after TS4 is created suspended and the injected runtime confirms readiness.
- TS4 is terminated rather than resumed when the final fence is dirty, discontinuous, unsupported, or otherwise unprovable.
- Checkpoint advancement is atomic, occurs only after the suspended-process fence is clean, and is deferred until after `ResumeThread` so persistence I/O cannot widen the final proof-to-resume window.
- Replaced per-launch file-reference hash-table construction with binary search over sealed sorted vectors.
- Non-NTFS, mounted/non-drive-letter, inaccessible, reset, truncated, ambiguous, or oversized journal states automatically fall back to the v8.1 per-package strong-identity path.
- `--full-hash` continues to bypass every journal and NTFS identity shortcut.

### Generated-index prefetch

- Added DBPF index preflight bounds derived from declared entry count and index flags before allocation or mapping, preventing impossible giant indexes from causing memory or I/O spikes.
- Added Windows read-only file mapping for validated generated DBPF index ranges.
- Added dynamic `PrefetchVirtualMemory` use with allocation-granularity-correct offsets.
- Added one-byte-per-page and final-byte touches after successful prefetch to ensure the mapped index pages are resident before launch.
- Added bounded read-only fallback for unsupported APIs, mapping failures, and unusual filesystems.
- Added prewarm reporting for mapped-prefetch versus read-fallback packages.

### Contract and validation

- Added `WarmManifestSummary` serialization for the compact checkpoint.
- Added BLAKE3 checkpoint-envelope integrity, exact length checks, magic/version validation, and accelerator-contract invalidation.
- Added a size-limited fixed-width bincode codec with trailing-data rejection, preventing an authenticated but structurally ambiguous checkpoint payload from being accepted.
- Added Rust unit tests for Resource.cfg identity, tracked-directory/child changes, second-fence semantics, checkpoint round-trip, and corruption rejection.
- Added `tools/reference_usn_contract_validator.py`, an independent parser/fence/envelope contract validator.
- Added the USN validator to Windows and Ubuntu CI.
- Added `docs/WEB_RESEARCH_V8_2.md` with implementation rationale and rejected high-risk alternatives.
- Bumped the workspace package version to `0.5.0`.

## 0.4.0-alpha - v8.1 Integrity-Hardened Precompiled Runtime

### Latest Bin compatibility

- Added exact profiles for `TS4_x64.exe` and `TS4_x64_fpb.exe` version `1.125.59.1030` with matching Simulation version `1.200.0.711`.
- Added SHA-256 pairing of the executable and matching Simulation DLL.
- Added fail-closed detection of mixed or partially updated Bin contents.
- Added a safe unknown-build mode that permits only the verified physical-shadow path and never enables unverified internal adapters.
- Added `CreateFileA` runtime redirection after confirming the current Simulation DLL imports the ANSI API.
- Updated `scripts/start.ps1` to discover either `TS4_x64_fpb.exe` or `TS4_x64.exe` across common EA App, Origin, and Steam locations.

### Source and cache integrity

- Replaced timestamp-only trust with a strong per-file identity token.
- On Windows NTFS, the fast identity uses volume serial, 128-bit file ID, and current file USN.
- On unsupported filesystems or when USN access is unavailable, identity falls back to a complete BLAKE3 content hash.
- Bound parser cache entries, manifest identity, warm inventory matching, and snapshots to the strong identity token.
- Bumped the parser cache domain so older timestamp-only cache entries cannot be reused.
- Added strong identities to every generated shadow output seal.
- A generated cache with a missing or mismatched seal is rebuilt rather than trusted.
- Added exact resource-index metadata and compressed-payload byte comparison between each generated resource and its original source.
- Oversized individual packages automatically remain passthrough instead of causing an invalid >4 GiB DBPF shard.
- Added strict validation of shard sizing and boundary options.

### Transaction and concurrency safety

- Added an exclusive workspace preparation lock.
- Added a runtime-held game lease that blocks rebuilds and duplicate accelerated launches while TS4 is active.
- Added recovery for interrupted `shadow.next` / `shadow.old` swaps.
- Added rollback to the last known-good shadow if post-swap state or seal finalization fails.
- Replaced delete-then-rename state updates with durable atomic replacement.
- Added session-specific runtime status files and atomic status publication.
- Removed stale global `runtime.ready` / `runtime.failed` authorization races.
- Hardened the before/after safety-audit script so its workspace cannot be placed inside the real Mods tree, or vice versa.

### Resource.cfg and ordering safety

- Explicit Resource.cfg files now fail closed on unknown directives, unsafe paths, empty rule sets, invalid priorities, and overlapping matching rules.
- Default rules are used only when no explicit Resource.cfg exists.
- Generated Resource.cfg continues to use exact package paths rather than wildcard enumeration.

### Validation

- Rustfmt passes.
- Clippy passes with `-D warnings`.
- All 30 Rust tests pass: 28 core tests and 2 CLI build-profile tests.
- Independent DBPF fixture validation passes.
- Independent snapshot self-test and generated 10,000-resource snapshot validation pass.
- The portable C++ compiled-snapshot runtime test passes.
- The supplied standard and FPB Bin pairs are identified exactly.
- A deliberately mixed executable/Simulation pair is rejected.
- A same-size, same-timestamp source mutation reparses one package and rebuilds one of 46 shards.
- A same-size, same-timestamp generated-shard mutation invalidates the seal and rebuilds all 46 outputs.

## 0.3.0-alpha - Precompiled Resource Runtime

- Added explicit generated `PackedFile` entries, deterministic ordering, duplicate-TGI winner proof, immutable resource snapshots, stable shards, sealed shadows, and the lightweight unchanged-launch path.
- Added C++ read-only snapshot mapping and independent snapshot validators.
- Added protected-root checks and narrow runtime redirection.

## 0.2.0-alpha

- Added strict DBPF parsing, persistent manifest caching, conflict-aware shard generation, suspended launch/injection, and initial safety checks.
