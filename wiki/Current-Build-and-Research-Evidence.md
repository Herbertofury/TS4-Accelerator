> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

## Real supplied-data checkpoint

[Real Corpus Qualification](https://github.com/Herbertofury/TS4-Accelerator/wiki/Real-Corpus-Qualification) records checks of 392 original DBPF files and 350,169 resource occurrences across Simulation, Shared and Magic-Bot, with prepared-output/snapshot parity for Simulation and Magic-Bot. Client processing remains pending. No live-game speed claim.

[Real Script Loading Analysis](https://github.com/Herbertofury/TS4-Accelerator/wiki/Real-Script-Loading-Analysis) identifies conditional repeated local XML parsing, linear resource-existence membership and the existing native packed-tuning/startup barriers. [Large Library Scaling Audit](https://github.com/Herbertofury/TS4-Accelerator/wiki/Large-Library-Scaling-Audit) separates repeated whole-library verification, resource-count memory and file-count costs. Actual 100k-file qualification and isolated cached-sort work are in progress; no physical-TB test is claimed.

## Latest portable-proof coverage

The separate [coverage-only follow-through](https://github.com/Herbertofury/TS4-Accelerator/wiki/Portable-Prepared-Source-Proof) passes 167 distinct tests in each Linux profile. Three added tests cover real truncation, mixed-read limits, and an isolated actual cwd change. Only two test files changed; production code and launch integration are unchanged. Windows evidence remains compile-only and no speed gain is claimed. The original 164-test checkpoint is preserved below/in the linked report.

# Current build and research evidence

Updated 13 October 2026. Static findings and offline tests are distinguished from live-game proof. No supplied game executable, DLL, native extension or packaged script was executed during this analysis. Full vendor binaries are not published here.

## Latest preparation qualification, 13 October

The delivered combined source candidate is v2: cache repair, logical writer cursor and exact token formatting; 101 tests pass in debug/release with limited Windows-cfg checks. Separate experiments do not silently enter that source.

- [[Lazy Encoded Cache Prototype]]: 143 tests in each profile, limited Windows-cfg check/Clippy, 3,312 timing processes, 828 allocator and 192 parity/fault controls. Some synthetic cache-path gains coexist with dual-encoding +27.82% load+scan and +14.21% larger-boundary regressions, roughly doubled peak logical Rust allocation, a 65k-entry regression and refactored-eager signal. Not promoted. Full tables, adverse tails and methodology are published.
- [[Snapshot Preparation Omission]]: explicit opt-in separate branch, 126 tests and 108 pairs. Preparation-only savings do not establish game-startup savings because automatic prewarm work can shift.
- [[Hash Buffer Allocation Candidate]]: one fewer redundant 1 MiB allocation per eligible hash, 107 tests; mixed timing, not integrated.
- [[Deferred Cache Drop Control]]: corrected three-arm results do not resolve regressions; rejected original artifact-reuse run retained.

Native Windows linking/execution, copied real-mod corpus, full CLI/shadow/game-load performance and FPS/1% lows remain unqualified. Exploratory synthetic intervals have no multiple-comparison correction.

## Latest focused follow-through

[[Decoded Vector Capacity]] and [[Capacity Compaction Control]] distinguish a confirmed memory mechanism from a failed speed remedy: 147 candidate tests per profile and the complete 864-run control remain unpromoted. [[Prepared Manifest Deletion]] preserves exact table/report/snapshot outputs across 288 runs and removes repeated SQL preparation without schema or durability changes. Its sparse paired median improvement is 5.077%, narrowly meeting the declared point-estimate criterion; the interval does not establish at least 5% throughout. Control medians meet the declared guard, not a universal nonregression guarantee. Native/game qualification is still open; combined v2 source remains unchanged.

## Prepared-source proof prototype

[[Portable Prepared Source Proof]]: 164 tests per Linux profile (101 inherited, 63 additions), formatting/Clippy/release and limited Windows-cfg checks. Exact source reconstruction is verified. The opt-in receipt uses the same validated seal bytes, while old callers perform no new receipt hashing/copying. Capture preserves an immutable report baseline; complete real discovery happens during validation. Unsupported native evidence never becomes success. This is not deployed, does not fix the current CLI's optional final fence, and adds unmeasured directory-walk/full-hash cost. Missing planned coverage and demonstrated observation limits are documented.

## Supplied game build

- Game executables: **1.128.90.1030**.
- Simulation code: **1.200.0.718**.
- Vendor Python: **3.7.0**. Its fixed file-version tuple is not a Python language version.
- AMD64 PE32+; the main executable already has the large-address-aware flag. A generic 4 GB patch is not the answer.
- Main executable SHA-256: `916b852b187b9c41b9c2d77af55e0d5ed6aaf06909661397d7aa98f2e4db78ab`.
- Simulation DLL SHA-256: `dd3dc6a36b026fe5b162502646ff0f7c4fe7b8d8074bc867e33bdf9bb3bd1f80`.

The inspected accelerator's old compatibility profiles do not qualify this pair. Preserve unknown-build behavior. No internal adapter or hook address was enabled by static analysis.

## Findings that change implementation choices

### Python/native boundary

All 11 inspected native Python extensions link by name to the bundled Python DLL; their named imports resolve against its exports. The ctypes native Python-API mode skips GIL release/restore and checks Python errors. This strengthens a possible GIL-retaining boundary design but does not qualify the live public ctypes wrapper or import environment. Stock stable-ABI linkage is not established by this bundle.

A passive runtime identity probe has 10 passing host tests and Python 3.7 grammar checks. It reads bounded metadata from already-loaded modules without target imports/calls or callback changes. It has not run in actual Python 3.7 or the game; collection allocates and is not a promise of zero observer effect.

### Resource ownership

Static tracing connected `_resourceman` module registration to its load wrapper and native Resource type. The returned object owns/releases an interface and exposes a read-only buffer tied to the exporter. Read-only exposure does not prove immutable backing memory or cross-thread safety. A raw cache span cannot simply replace this managed result.

Native geometry and posture paths already exist. Profile repeated orchestration/boundary costs before proposing that rewriting a method in Rust eliminates Python work.

### Profiling interfaces

The inspected `_perf_api` wrappers parse/convert arguments but do not record counters on the traced paths. The separate guarded profiler contains real native work, can replace/clear Python profiling callbacks, and flushes to an unqualified sink. Returning successfully does not prove recording is active. It was not activated.

### Graphics configuration

The supplied rules already enable rendering-thread options under their CPU conditions. The 32-value texture-memory fallback is conditional, not proof that every installation is limited to that value. Raising SimCache limits or deleting precompiled shaders is not an evidence-backed universal fix. Reducing LOD/texture quality fails the preservation goal.

## Latest offline candidates and experiments

| Work | Executed evidence | Status |
|---|---|---|
| Frame-tail analyzer | 34 host tests, original tests retained; patch applicability checked | Isolated diagnostic candidate; no FPS gain |
| Hook error-state preservation | 636 checks including an aggregate of 4,000 concurrent calls; -O0, -O2 and UBSan passes; independently rerun | Correctness-only candidate; native tests and overhead measurement open |
| Atomic first-event latch tweak | 66 paired local timing observations across six workloads, concurrency semantics tests | Not promoted: mixed/regressing cases |
| Corrupt parse-cache repair | Rust 1.85: 16 repair tests and all 83 Linux workspace tests pass; Clippy, formatting and release build pass | [[Parse Cache Repair Rust Validation]]; Windows/game/performance gates unrun; not promoted |
| Checked logical-cursor writer | 81 tests in both profiles; 720 timed outputs byte-identical; original/checked/candidate arms retained | [[Rust Writer Cursor Qualification]]; synthetic preparation improvement, large/boundary tails inconclusive |
| Combined cache + writer | 97 tests in both debug and release; fmt, Clippy and release build pass; exact full-tree patch reconstruction | [[Combined Rust Preparation Candidate]]; Linux source candidate, no deployment/game-gain claim |
| zlib-ng 2.3.3 | 3,276 fresh checks, 108 reset checks, 1,296 timing batches | [[Zlib ng Qualification]] and [[Decoder Synthetic Benchmarks]]; tiny-call regressions and generic output-slack differences retained |
| Codec caller trace | 28 bounded static ranges; reproducible hash/instruction checks | [[Codec Caller Observability]]; requested capacity can remain exposed after short/nonzero decode, conditional static evidence |
| Passive runtime identity probe | 10 host tests and Python 3.7 grammar checks | Actual game/Python 3.7 execution unrun |
| Lazy cache / work elimination | Source-backed design and cost accounting | Requires implementation/native qualification |

### Error-state candidate specifics

A guard captures the caller's entry error before helper work, restores it immediately before each real API attempt, captures that attempt's result immediately, and restores the selected final error after path/conversion cleanup. Explicit denial retains access denied; retries return the final attempt's state.

The adversarial harness poisons allocation, deallocation, conversion and logging state. It covers all six hook families, redirected/passthrough/null paths, success preserving error, explicit success error zero/nonzero, failure, ANSI/OEM fallback, both retry policies and denial. Deliberately removing entry restore, result capture or exit restore causes expected failures. These are mock fault-injection results, not proof the native Windows CRT currently triggers the injected failure.

Added GetLastError/SetLastError operations can cost time. This patch does not defer logs, contain C++ exceptions or solve unload lifecycle. The original recovered source remains unchanged.

### Rejected latch experiment

Load-before-exchange avoided a recurring atomic write when latched, but first-event and other cases regressed in local tests. Shared counters erased much of the contention-only benefit. Nanosecond gate timings on a Linux host are not game frame times, Windows hook overhead or a release recommendation. Keep the rejected result to prevent repeating a cherry-picked optimization.

## Earlier experiments: keep the caveats

- Package verifier, writer-position and key-reuse models showed workload-dependent gains and regressions; portable models are not compiled Rust or game proof.
- A repaired registry index passes extensive identity/mutation tests but slows metadata-heavy/growing workloads. It is not a universal cache solution.
- A negative-path hook fast path was rejected after regressions.
- A launch-order experiment produced an apparent 5% gain with zero direct treatment effect because of carryover. Cyclic rotation does not by itself control cache state.
- A fixed 3% difference is not a statistical noise test.

## Primary references

- [PresentMon 2.6.0 console definitions](https://github.com/GameTechDev/PresentMon/blob/v2.6.0/README-ConsoleApplication.md)
- [PresentMon 2.6.0 CSV implementation](https://github.com/GameTechDev/PresentMon/blob/v2.6.0/PresentMon/CsvOutput.cpp)
- [Microsoft GetLastError](https://learn.microsoft.com/en-us/windows/win32/api/errhandlingapi/nf-errhandlingapi-getlasterror)
- [Microsoft CreateFileW](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfilew)
- [DLL lifecycle best practices](https://learn.microsoft.com/en-us/windows/win32/dlls/dynamic-link-library-best-practices)

The complete isolated research checkpoint was delivered to the project owner separately. This page does not imply those source artifacts have been committed to main. [[Validation and Implementation Backlog]] lists the remaining gates.
