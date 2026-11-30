> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

## Real supplied-data checkpoint

[Real Corpus Qualification](https://github.com/Herbertofury/TS4-Accelerator/wiki/Real-Corpus-Qualification) records checks of 392 original DBPF files and 350,169 resource occurrences across Simulation, Shared and Magic-Bot, with prepared-output/snapshot parity for Simulation and Magic-Bot. Client processing remains pending. No live-game speed claim.

[Real Script Loading Analysis](https://github.com/Herbertofury/TS4-Accelerator/wiki/Real-Script-Loading-Analysis) identifies conditional repeated local XML parsing, linear resource-existence membership and the existing native packed-tuning/startup barriers. [Large Library Scaling Audit](https://github.com/Herbertofury/TS4-Accelerator/wiki/Large-Library-Scaling-Audit) separates repeated whole-library verification, resource-count memory and file-count costs. Actual 100k-file qualification and isolated cached-sort work are in progress; no physical-TB test is claimed.

## Latest portable-proof coverage

The separate [coverage-only follow-through](https://github.com/Herbertofury/TS4-Accelerator/wiki/Portable-Prepared-Source-Proof) passes 167 distinct tests in each Linux profile. Three added tests cover real truncation, mixed-read limits, and an isolated actual cwd change. Only two test files changed; production code and launch integration are unchanged. Windows evidence remains compile-only and no speed gain is claimed. The original 164-test checkpoint is preserved below/in the linked report.

# Validation and implementation backlog

Updated 13 October 2026. No current-game speedup is certified. Preserve the project invariant: improve performance and startup speed alongside work without losing capabilities, visual quality, simulation correctness, content or compatibility.

## Latest completed controls and remaining gates

- [x] Measure actual decoded/cloned/moved vector capacity in debug/release with exact binary/JSON parity: [[Decoded Vector Capacity]].
- [x] Run the predeclared 16-shape capacity-only control: 147 tests per profile, 864 timings, 288 allocator and 54 parity/fault trials. Peak recovers, speed remedy unsupported. Do not promote: [[Capacity Compaction Control]].
- [x] Audit deletion SQL/index plans and execute guarded prepared-statement reuse in an isolated source candidate. All 288 runs preserve exact outputs and the narrow synthetic point-estimate criteria pass: [[Prepared Manifest Deletion]].
- [ ] Qualify prepared-deletion on representative copied real manifests and native Windows; retain its adverse tails and stale-control uncertainty. No automatic source/default integration.

## Prepared-source validation follow-through

- [x] Implement and qualify the isolated Unix/BLAKE3 report-bound core prototype: 164 tests per profile, exact-seal opt-in receipt, real membership/config mutation tests, strict identity/error handling and limited Windows-cfg checks. See [[Portable Prepared Source Proof]].
- [ ] Close the documented remaining coverage gaps and measure added proof cost before integration.
- [ ] Implement and natively qualify Windows root/identity/reparse behavior and immutable historical expectations for warm fallback.
- [ ] Route every real launch through an explicitly qualified final policy after runtime readiness, with failure cleanup tests. Current production optional-fence/config-freshness gaps remain; the core prototype alone does not close them.

## Ordered work

### P0: reconcile source and establish a valid baseline

- [ ] Reconcile the public older V8/Cargo 0.3.0 recovery with the separately recovered Cargo 0.7.0 checkpoint. Inventory missing files and verify hashes/lineage; never apply a newer patch blindly to an older tree.
- [ ] Build the complete accelerator and runtime on Windows with the correct toolchain; check warnings and all relevant tests.
- [ ] Keep game build 1.128.90.1030 unknown/unqualified until exact runtime compatibility is demonstrated.
- [ ] Establish same-content baseline versus accelerated sessions, with safe disposable save copies and protected-data before/after verification.
- [ ] Validate handshake, ordinary fallback, exact conflict winners, scripts/config visibility, Studio/Tray Importer and save/reload behavior.

### P1: reduce loading work the accelerator owns

- [x] Compile and run the isolated Rust cache-repair tests on Linux: all 14 original plus 2 additional SQLite regressions pass; all 83 workspace tests, Clippy, formatting and release-profile build pass. See [[Parse Cache Repair Rust Validation]]. Windows/MSVC/NTFS, injected parser-to-wrapper mutation and game/performance gates remain open.
- [x] Implement a separate lazy encoded-cache prototype and measure memory peaks, clone/allocation costs and timing. See [[Lazy Encoded Cache Prototype]]; passing correctness does not qualify default integration.
- [ ] Verify whether physical-shadow mode can omit an unused compiled-resource snapshot without weakening any final proof.
- [x] Qualify actual Rust writer-position elimination on synthetic small, large, mixed and failure workloads: 81 writer-only tests in both profiles, 720 timed byte-identical outputs, retained large/boundary tail uncertainty. See [[Rust Writer Cursor Qualification]].
- [x] Combine cache repair and writer in a separate source candidate: 97 debug and release tests, formatting, Clippy and release build pass. See [[Combined Rust Preparation Candidate]].
- [ ] Measure combined end-to-end preparation on representative copied content, including memory, cold/warm state, tails and Windows filesystem behavior. Temporary-set elimination remains separate work.
- [x] Execute isolated typed-refresh Linux gates: 84 workspace tests including 17 refresh regressions, formatting, Clippy and release build pass. See [[Journal Refresh Rust Validation]]. This is independent of the combined preparation candidate.
- [ ] Keep Dirty/Uncertain outcomes explicit. Complete journal or portable final proof; do not silently turn proof failure into unchanged success.
- [ ] Measure total launch preparation, game loading and observable interactivity separately. Include first build, unchanged reuse and incremental content changes.

### P2: qualify gameplay smoothness

- [x] Prepare additive frame-tail analyzer with 34 passing host tests.
- [x] Audit synchronous runtime logging and test the latch-only alternative; reject promotion of mixed results.
- [x] Prepare error-state correctness candidate; 636 checks, concurrent stress and three build configurations pass in the mock harness.
- [ ] Run representative version-pinned real PresentMon traces through the analyzer, including valid boundary/zero cases before changing parser policy.
- [ ] Validate actual Win32 error state, code-page behavior, MinHook integration and added guard overhead.
- [ ] Correlate long frames with CPU stacks/scheduling, I/O and valid graphics/memory evidence before selecting an engine patch.
- [ ] If logging intersects stalls, design a bounded diagnostic drain outside loader lock. Preserve event meanings and failure/exit observability; do not silently delete diagnostics.
- [ ] Qualify any pure-data Rust batch or exact resource reuse against complete ownership, ordering, exceptions, invalidation and full original fallback.

### P3: higher-risk research, only after attribution

- [ ] Consider exact resource reuse/upload or driver submission changes only if relevant cost is measured.
- [ ] Treat renderer replacement as a separate compatibility experiment, not a universal performance switch.
- [ ] Do not disable garbage collection, remove simulation work, cap Sims/objects, strip effects, downsample textures or delete useful caches to make scores improve.

## Measurement contract

### Separate the questions

Startup time, game loading, displayed pacing, Present-call pacing, input response and simulation speed are distinct outcomes. PresentMon `MsBetweenPresents` measures Present-call spacing. It is not proof of displayed FPS or simulation throughput.

The candidate defines its descriptive “1% low” as 1000 divided by the arithmetic mean of the largest ceil(N/100) interval values in milliseconds. It is not reciprocal p99 or the average of instantaneous FPS values. Report selected-tail count/fraction, p95/p99/p99.9, maximum and average rate per run.

Intervals strictly above 50 ms are one fixed diagnostic category, not a FPS cap, perceptual guarantee or pass gate. Report count, consecutive-run count, interval sums and excess above the threshold. Their sums are not automatically visible-freeze duration. Keep all validated raw intervals and declare phases before viewing scores.

Default PresentMon 2.6.0 output does not provide the same columns as its legacy v2-metrics branch. Some unavailable metrics can be written as zero; optional column presence does not establish valid timing. Do not infer dropped frames or CPU/GPU bottlenecks from zero/NA alone. Preserve process/swapchain identity, collector/options hashes, loss status and raw captures.

### Scenario matrix

- Fixed camera route and zoom on the same populated lot.
- Same household activity at normal speed; faster simulation tested separately.
- Repeated Live / Build-Buy / CAS transitions and return.
- Travel/loading and post-arrival play as separate declared phases.
- First-use versus reused assets with explicit cache-state records.
- Long-session repetition to reveal retained memory and accumulating work.

Record game/runtime/collector identity, driver, display mode, settings, content inventory, save/profile, scenario and background workload. Do not alter quality or content between arms. Keep failed trials, focus changes, pauses and exclusions with reasons.

Use predeclared counterbalanced/randomized ordering, a prior-state/carryover ledger and separate cold/warm strata. A process restart need not reset caches. Use independent runs/blocks for uncertainty; thousands of correlated frames are not thousands of independent trials. Choose confirmation sample size from pilot variability before collecting the confirmation set, not by stopping when the result looks favorable.

### Release gate

Require repeatable improvement of a predeclared meaningful endpoint, no material unexplained regression in other scenarios, unchanged rendered content/gameplay/save behavior, protected-data integrity, and acceptable memory and measurement overhead. A faster average with worse severe stalls is not an automatic pass. Finite tests cannot prove no dips on all machines.

## Current status and next decision

Offline analysis and isolated candidates are available; native build/current-game qualification remains open. The most actionable near-term performance bet is redundant-work elimination plus correct incremental loading, then targeted gameplay work guided by actual stall evidence. Publishing this backlog does not merge candidate code or certify compatibility.

See [[Home]] and [[Current Build and Research Evidence]].


## Deep-binary qualification follow-through

See [[Deep Binary Acceleration Targets]] and its three evidence pages.

- [ ] Measure registered zlib/RefPack selection, bytes, results and critical-path time; compare alternative zlib decoders only after preserving stream-end/trailing-input, actual-output, error and allocation contracts.
- [ ] Establish repeated-query rates and coherent metadata generations before caching enumeration or existence results; preserve fresh mutable Keys, branch-specific ordering and callback return effects.
- [ ] Attribute DBPF cache misses, queue waits and actual backend threads; account for existing priority and conditional offset ordering before adding scheduling.
- [ ] Measure packed tuning validation, wrapper creation and lazy string-cache misses separately from text parsing.
- [ ] Treat native smaller-dictionary intersection and cached frozendict hashing as already optimized until evidence identifies remaining cost.

Static locators are not an allowlist or validated live hook API. Offline model tests are not engine equivalence or performance results.


## Latest follow-through, 13 October

- [x] Combined v2: 101 tests per profile and limited Windows-cfg check/Clippy; exact token formatter incorporated, other experiments excluded.
- [x] Test and measure owned-cache cloning removal and deferred destruction; preserve mixed results and reject blanket promotion. See [[Owned Cache Mixed Results]] and [[Deferred Cache Drop Control]].
- [x] Qualify redundant hash-buffer removal: allocation reduction proven, speed nonregression unresolved. See [[Hash Buffer Allocation Candidate]].
- [x] Implement separate opt-in runtime staging and snapshot preparation omission; 126 tests per profile and 108 preparation pairs, default unchanged. See [[Physical Only Staging Candidate]] and [[Snapshot Preparation Omission]].
- [ ] Qualify snapshot omission with real Windows startup, forced/default prewarm controls and comparable OS cache states; preparation-only gains are insufficient.
- [x] Implement additive lazy encoded-cache API with 143 tests per profile and limited Windows-cfg check/Clippy; preserve SQL errors, raw repair provenance, alias compatibility and downstream source fences.
- [x] Complete independent frozen-eager/candidate-eager/lazy measurements: 3,312 timings, 828 allocator and 192 untimed parity/fault trials. Document all regressions and retain the rejected preflight attempt.
- [ ] Resolve lazy-cache dual-payload lifetime/peak regression, 65k-entry update+snapshot regression and refactored-eager nonregression before considering integration. Exact byte parity alone is insufficient; no default switch.
- [ ] Qualify copied real-corpus, full CLI/shadow preparation and native Windows/NTFS/game behavior; cache-path synthetic gains are not startup or FPS gains.
