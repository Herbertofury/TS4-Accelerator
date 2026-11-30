> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

# Real-corpus qualification

13 October 2026. Offline Linux correctness checks of the supplied Simulation, Shared and Magic-Bot archives against the frozen combined-v2 Accelerator. Client.zip (18.51 GB as displayed by Drive) is pending sequential disk-budgeted processing. No Windows/game process was executed and no game loading/FPS improvement is established.

## Verified baseline

The recovered combined source matches all 103 frozen source hashes. Rust 1.85.0 passes 101 distinct tests in each debug/release profile, formatting, warnings-denied Clippy and release builds. Python has 48 passed tests and seven PowerShell-dependent skips. The POSIX C++ shim passes, including 21 malformed-snapshot rejections. The owned synthetic differential matrix passes 58 structural cases and three winner scenarios. Independent snapshot BLAKE3 validation is qualified with 210 official-vector checks and corruption rejection.

## Actual corpus results

| Corpus | Original DBPF files | Resource occurrences | Result |
|---|---:|---:|---|
| Simulation | 5 packages | 314,559 | Independent structure, codec and prepared-output parity pass |
| Shared | 18 .world files | 4,489 | Independent structure/codec and production parser checks pass |
| Magic-Bot | 369 packages | 31,121 | Independent structure, codec, prepared-output and snapshot parity pass |

Simulation/Shared contain 310,713 complete zlib streams and 4,241 RefPack streams. All independently decode to declared lengths. Magic-Bot contains 22,495 zlib resources and 8,626 uncompressed resources; no malformed input, unknown codec or internal duplicate TGI was found in this sample.

Simulation preparation retains all 314,559 occurrences across four outputs. The independent model matches 140,171 final TGI occurrences and 3,449 final deletion-marker occurrences under the shipped Resource.cfg. Four outputs are reused on unchanged and forced-hash runs. Fourteen malformed-copy tests have the expected outcomes; an internal duplicate TGI becomes byte-exact passthrough. Shared .world files are parser/decoder evidence, not a claim that the current Mods pipeline automatically accelerates world loading.

Magic-Bot preparation retains all 31,121 occurrences across 150 outputs and matches 30,967 modeled winners. Five keys collide across packages, with differing decoded content in four classes, so order matters. No user Resource.cfg was supplied for this collection: these tests use an explicit synthetic equal-priority configuration, not a claim about the user's installed mod order. Unchanged and forced-hash runs reuse all 150 outputs. Every stored and decoded payload and associated metadata matches independently; snapshot fields/chains and BLAKE3 checksum match. Original files remain unchanged.

“Winner” means last occurrence under the declared Accelerator precedence model. Marker bytes/metadata are preserved; native game resolution and live/deleted semantics still require runtime qualification.

## Performance boundary

The first/warm/full-hash runs were concurrent-host diagnostic observations, not a controlled performance comparison. A fresh workspace is not a cold OS cache. The profile performs full preparation checks; it is not the NTFS journal warm-launch route. Cache hits and reused outputs do not eliminate whole-library content reads on the portable path.

The new scale work will separate package count, resource count, actual bytes, path sorting, SQLite/cache work, snapshot memory, payload verification and game startup. Synthetic 100,000-file tests will not be labeled a physical-terabyte test. First reads/copies, warm filesystem cache, warm preparation and warm in-process simulation remain distinct.

## Evidence and next steps

Content-free evidence bundles preserve source/binary/archive identities, commands, complete pass/fail observations and newly authored checkers. They contain no vendor bytecode, resource payloads, generated shadows or binary snapshots. Full detailed resource manifests remain private.

Next gates: safely inspect Client.zip; extend file-count evidence toward realistic byte/resource scale; isolated cached-sort candidate with exact ordering equivalence; controlled measurements; native Windows/NTFS and game/save/content/frame-time testing. Existing production freshness and concurrent-writer limitations remain open. No experiment has been silently promoted into the combined-v2 baseline.


## Actual 100,000-file qualification completed

**October 13, 2026:** all 48 preregistered offline preparation profiles passed across 1,000 / 10,000 / 50,000 / 100,000 distinct-inode files, in unique-key and conflict-heavy shapes. Each cell covers fresh, warm profile, forced full hash, 1% edit, 1% addition and 1% removal. Additions reach 101,000 files at the largest scale. Empty-library, zero-resource and internal duplicate-TGI exact-passthrough pilots also passed. No baseline correctness failure, RSS/disk stop or timeout occurred.

| 100k shape | Fresh | Warm profile | Forced full hash | Fresh outputs |
|---|---:|---:|---:|---:|
| Unique | 6.514 s | 3.499 s | 3.730 s | 393 |
| Conflict-heavy | 16.458 s | 5.709 s | 6.829 s | 90,001 |

Maximum profile RSS across the matrix: **288.6 MiB**; separate independent Python oracle maximum: **547.3 MiB**. Four Rayon workers, Linux overlayfs, flat directories, 4 GiB RSS limit and 5 GiB free-disk floor. Each source package is an owned 172-byte DBPF with one uncompressed resource. Each 100k source tree has only **17,200,036 logical bytes including configuration**, about 409.6 MB allocated file blocks. This proves file-count handling for these fixtures, **not physical-TB throughput, resource-heavy real-mod behavior or game performance**.

Every qualified profile independently checked full ordered occurrences, stored payload hashes, strongest source/entry identity, exact passthrough bytes, source/config hashes before/after, complete SQLite relational rows/schema/integrity, and snapshot tables with independent BLAKE3 checksum/content address. Executable pins and pristine originals stayed unchanged. Serialized cache blobs were hashed but not independently bincode-decoded.

These are single observations per workflow, with no candidate comparison or statistical speedup claim. Warm means full offline preparation, not ordinary Launch or native journal reuse; fresh workspace does not mean cleared OS cache. At 100k, conflict-heavy removal reused 90,000 outputs yet took **10.637 s**, demonstrating that output reuse does not imply incremental-byte-proportional work.

The initial 10k attempt encountered a harness-only PermissionError reading optional /proc I/O telemetry. All partial logs and the original harness were retained; its incomplete addition timing was excluded. Optional I/O telemetry was removed without an access workaround, and the entire cell restarted from fresh copies/workspace. The 48 primary records are the qualified runs. Full packaging retains this incident rather than discarding it.

Cached-sort qualification is complete and rejected for promotion; see below. Client.zip data inspection and native Windows/game/frame-time testing remain outstanding. No candidate has been promoted into frozen combined v2.

## Cached scanner sort qualification: not promoted

Completed October 13, 2026. The isolated candidate preserves exact ordered identities and passes **106 debug tests, 106 release tests, fmt, Clippy, and the 165-case parity matrix**. However, **102 of 165 cases had slower candidate medians**, including substantial ordered, reversed and distinct-prefix regressions. Retain all raw measurements and all 102 regressions.

Random 100,000-item same-priority/depth sorting improved from **544.1 to 69.5 ms** for short paths and **2317.7 to 249.5 ms** for 512-byte paths. These favorable cases do not justify global adoption. Peak live sort-owned allocation requests reached **121.3 MB versus about 6.4 MB** baseline; allocation-process high-water maxima were **228.5 versus 115.6 MiB**. Shared-machine variability included a retained 46.47-second baseline sample in a 2.68-second-median case, limiting precise percentage claims.

**Decision:** keep the candidate isolated; frozen combined v2 remains unchanged. No full-preparation, Windows, game-loading or FPS improvement follows from a sort-only benchmark. Selective/lazy caching and sorted-input fast paths remain untested ideas, not accepted fixes.

Evidence delivered to the owner: `TS4-Cached-Scanner-Sort-Qualification.zip`, **1,657,816 bytes**, SHA-256 `295a3e86b4e10edee96ccba18e3ef02bde80deb7882c384c8b51c2335f5006a0`. Contains full report, reproduction harness, source and raw timing/allocation evidence; excludes proprietary game payloads.

## Verifier scratch reuse: correctness checkpoint

October 13, 2026: an isolated candidate retains two bounded buffers across resource comparisons within one verifier invocation, instead of allocating two for every resource. It preserves verification fences, reads, seek order, chunk sizes and error behavior in the tested cases. **102 workspace tests, 192 fault/trace parity cases, fmt and warnings-denied Clippy pass.** Independent review covered huge lengths, same-file handle ordering, partial errors and buffer reuse; equivalence under allocation failure is not established. Frozen source and release binaries remain unchanged.

On the audited Magic-Bot metadata, baseline buffer requests total **62,242 allocations and 4.155 GB cumulative requested bytes per verification pass**; retained scratch needs at most **2 MiB**. This is allocation-volume arithmetic, not peak-memory reduction or elapsed-time acceleration. A separate bounded allocator demonstration measured **32 allocations / 0 reallocations / 6,316,268 cumulative bytes** versus **2 allocations / 6 reallocations / 2,105,424 cumulative bytes**; both reached **2 MiB peak requested live bytes** and zero live on return.

A separate proposed verifier-only experiment covers the retained eight-small-CC, nine-mixed-CC and five-Simulation-package cohorts: 20 balanced randomized AB/BA pairs each, all raw results retained, warm OS cache/fresh processes, independent correctness checks, and separate allocation/RSS observation. The completed verifier-only timings are reported below; this paragraph preserves the earlier correctness checkpoint. No preparation, launch or FPS gain is claimed.

## Client streaming audit readiness and acquisition limit

The Client.zip transfer was initiated once, but the browser download event timed out and no completed readable archive has been supplied to the auditor. **Actual Client corpus audit: NOT RUN.** Do not infer Client CRC integrity, resource counts, compression distribution, locality or speed from transfer allocation. No duplicate large download is being started while space is constrained.

The owned streaming parser is prepared and independently reviewed: **22 unit/adversarial tests plus two tiny real-file parity checks**. ZIP64/central-directory allocation guards, malformed extents, missing selections, corrupt Deflate errors, input/output alias protection and output budget reservations were tested. It performs bounded sequential member reads without extraction or prepared shadows. Outer ZIP CRC checks do not verify inner resource codecs. The new prospective streaming phase has a **3 GiB free-space floor, 512 MiB staging envelope and 4 GiB RSS ceiling**; historical file-count budgets are unchanged.

**Priority order:** establish a trustworthy way to avoid redundant whole-library I/O; bound memory by resource count as well as file count; measure actual game registration/asset demand; then consider conditional XML/list-membership changes. Client metadata may refine asset distributions but cannot prove the native startup critical path. Rust itself is not a performance result.

## Verifier scratch reuse: completed real-input timings

**Experimental; not promoted.** All **60 measured pairs / 132 total calls including warmups** completed. Each cohort had 20 preregistered balanced randomized AB/BA pairs, warm OS preconditioning and a fresh process per call. Timers covered the entire verifier, not only buffer allocation; fixture setup, warm preconditioning and process startup were outside the verifier timer.

| Cohort | Packages / resources | Baseline median | Candidate median | Median time reduction | Paired-median ratio 95% bootstrap interval |
|---|---:|---:|---:|---:|---:|
| CC-small | 8 / 202 | 7.0768 ms | 4.6779 ms | 33.90% | 0.5961–0.6897 |
| CC-mixed | 9 / 261 | 152.4805 ms | 118.9853 ms | 21.97% | 0.7354–0.8521 |
| Simulation | 5 / 314,559 | 387.1876 ms | 372.1908 ms | 3.87% | 0.9322–0.9650 |

Intervals describe median paired candidate/baseline ratios, not ratios of separate arm medians. Bootstrap used 10,000 fixed-seed resamples. They describe repeatability on this shared Linux host, not Windows, physical-cold storage or game loading. All tails remain, including a 976.795 ms mixed baseline call. Candidate was slower in 1/20 small-CC, 2/20 mixed-CC and 3/20 Simulation pairs. No samples were dropped or replaced.

The provisional numerical gate passes: at least one cohort improves median time by >=5% with upper paired interval below 1, and none regresses median time by >5%. Simulation alone does not meet the 5% median threshold.

**Correctness:** independent ordered resource/metadata/stored-and-decoded-payload checks passed in every cohort. Input/output hashes and frozen 103-file source manifest remained unchanged. Measurement source passed 88 release core tests plus 3 writer differential tests, expanded 197 focused comparisons and 6 full-verifier fault cases; formatting/Clippy passed. The original candidate 102 workspace tests and 192 focused cases remain a separate earlier checkpoint.

**Tradeoff:** Simulation peak requested-live allocation rises about 2 MiB (19.79→21.89 decimal MB); process RSS rises roughly 2.5 MiB. Fewer allocations do not automatically imply lower peak memory.

**Native evidence gap:** strace PTRACE_TRACEME/PTRACE_SETOPTIONS was denied with Operation not permitted; no bypass attempted. Matching logical helper traces cover range/whole-file comparisons, not parser-internal/native syscall behavior. Native Windows, full-preparation, ordinary launch and gameplay/FPS qualification remain absent. Frozen baseline/releases stay unchanged.

**Next:** test a separately pinned shorter scratch lifetime to remove the measured memory overlap, then consider whole-preparation measurements. Do not transfer these speed results to an untested variant or apply 22–34% to whole-game loading.

## Per-output scratch: fresh paired results and lower retention

A separately pinned variant scopes retained scratch to one output, rather than the whole verifier session. Its independent correctness, logical trace and six corruption comparisons pass. The measured Simulation requested-live allocation peak is **19,794,320 bytes for both baseline and per-output**, removing the session variant's exact **2,097,152-byte** excess. Cumulative Simulation allocation requests are **85,043,722 bytes**, 7.63% above session reuse but 71.97% below the original baseline. Small/mixed requested-live peaks remain 232/92 bytes above baseline, respectively; no universal zero-regression claim is made.

A fresh **60-pair / 132-call** uninstrumented trial compares baseline with per-output on the unchanged fixed cohorts. Arms are contemporaneous and interleaved, executed sequentially. Earlier session-scoped timings are historical and are not paired against this trial.

| Cohort | Baseline median ms | Per-output median ms | Median reduction | Paired-ratio 95% interval |
|---|---:|---:|---:|---:|
| CC-small | 6.796641 | 6.340509 | 6.71% | 0.825653–1.040835 |
| CC-mixed | 147.8446575 | 126.115924 | 14.70% | 0.830473–0.878341 |
| Simulation | 457.8869725 | 411.116346 | 10.21% | 0.863325–0.981027 |

**CC-small remains inconclusive** because its paired interval crosses 1. The other two cohorts meet the preregistered numerical gate; all tails and pairs are retained. Simulation primary process RSS medians are **33,208 → 33,146 KiB**, with overlapping ranges: no material observed regression, but no established RSS improvement. This remains warm-preconditioned Linux verifier-only evidence, not game-load or FPS proof.

The independently reviewed bundle `TS4-Per-Output-Verifier-Paired-Evidence.zip` is **978,440 bytes**, SHA-256 `57d60cdc43d6016e3dbf04325901691575d98bf51097f422fa8158ea3fe17ca5`; all 419 members/CRCs validated. It includes earlier lifetime qualification, source, raw samples, pins and independent arithmetic/lineage checks. It is included in the owner's updated Accelerator analysis checkpoint. No vendor payloads are redistributed.

**Important launch-path boundary:** Launch requests verification, but a successful sealed warm-launch fast path returns before `build_shadow` / `verify_shadow`. This optimization therefore targets preparation and paths that actually reach verification, not an already successful sealed warm-launch shortcut.

**Next gate:** a separately budgeted, CLI-shaped fresh-preparation disk-peak pilot is being prepared. The historical profiling harness holds ManifestDb through shadow building, while actual CLI preparation drops it earlier; a new end-to-end harness must mirror the CLI lifetime. No whole-preparation speed result exists yet. Native syscall tracing, Windows, game and release qualification remain unresolved, so **no production promotion**.

## Full fresh CLI preparation: gain gate failed

**Latest end-to-end decision: do not promote on performance grounds.** The preregistered full-preparation comparison did not demonstrate a speed benefit, despite earlier verifier-only gains.

All **44 scheduled calls / 20 measured pairs** passed correctness. The same five original Simulation packages and supplied Resource.cfg produced four priority-separated outputs at priorities -40, -30, -20 and -15. Each invocation used a new empty disposable workspace; sources were warmed outside the measured interval. This is fresh tool state with warm OS source cache, not cold-disk or game-start testing.

| Metric | Baseline | Per-output candidate |
|---|---:|---:|
| Entire CLI wall median | 1.886373 s | 2.039434 s |
| Process max-RSS median | 118,640 KiB | 118,586 KiB |

The observed ratio of arm medians is **1.08114 (+8.11%)**. The distinct median paired ratio is **1.03823**, with **95% bootstrap interval 0.97433–1.09731**, crossing 1; the candidate was slower in **12 of 20 pairs**. This establishes neither an end-to-end speedup nor a clear paired slowdown. The exact preregistered 5% gain gate fails. Overlapping RSS ranges and the candidate's larger observed maximum do not establish a memory improvement.

One matched, pinned, uninstrumented CLI executable selected the unchanged baseline or per-output verifier at the two verification call sites. CLI setup, manifest/snapshot logic, database lifetime, writer and safety fences remained unchanged. Wall time used process creation through blocking wait4 completion, including startup, preparation, output and exit. Prewarming, post-run validation and cleanup were outside the metric.

**Measurement limitation:** the identical disk guard's thread CPU time was about 22.5% / 21.5% of CLI wall time at arm medians. This is observer activity, not a causal overhead estimate; no subtraction or favorable rerun was performed. Every warmup, pair and tail remains. Native syscall tracing is still unavailable.

Two qualification arms independently checked all **314,559 resource occurrences** and exact native-config output hashes; all scheduled outputs matched the four expected hashes. Original sources, configuration, historical evidence and frozen baseline pins remain unchanged. The prior three-shard equal-priority verifier experiment is a different setup and cannot substitute for this full-CLI result.

Reviewed evidence: `TS4-Full-CLI-Negative-Result-Evidence.zip`, **1,382,677 bytes**, SHA-256 `71fa5ddf223fd940200f394337c501f52c5b65b2d9c8ae6542a37d8b3b8cbaf7`; all 430 members/CRCs validated. No proprietary payloads are redistributed. The successful preceding disk-peak pilot was a sizing/correctness run, not speed evidence.

**Next investigation:** distinguish redundant work from reads protecting different source-mutation windows. No portable whole-file hash is being removed merely because another hash exists. A possible initial hash/index-read fusion has a static Simulation byte-saving ceiling below about 0.986% of modeled logical read demand; that alone does not justify claiming meaningful acceleration. Rank larger manifest, resource-count and snapshot costs using qualified phase diagnostics before another candidate.

## Actual CLI attribution: resource insertion is the next target

One unchanged-algorithm, instrumented CLI Build using the five supplied Simulation packages and native Resource.cfg measured **1,773.480 ms whole-process wall**. Aggregate/per-package timers, with no per-resource clocks, attribute **805.373 ms** to resource INSERT loops: **45.412% of wall** and **90.020% of manifest-update time**. This identifies work to investigate; it is not a candidate speed comparison or forecast of batching gains.

| Existing operation | Diagnostic elapsed |
|---|---:|
| Resource INSERT loops | 805.373 ms |
| Package UPSERT / ID SELECT / old-row DELETE | 21.915 ms |
| Bincode serialization | 4.546 ms |
| Commit | 62.655 ms |
| Entire manifest update, inclusive | 894.658 ms |
| DB destruction and adjacent stack observers | 4.413 ms |
| Scan | 80.814 ms |
| Snapshot preparation | 97.895 ms |
| Shadow build / verification | 661.055 ms |
| Final source fence | 22.533 ms |

Rows include nested aggregates and must not be added as independent stages. This diagnostic preserves actual CLI database lifetime. Guard thread CPU was **24.5 ms, about 1.38% of process wall**, reported without subtraction. The cheaper guard accounts for immutable trees before execution and observes only dynamic workspace/current logs and global free space. Fourteen owned boundary/cancellation tests passed; monitoring remains sampled, not a proof of instantaneous filesystem peaks.

**Correctness:** independent checking covered all 314,559 occurrences, four native output hashes, snapshot bytes, plan/configuration, and every stored historical manifest value including resource IDs, metadata/blob values and schema. Original and frozen-source pins remain unchanged.

**Next candidate, correctness first:** bounded multi-row resource INSERTs, retaining the existing schema, both indexes, durability, transaction boundaries, exact 16-character uppercase instance-ID TEXT format, source ordinals and freshness fences. The baseline already reuses a prepared statement; do not claim that merely preparing SQL is a new optimization. Bind limits, tiny/empty packages, changed/unchanged/removal paths, IDs near i64::MAX and injected failure/rollback behavior require differential tests. Formatting changes, index deferral and durability reductions are outside this first candidate. No batch-insert speed result or production promotion exists yet.

Reviewed evidence: `TS4-Actual-CLI-Attribution-Evidence.zip`, **583,609 bytes**, SHA-256 `746c01a723bdcedaca0918310be237a30e0b11d7c1155d35d5768c684b47536e`; all 158 members and hashes validated. No game payloads or generated package bytes are included.


## Bounded INSERT correctness qualification — 13 October 2026, 22:55 UTC

**Scoped correctness passed; performance not yet measured or promoted.** Following the actual CLI attribution above, an isolated candidate batches a prefix of large-package resource rows into fixed 64-row SQLite INSERTs. Small packages, noncanonical schemas, custom triggers, unsupported limits and near-exhausted ROWIDs retain the original loop. The original verifier, formatting, schema, indexes, durability, transaction boundaries and source/output fences remain intact.

- Final core suite: **109/109 passed**. The initial 105-pass/3-failure run and its test-only corrections are retained, not erased. The low-limit failure was in verification; both writers succeeded. A persistent test cancellation callback also interrupted cleanup in the original baseline; the corrected one-shot fault proves partial-second-batch and prior-package rollback. Sustained cancellation is not claimed fixed.
- One instrument-free CLI Build used the five original Simulation packages and supplied Resource.cfg: **314,559 resources, four rebuilt native outputs, 140,171 winners, 125,716 conflicts, zero repairs**. Independent full resource decoding/metadata checks passed; all four output hashes match.
- Complete typed manifest values, IDs, blobs and schema match. Snapshot bytes match exactly. Source inputs and frozen source pins remain unchanged.
- Historical state caveats are explicit: the retained reference was a no-op seal, while this was a fresh build. Only independently asserted rebuild/reuse fields, workspace paths and verified output timestamps are normalized. The historical workspace lacks the original CLI's last-scan-summary.json, so its eight fields are checked against frozen source and fixed fresh-input expectations; no missing-file byte parity is claimed.
- Error contract: exact persisted rollback/public error category; private post-error SQLite counters may differ between single-row and multi-row statement failure. Successful counters match. Random ROWIDs at i64::MAX use the original fallback and invariant checks, not false cross-run ID equality.

Independent review approved the evidence. Sequential builds and the real CLI stayed within the prospective 260 MiB phase cap and 3 GiB free-space floor. Only the new disposable workspace/build targets were removed after evidence checks. No game/vendor code was executed.

Evidence: qualification-bundle.tar.gz, 3,099,967 bytes, SHA256 `6a2f3228aa58093052a5e99ae478f3fe69a853bc151e1fb376741eb61845517f`. Source-manifest SHA256 `8555390b8206d5fd5e51b62bf84999bd6baa7165b27f47540bb7b3b617debc37`. Experimental Linux CLI SHA256 `0628323cba6a2ec4c4ac9cbda676f8b239e56e6a288de599df886dada0f227d6`.

Next: a separately controlled original-versus-batch whole-CLI comparison, including small-package overhead. The prior verifier candidate's failed full-preparation speed gate remains valid. No current claim of faster Sims loading, FPS improvements, Windows compatibility or instant terabyte-scale loading.


## Bounded INSERT full-CLI performance result — 13 October 2026, 23:14 UTC

**Combined decision: FAILED. No demonstrated qualifying preparation gain; no promotion.** Correctness qualification above does not establish speed. A separate matched, instrument-free original-versus-batch study completed all **92 fixed calls**: four excluded qualifications, eight excluded warmups and 40 measured pairs across two workloads. All calls passed their parity and disk guards; none were dropped or rerun. Fresh application workspaces used warm source OS caches, not cold physical disk or game launches.

### Five-package primary workload (314,559 resources)

- Original median: **1.945524340 s**. Batch median: **2.043322412 s**. Ratio of medians: **1.050268**, about **5.03% higher** for the candidate.
- Median paired ratio: **1.054792**; fixed 95% bootstrap interval **[0.985376, 1.099054]**. Twelve of 20 candidate pairs were slower; all tails remain, including the roughly 4.03 s candidate observation.
- Preregistered gain gate required ratio of medians <= 0.95 and paired upper bound < 1. Both requirements failed. The interval includes no change, so this is not proof of a statistically clear regression. It is a failure to demonstrate the required gain.

### Two-small-package overhead workload (286 resources)

- Original median: **19.707630 ms**. Batch median: **21.820783 ms**; ratio **1.107225**, difference of medians **+2.113154 ms**.
- Median paired ratio **0.939334**, 95% interval **[0.773109, 1.177139]**; nine of 20 pairs slower; median paired difference **-1.081260 ms**. Opposite paired/unpaired point estimates and the wide interval mean this is noisy and inconclusive.
- The prespecified bounded overhead screen (ratio <= 1.03, paired upper <= 1.05) was **not passed**. It was never a proof of zero regression.

Whole-process clocks include CLI startup and all preparation. Monitor CPU/guard activity are reported separately without subtraction. Exact source/binary/input and result checks passed. The candidate and baseline used matching Rust 1.85.0 release settings and no test hooks; only the intended production limits feature differed. No automatic promotion or favorable retuning follows.

This result does not localize the cause of the missing gain. Resource-insertion attribution remains a diagnostic observation, not a promise that batching will help. Subsequent work must evaluate a genuinely different hypothesis and preserve these negative findings. Windows/game-loading/FPS, Client corpus and terabyte-scale claims remain unverified.


## After the failed gates: compact-state research — 13 October 2026, 23:30 UTC

The complete payload-free batching performance archive is **11,884,324 bytes**, SHA256 `066393bb7581bb43fe30b7521477b87ffa797d1a68c966e7b48e4a88f9917ac3`; independent review verified 1,828 files. The failed performance decision above remains unchanged.

### Strongest new preparation hypothesis

The current manifest persists complete parsed entries in package blobs and duplicates them as individually indexed resource SQL rows. Source audit found current loading/snapshot/shard consumers use package blobs or ScanReport entries; the only production SELECT of resource rows is a legacy count migration. However, repair tests, diagnostic/raw SQL consumers and historical exact-row/ID oracles make those rows a real compatibility contract. Removing them silently would be unacceptable.

A proposed **separate, explicit experimental compact format** could store canonical blobs plus per-package resource-ID ranges, then provide a fully materialized baseline export when required. Original default/workspace stays available. The owned state model matched **4,524 original-SQLite synthetic comparisons plus 2,000 independent duplicate-heavy reports**, preserving canonical update order, deferred removals, opaque imported blobs, duplicates and IDs. Package/resource MAX allocation and noncanonical/custom SQL states require explicit rejection or original fallback. This is a model proof, not a native implementation or speed measurement.

### Unresolved compatibility and storage gates

- Lazy export cannot transparently serve arbitrary always-current raw SQLite readers or custom triggers. It must not be represented as universal compatibility.
- A version marker alone is unsafe: the frozen opener ignores it and can create empty legacy resource tables. Tiny SQL probes showed a nonempty non-SQLite legacy-path guard rejects; a required persistent index named packages in a separately namespaced compact database blocks the exact frozen migration. Direct old opens may switch journal mode before rejecting, so failure is not byte-immutable.
- Those guards apply only to the tested migration, not unknown future binaries. Old clean-journal Launch can return before opening SQLite, so compact mode must withhold every legacy-admissible checkpoint/launch publication. Native Rust/CLI, Windows, crash-safe publication and full namespace/rollback behavior remain unqualified.

Two other source-backed directions remain: changed-library incremental metadata materialization (unchanged warm shortcuts and shard reuse already exist), and a narrowly qualified in-process resource-existence membership index. The latter needs live loading measurements and exact engine key/invalidation semantics; Mods-only metadata cannot substitute for the full game/DLC resource domain.

An isolated compact-core design is being prepared. No default change, deployment, live-game acceleration, FPS gain or instant cold terabyte load is claimed.


## Compact core native correctness — 13 October 2026, 23:55 UTC

**First native stage passed; no performance or launch qualification.** The isolated default-off experimental feature passed **103 tests: 87 unchanged baseline cases and 16 experimental cases**, preceded by 14 guard tests. The actual unchanged Rust ManifestDb writer served as oracle for **2,000 deterministic report-by-report comparisons in one seeded evolving duplicate-heavy history**, plus explicit edge cases. This is not 2,000 independent histories.

Complete typed diagnostic rows/IDs/schema, cache summaries, repair provenance and six-field CAS, transaction rollback, MAX/overflow gates, invalid/custom format rejection and pinned-generation materialization were checked. Only feature/module registration and new experiment files differ; 101 other existing source files, including baseline manifest/repair tests and CLI, remain byte-identical. No separate default-feature build was performed.

Materialization returns a private query-only in-memory diagnostic database. There is no durable export/import, activation or publication API. Actual frozen Rust ManifestDb opening the guarded compact database rejects without creating legacy tables; that does not qualify full old-CLI clean-journal shortcuts, Windows or crash-safe workspace publication. Raw SQL/trigger transparency remains unsupported.

The first execution passed after three source-review fixes; no runtime failure or retry was hidden. Phase peak 200,802,304 bytes and minimum sampled free 3,344,199,680 stayed within the 240 MiB cap and 3 GiB floor. The owned reproducible target was removed only after independent bundle/inventory checks; all source/evidence and executed binary remain archived.

Evidence: compact-core-evidence.tar.gz, 2,908,263 bytes, SHA256 `a915721a95b5fda612dd4d79abe3fe0df99e705b2708f828dcf988789e3bbcb8`. Read with NEXT_STEP_REQUIRED_ADDENDUM.md, BUILD_PIN_SUPPLEMENTS.json and BUNDLE_REVIEW.json. The addendum requires a proposed terminal-range repair to start exactly at max(other surviving endpoints)+1 with identical count and ordered metadata; merely being highest is insufficient.

Next proposed stage uses supplied Simulation packages for compact/report/snapshot/shadow parity in a quarantined diagnostic workspace, with sequential build-target cleanup and exact disk admission. It has not run. No real-corpus compact correctness, speedup, FPS improvement, Windows qualification or production promotion is yet claimed. Both prior full-preparation speed-test failures remain unchanged.

## Compact Simulation correctness and scaling boundary — 14 October 2026, 00:51 UTC

**Real-corpus correctness passed; speed remains unmeasured.** This supersedes the preceding stage’s then-pending runtime status. One independently reviewed native diagnostic run used the five supplied Simulation packages and matched all 314,559 resource rows, all package rows, exact IDs, SQL storage types and schema across fresh generation 1, unchanged-cache generation 2 and eligible terminal-repair generation 3. The unchanged run had five genuine cache hits. Repair updated one package and left four unchanged.

Repair was narrowly qualified: IDs 194950–314559, count 119610, with the maximum surviving endpoint exactly 194949 and identical ordered metadata/count. Only the owned candidate blob was deliberately corrupted. No general nonterminal-repair or concurrent-writer claim follows.

One quarantined snapshot (19,585,145 bytes; SHA256 `ab03096774911a63749befadb6438aff9f036a157dcee4a7d4e28efe7271c6c5`) and four output packages (149,157,172 bytes total) matched historical bytes exactly. A separate independent parser verified every ordered resource’s metadata, stored bytes and decoded payload where applicable; zero-size tombstones retain null decoded hashes. All ten supplied files, including opaque ZIP companions, and fifteen historical reference files retained their pins. No vendor script or game executable ran.

The compact database was 11,366,400 bytes and remained outside the derived-output Workspace. No launch checkpoint, activation, durable compact export or default CLI integration was produced. Diagnostic materialization still constructs a full in-memory legacy projection; it is not bounded-memory end-to-end.

Runtime sampled accounting peaked at 192,180,224 bytes, minimum free space was 3,424,894,976 bytes, and reported maximum child RSS was 394,256 KiB. The 240 MiB phase cap and 3 GiB free-space floor passed. Samples are operational safeguards, not instantaneous quotas, aggregate RAM proof or timing comparisons. Original source/build evidence and failures remain preserved. The reviewed offline Cargo --lib plus exact rustc linkage workaround does not establish ordinary Cargo binary-target compatibility.

**Scaling defect found before benchmarking:** the current resource endpoint MAX expression has no supporting index. Exact SQL bytecode on an owned Python SQLite 3.53.1 fixture traverses every current range per nonempty full package update. A fresh P-package import therefore performs P(P−1)/2 range visits for allocation alone. Five-package correctness does not qualify 100,000-package scaling. Exact bundled Rust SQLite query-plan verification remains pending.

The next source-only design uses transaction-local ordered endpoints while preserving the v1 schema, original report/duplicate order, live MAX after deleting the current range, deferred removals, overflow gates, repair CAS and rollback. It has not been built or measured. An expression-index alternative needs explicit format/version handling. Validation and diagnostic projection memory also remain relevant. No game-loading/FPS improvement, Windows qualification, instant TB loading or production promotion is claimed; earlier failed performance gates remain valid.

Evidence: immutable build archive SHA256 `ac98bdcafd3a03c5d791d0ca861ef67bb9342bd2dce6687dcd286527d50321ce`; correctness supplement SHA256 `3d791af348452fd7f8101c79754d170239eb50dcc4d8a15b0fd3d852e6609430` (53,914 bytes). Runtime and supplement packaging reviews passed. The required separate FINAL_SCALING_LIMITATION.md companion has SHA256 `54ba3fe8ab66cfd43b1ea3ad1e5beb7afde91b425cb9898e9c16f5c80acc9142`. The owner received TS4-Compact-Simulation-Qualification.zip (2,843,938 bytes; SHA256 `ba684b5b508dedfa3b8b92cc58bfb5426fd84a37d41b7b6e4ec3102980f1a5f1`), combining immutable build/runtime evidence, reviews and clearly unqualified scaling research. No game payloads are included.

## Transaction-local endpoint allocator correctness — 14 October 2026, 01:14 UTC

**The isolated allocator change passed 109 native tests (87 unchanged baseline + 22 experimental), plus 35 guard tests, on its first invocation.** Independent source, result and archive reviews passed. Two source files changed; 102 original regular files, including the actual baseline writer and tests, remain identical. The experiment stays default-off.

A transaction-local ordered endpoint set replaces the production allocator’s repeated resource-MAX range scan. It tracks actual SQL package IDs after each live deletion/insertion, retaining immutable report classification, duplicates, deferred removals, exact v1 schema, checked integer gates, repair CAS and rollback. A test-only SQL oracle checks the set after mutations. That oracle is excluded by cfg(test) boundaries in production source, but a separate production artifact/scale proof has not yet run. Test-binary timing is deliberately unsuitable for speed claims. The eager tree adds O(Q) memory and setup work even for unchanged reports.

The native suite retains 2,000 report comparisons in one evolving seeded history, adds six focused cases, and strengthens same-object rollback/retry and schema checks. Duplicate-repair comparison uses genuine compact provenance and native ordinary full-update transitions; it is not duplicate invocation of the private native repair API. The source-change test calls the real fence after a deterministic file change, not an end-to-end race.

One pinned locked/offline Rust 1.85.0 release core-library test run completed. Sampled phase peak: 201,031,680 bytes; target peak: 198,270,976; minimum free: 3,402,006,528. Unchanged 240 MiB cap, 3 GiB floor, early watermark, 4 GiB address-space limit and 1 MiB cache-growth ceiling passed. Cargo metadata changed content at the same 57,344-byte size within the explicit exception; charged sampled growth was zero and all 6,236 non-allowlisted Cargo-home inventory entries matched. No retry or compiler-target cleanup occurred.

Evidence is intentionally paired: text archive SHA256 `a10413a0006862788918909138efc1c593adb92de9ea980991c8cb4a59847b3b` (397,684 bytes), plus reproducibility supplement SHA256 `8163702f5f65d2e0bdcdd766be79978608e6e9a1e328560e07653febd3d54b4f` (2,973,453 bytes). The supplement supplies all 105 owned source files, the owned synthetic fixture and exact executed native test binary (5,718,312 bytes; SHA256 `1549f33e3d05f9e62aea3ae4690b6c454e366ea44fcc969b35d6c0fbb1382430`). Toolchain/dependency binaries are pinned rather than bundled; full target restoration is not claimed. Read the supplement alongside the earlier text report’s historical packaging limitation.

Separately, five prior quarantined snapshot/shard duplicates were removed only after complete equality with separately retained historical counterparts and independent review. Exactly 168,759,296 bytes were reclaimed; all 196 protected files and every reference remained unchanged. Compact authority, JSON, logs and all unique evidence remain. Exact content can be restored by the retained copy recipe, but original inode/ctime cannot. The earlier no-cleanup statements describe the prior checkpoint.

Next: a bounded production-mode writer/allocator comparison that includes unchanged-path overhead and memory, with native baseline parity outside timings. No production speedup, full-CLI gain, real Simulation requalification of this changed allocator, Windows/FPS improvement or promotion follows from the test pass.

## Production-comparison preflight and Windows source readiness — 14 October 2026, 02:24 UTC

The source-reviewed comparison plan covers 31 fixed synthetic cases and three unchanged writer implementations: old compact, endpoint compact, and native ManifestDb. Native uses NORMAL/deferred transactions while compact uses FULL/IMMEDIATE and additional validation; native comparisons must therefore describe whole-writer costs, not allocator-only speed. The plan retains 1,461 finite child invocations, exact typed parity, fixed ordering/estimators, and separate production-MIR proof before timing. **No production comparison build or benchmark has run.**

The first bounded Python control preflight failed: **35 of 36 tests passed**, exit 1, with seven tiny owned children registered and reaped. Invalid JSON arrays were flagged as errors but remained in child_result instead of the strict expected None. More importantly, the environment lacks /proc/PID/task/TID/children: the proposed memory sampler silently treated this missing capability as a process exit. All 79 samples counted only the supervisor. Its reported 16.3 MB therefore does not verify process-tree RSS or the proposed 128 MiB tree ceiling. The production comparison guard shares that defect and is blocked. Reported 450,560-byte peak also precedes final evidence persistence; retained storage was 462,848 bytes. These are control-harness findings, not failures of the previously qualified native allocator tests.

The failed evidence is retained with SHA256 `2641eb39c40941b614aa6be5409eab6e85b9d77c002d33a91ce687c218d3c1e9`. Frozen production source and the first test companion remain unchanged. Corrections are being prepared separately: strict result identity types, rejected-result clearing, bounded numeric-/proc ancestry with known-child coverage, positive live descendant tests, and final persisted-evidence accounting. No automatic retry or weaker test has been substituted. No performance claim follows.

The current 105-file endpoint source snapshot was independently acquired and hash-verified on Windows through an unmodified supported Linux-side Library helper, retaining actual file/version metadata. Safe archive inspection covered 280 entries and 13,478,489 extracted bytes. The existing older local DLL was not loaded. Current Windows planning uses installed Rust/Cargo 1.99.0 and MSVC 19.44.35228.0, so it is a separate toolchain qualification, not reproduction of Linux Rust 1.85.0 results. Static cfg inspection predicts 107 Windows cases (86 baseline, 21 experimental); no Windows tests have run.

Native Windows execution still requires 37 missing locked crate archives, an independently reviewed isolated registry-acquisition plan, and Windows-specific process-tree/disk controls. Only official registry sources with lockfile checksums are proposed. No dependency fetch, compiler run, DLL injection, game launch or profile modification has occurred in this Windows phase. Real game loading and frame-time gains remain unverified.


## Post-Apex execution hold and preserved correction — 14 October 2026, 02:55 UTC

At the owner’s request, the Windows test-readiness task has stopped. The full Accelerator build/run is deferred until Apex is fully built and the owner authorizes that phase. The verified Windows source and evidence remain preserved; its unfinished guard draft must not be executed. No Windows dependency fetch, compilation or tests occurred.

The separate cloud control correction is preserved as a source-only, independently reviewed v2 checkpoint. It plans 54 cases, eight direct tiny fixtures and one fixed grandchild, addressing rejected JSON result clearing, bounded process discovery, serialized ownership/reaping, survivor checks and final evidence accounting. **No v2 control tests, production comparison build or benchmark ran.** Earlier failed evidence and frozen production v1 remain unchanged. Combined retained first-attempt and v2 storage is 880,640 bytes within the 2 MiB allowance.

Pins: test manifest SHA256 `dfc9e19a3ef2bbb10757c6d6dc74c6ef89283bcd9dd94d751534b780186e5b68`; corrected snapshot SHA256 `32ec71051d05f8c4d3fdc1c78330016a592d84aba42b837ae359241981842217`; independent source review SHA256 `27960d13811c0b68c8438af1c359dd297e718c446d0577f1ffd4b217f3adf86d`. Source review is not a runtime pass. Execution remains held; fresh authorization, environmental admission and validation are required before resumption.
