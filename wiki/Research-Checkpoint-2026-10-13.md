> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

## Real supplied-data checkpoint

[Real Corpus Qualification](https://github.com/Herbertofury/TS4-Accelerator/wiki/Real-Corpus-Qualification) records checks of 392 original DBPF files and 350,169 resource occurrences across Simulation, Shared and Magic-Bot, with prepared-output/snapshot parity for Simulation and Magic-Bot. Client processing remains pending. No live-game speed claim.

[Real Script Loading Analysis](https://github.com/Herbertofury/TS4-Accelerator/wiki/Real-Script-Loading-Analysis) identifies conditional repeated local XML parsing, linear resource-existence membership and the existing native packed-tuning/startup barriers. [Large Library Scaling Audit](https://github.com/Herbertofury/TS4-Accelerator/wiki/Large-Library-Scaling-Audit) separates repeated whole-library verification, resource-count memory and file-count costs. Actual 100k-file qualification and isolated cached-sort work are in progress; no physical-TB test is claimed.

## Latest portable-proof coverage

The separate [coverage-only follow-through](https://github.com/Herbertofury/TS4-Accelerator/wiki/Portable-Prepared-Source-Proof) passes 167 distinct tests in each Linux profile. Three added tests cover real truncation, mixed-read limits, and an isolated actual cwd change. Only two test files changed; production code and launch integration are unchanged. Windows evidence remains compile-only and no speed gain is claimed. The original 164-test checkpoint is preserved below/in the linked report.

Welcome to the TS4-Accelerator wiki!

# Faster loading and smoother play, without losses

Updated 13 October 2026. The goal is to improve startup, loading and frame-time lows without reducing graphics, content, simulation behavior, compatibility or available features. There is no verified current-game FPS or loading improvement in the latest offline research. Finite tests cannot guarantee zero frame dips.

## Latest executed preparation checkpoint

[[Combined Rust Preparation Candidate]] v2 combines cache repair, checked logical-cursor writing and exact token formatting: 101 Linux tests pass in debug and release, plus formatting, warnings-denied Clippy, release build and limited Windows-cfg checks. Native Windows execution remains unrun. [[Rust Writer Cursor Qualification]] records 720 byte-identical synthetic timing outputs and large/boundary cases with inconclusive tails. These are preparation measurements, not measured game-loading or FPS gains. [[Codec Caller Observability]] explains why decoder output slack cannot yet be discarded as irrelevant.

## Further experiments, kept separate

- [[NTFS Token Formatting]]: exact-format parity, one allocation instead of 17 allocations plus 4 reallocations in a host micro-probe; incorporated in v2, no game-speed claim.
- [[Owned Cache Mixed Results]]: 107 tests pass and large-hit pipeline timing improves, but deletion-heavy work regresses and peak results are mixed. Not integrated.
- [[Physical Only Staging Candidate]]: explicit optional runtime staging skip, 108 Rust tests plus portable C++ checks; default legacy and Rust snapshot generation retained. Separate from v2, no measured startup gain.
- [[Journal Refresh Rust Validation]] and [[Windows Cfg Rust Checks]]: correctness and compiler evidence; final-proof and native/runtime gates remain open.

## Latest measured follow-through

- [[Snapshot Preparation Omission]]: separate explicit opt-in, 126 tests per profile and 108 matched preparation pairs. Largest fresh-workspace fixture was 201.1 to 186.4 ms; missing-snapshot metadata avoids a fallback. Ordinary warm results are order-sensitive, and automatic-prewarm changes prevent a total-startup claim. Default remains required.
- [[Hash Buffer Allocation Candidate]]: 107 tests and exact removal of one redundant 1 MiB allocation per eligible hash; timing mixed, not integrated.
- [[Deferred Cache Drop Control]]: corrected three-arm study does not establish a fix for the earlier regression and can raise peak tracked allocation; not integrated. The initial artifact-reuse run is explicitly rejected and retained.

- [[Lazy Encoded Cache Prototype]]: 143 tests per profile and limited Windows checks; 3,312 timing, 828 allocator and 192 untimed parity/fault trials. Some sparse/JSON load+scan cases improve about 30–34%, but dual-valid blob+JSON is 27.82% slower (14.21% with update+snapshot) and roughly doubles peak Rust-request accounting. The 65k-entry larger boundary and refactored eager control also show regressions. Not integrated; no game gain.

## Focused controls and database improvement

- [[Decoded Vector Capacity]] confirms 1.59 MB of spare bincode-vector capacity at 65,000 entries with actual types and locked dependencies.
- [[Capacity Compaction Control]]: 147 tests per profile, 864 timings, 288 allocator controls and 54 parity/fault trials. Compaction recovers peak allocation but does not fix the timing regression; adverse cases remain. Not promoted.
- [[Prepared Manifest Deletion]]: guarded reuse of two DELETE statements narrowly meets the declared synthetic criteria across 288 runs. Sparse preparation medians 789.7 to 746.6 ms; paired median −5.077%, exploratory interval −6.672% to −0.939%. Exact outputs pass, but adverse control tails and native qualification remain open. Separate source candidate; no default integration or game-speed claim.

## Safer prepared-source validation prototype

[[Portable Prepared Source Proof]] adds an isolated, report-bound observed-equality API: two complete membership/config/root passes plus fresh expected-scheme file identities. All 164 Linux tests pass in debug/release, with limited Windows-cfg checks. Actual proof support is Unix/BLAKE3 only. It detects tested persistent inventory/config changes but deliberately cannot guarantee atomic snapshots, ABA or late-write detection. Existing production launch routing remains unchanged; added I/O cost is unmeasured.

## Start here

- [[Deep Binary Acceleration Targets]]: registered codecs, native I/O queue, packed tuning, resource enumeration and already-optimized collections.

- [[Loading Methods 2026]]: ranked current techniques, genuine 2026 additions and three detailed primary-source research pages.

- [[Current Build and Research Evidence]]: supplied game identity, native-boundary findings and tested candidate status.
- [[Validation and Implementation Backlog]]: ordered work, no-loss gates, reproducible evidence and open blockers.
- [Older repository documentation mirror, not yet synchronized with this wiki update](https://github.com/Herbertofury/TS4-Accelerator/tree/main/wiki).

## Best approach: remove repeated work first

### 1. Loading: make unchanged launches genuinely incremental

**Highest-confidence engineering direction:** reuse verified package metadata and unchanged generated units, avoid eager decoding/copying of cache data that will not be used, and eliminate duplicate preparation work. This directly targets work the accelerator owns, with fewer unknown engine boundaries than a renderer or simulation rewrite.

Priority candidates:

1. Repair corrupt parse-cache entries so a reparse actually repairs the stored row instead of repeating at every launch. The isolated design has exact database/source/payload provenance guards; its 16 repair tests and all 83 Linux workspace tests now pass on Rust 1.85.0, alongside Clippy, formatting and a release-profile build. Windows/game qualification remains open. See [[Parse Cache Repair Rust Validation]].
2. Load encoded cache rows lazily into the package jobs that need them. Check source identity before decoding; preserve stale/corrupt fallback and final source fences.
3. Avoid building a compiled-resource snapshot when the selected physical-shadow route does not consume it. First verify every consumer and retain all required launch proofs.
4. Reduce redundant temporary sets, decoded copies, scans and allocations in planning/writing. Validate actual Rust behavior, including Unicode, error handling and memory pressure.
5. Reuse verified inventory only with a valid journal/identity proof or complete portable fallback. Never interpret uncertainty or a dirty result as permission to skip verification.

These improve accelerator preparation if the relevant work is material. They do not automatically reduce the game's own loading time or gameplay frame times. Measure both separately and include initial build cost, incremental rebuilds and long-session memory.

### 2. Game loading: qualify the existing shadow-package architecture

The existing direction reduces file-count/index overhead by presenting accelerator-owned front-indexed physical DBPF units while preserving original packages, conflict ordering and compressed payloads. This is the strongest existing architecture to qualify for large mod collections if per-file/index overhead dominates.

First prove identical effective resource winners and bytes, correct scripts/config visibility, save/reload, Studio/Tray Importer compatibility and protected-data integrity. Compare baseline and accelerated launches with the same content and explicitly separate cold, warm and incremental states. A benefit on many small packages does not imply a benefit on a few large ones.

Do not remove safety checks to obtain a faster number. Do not delete useful shader caches or reduce texture/LOD quality. Blind prewarming can add I/O and memory pressure; keep it only if total measured time improves.

### 3. Gameplay FPS lows: identify the expensive frame, then change its cause

Higher average FPS can coexist with worse severe stalls. The new offline analyzer reports p99.9, an explicitly defined slowest-1%-mean Present-call rate, and long-interval counts/durations, alongside existing statistics. It preserves every validated interval and has 34 passing host tests.

Use timestamp-aligned evidence to distinguish:

- CPU work from CPU waiting or scheduling delay;
- file/decode/resource work from rendering/driver work;
- GPU pressure from memory pressure;
- actual gameplay from loading/transition phases;
- accelerator overhead from unrelated mods, UI, or game work.

Then optimize only the demonstrated hot boundary. Useful hypotheses include exact repeated-resource reuse, pure-operation batching, and eliminating owned synchronous work. A long interval by itself does not identify which one is responsible.

### 4. Selective Rust is a tool, not a speed guarantee

Rust is promising for measured pure-data batches, parsing, exact indexing and other owned native work. It is not inherently faster than optimized C++, and a per-item Python/native call can cost more than the work it saves. Batch work across the boundary and preserve exceptions, ordering, ownership and GIL requirements.

The supplied game already has native geometry/posture code and a managed native Resource object. Replacing its return value with cached raw bytes is not equivalent. The bundled ctypes native Python-API branch retains the GIL, but the live public wrapper/import path remains unqualified. No internal engine hook is validated merely by finding a symbol or RVA.

## What we are not shipping on speculation

- A tested atomic-latch tweak improved some local steady-state cases but regressed first-event/other cases. It is **not promoted**.
- Synchronous first-event logging is a potential hitch source, but occurs at most three times on the inspected event path. Deferred logging lacks a safe drain/lifecycle contract and remains unimplemented.
- A separate error-state preservation patch passes adversarial mock tests. It is a correctness candidate, may add overhead, and is not an FPS fix.
- Renderer replacement, allocator replacement, GC disabling, broad threading changes and universal cache enlargement are not defaults without game-specific evidence.

## Important source-lineage distinction

The public repository overview inspected on 12 October still describes an older V8 / Cargo 0.3.0 recovery. The newer research was performed against a separately recovered checkpoint reporting Cargo 0.7.0. The newer candidate patches and tests are **not claimed to be merged into this repository or deployed**. Reconcile source completeness, hashes and lineage before applying patches or claiming a release version. Publishing this wiki is documentation, not a code deployment.

## Evidence standard

Promote only after repeated matched game measurements, unchanged content/settings/behavior, sound capture provenance, no meaningful regression across declared workloads, and acceptable memory/observer overhead. Keep failed trials and rejected candidates visible. See [[Validation and Implementation Backlog]].
