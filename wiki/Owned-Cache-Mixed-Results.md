> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

# Owned decoded-cache candidate: mixed, not integrated

13 October 2026. Separate proposal based on the frozen combined cache-repair + writer candidate. It preserves eager decoding and removes deep clones on unique cache hits by moving owned rows into ordered scan jobs. It is not a lazy encoded-cache implementation. The frozen combined source and both earlier candidates remain unchanged.

## Decision

Keep this candidate isolated. Correctness and ownership checks pass, but the measured pipeline results are mixed: one large metadata hit improved, while deletion-heavy preparation regressed. No general speed, memory, Windows, game-loading, or FPS claim is supported. Do not promote this candidate on the strength of clone removal alone.

`SOURCE_AUDIT.md` traces the eager decode/clone work, exact callers, public API compatibility, proof dependencies, corruption provenance, and requirements for a future lazy loader.

## Verified behavior

- All 107 distinct workspace tests pass in debug and release: 97 inherited plus 10 new ownership/differential tests. Zero failures, ignored, or measured tests. Example targets contain zero tests.
- All-target Clippy with warnings denied, formatting, locked offline release compilation, exact patch reconstruction and filtered source-manifest checks pass.
- Pointer identity tests prove unique hit entry vectors and strings are moved into the report rather than cloned.
- The public borrowed APIs remain unchanged and reusable. The new private consumed path preserves all eligibility predicates, cached None/error/safety fields, full-hash behavior, source parsing and existing verification fences.
- A duplicate-path fallback preserves borrowed semantics over the same discovered candidates; injected duplicates retain all repeated hits and deterministic load sequences. Full-hash and empty-cache cases bypass ownership partitioning.
- Ten new tests cover exact serialized report/manifest identity parity, stale identity/version predicates, missing/unused/deleted/changed/new sources, cached None and inconsistent decodable fields, thread counts 1/2/4, empty input, duplicate candidates, failed-scan reload, borrowed-cache reuse, and identical rejection by later source fences.
- All 16 durable-corruption repair regressions still execute through the new wrapper, including exact rejected blob/JSON provenance, transactional rollback, stale-target rejection, source fence, full-hash behavior and separate-connection locks/retry.
- Every one of 44 release smoke outputs, 528 timed outputs and 132 allocation-run outputs matched the frozen baseline's serialized report bytes exactly outside the timer, along with manifest identity and source-fence counts. Database file hashes remained unchanged throughout measured runs.

Only scanner.rs and a few wrapper/import lines in manifest.rs change production code. The manifest loader, SQL, codecs, repair source fence and transactional repair logic are unchanged. No dependency, schema, parser version, serialized field layout, source proof, shader, decoder or runtime code is changed.

## Measurement method

Two independently compiled actual-Rust binaries use the same driver: frozen combined implementation versus this candidate. The driver invokes `ManifestDb::load_cache_with_repairs` and consumes its real repair wrapper. The measured total includes the complete eager SQL/codec cache load, discovery/config compilation, identity acquisition, eligibility, clone-or-move, source parsing on misses, report assembly and wrapper repair-source checks.

Current-schema database open, pool setup, explicit file/database page warming, source-fence verification, report serialization/writing/comparison and process startup are outside the interval. Manifest writes, snapshot/shard construction and game launch are not measured. Load and scan are recorded separately, but only their combined total is used for the pipeline comparison. A shorter scan phase alone would not demonstrate a gain.

There are 24 balanced randomized AB/BA pairs per each of 11 shapes, using seed 2026101303. Every observation uses a fresh process and four Rayon threads with CPU affinity 0–3. Both orders occur 12 times per shape. Workload order is shuffled within each block. All observations/outliers are retained. A quiet project-work window was used; these are still sequential shared-host Linux/overlay/warm-cache trials, not independent native storage/host replicates.

Allocation measurement is a separate six-pair run using a counting Rust global allocator. Its timing numbers are not used. Gross allocated bytes include full requested realloc sizes. Peak means the maximum tracked Rust live-byte counter during the interval above its starting level, not total RSS. SQLite internal C allocations, kernel mappings, allocator arena retention and uninstrumented memory are excluded. Concurrent counter update timing and altered allocator scheduling limit fine-grained peak interpretation; a small peak difference is not established process-memory regression or improvement.

## Results

Medians in milliseconds; deltas are medians of paired ratios and need not equal ratios of medians. Negative means faster.

| Shape | Baseline total | Owned total | Paired delta | Slower / 24 | Exploratory 95% interval |
|---|---:|---:|---:|---:|---:|
| Empty | 0.382 | 0.356 | -7.32% | 10 | -28.32% to +6.24% |
| One tiny package | 0.463 | 0.490 | +0.71% | 12 | -4.81% to +6.29% |
| 512 tiny packages | 4.291 | 4.196 | -3.29% | 7 | -8.51% to +1.13% |
| 96 × 512-resource hits | 5.048 | 4.922 | -6.81% | 8 | -9.03% to +2.67% |
| One 100,000-entry hit | 8.805 | 7.406 | -15.05% | 2 | -17.45% to -13.69% |
| Mostly stale | 2.945 | 3.051 | -1.29% | 10 | -7.01% to +2.35% |
| 60/64 packages deleted | 1.656 | 1.757 | +8.60% | 18 | +1.04% to +17.17% |
| Full hash | 3.108 | 2.957 | +0.08% | 12 | -8.48% to +4.96% |
| Cached passthrough | 2.253 | 2.137 | +0.02% | 12 | -5.87% to +3.45% |
| 16/64 corrupt encodings | 3.216 | 3.161 | -3.96% | 6 | -9.38% to -0.38% |
| Legacy JSON | 11.559 | 11.470 | -1.38% | 10 | -4.05% to +2.79% |

The deletion-heavy signal is a concern, not discarded noise. Its worst paired observation is +93.21%, and owned maximum is 3.130 ms versus baseline 2.036 ms. Even the improved large-hit shape has two slower pairs and an owned maximum of 10.641 ms versus 10.514 ms. The many-tiny owned maximum is 6.780 ms versus 5.546 ms. No tail non-regression is established.

Intervals are 10,000 seeded bootstrap resamples of paired ratios, exploratory without multiple-comparison correction or a preregistered native noninferiority margin. Most intervals include no change. Do not generalize these synthetic totals to whole preparation or gameplay.

Selected allocation medians from six separate pairs:

| Shape | Gross Rust bytes baseline → owned | Peak tracked incremental Rust bytes baseline → owned |
|---|---:|---:|
| Large hit | 17,318,797 → 13,320,272 | 8,208,698 → 7,807,403 |
| Many hits | 207,675,914 → 205,711,378 | 10,451,489 → 10,478,208 |
| Deletion-heavy | 10,062,832 → 10,027,508 | 5,970,058 → 5,297,658 |
| Legacy JSON | 77,115,383 → 75,793,355 | 10,213,663 → 8,168,711 |

Large-hit allocation reduction is consistent with eliminating the 100,000-entry clone. Eager decode, filesystem hashing buffers and other pipeline allocations remain. Many-hit peak tracked bytes rose slightly despite lower gross allocation. Clone removal does not imply universal peak-memory reduction.

## Reproduction and retained iterations

The source-only ZIP includes full candidate source, patch, audit, original scanner/manifest snapshots, unchanged-base manifest, fixture/benchmark scripts, raw timings/allocations, output identities, source hashes and command logs. Generated SQLite/package corpora, expected large report byte files, executable binaries, build targets and dependencies are excluded; scripts regenerate them.

Use Rust 1.85.0 explicitly, unchanged cached locked dependencies, and a separate CARGO_TARGET_DIR. Actual Cargo commands and exit statuses are in logs. The initial benchmark-driver Clippy attempt rejected borrowing a non-Sync SQLite connection across a Rayon install closure. The driver now moves its Send connection into one coordinator closure; no connection is shared with scan workers. The failed log is retained. Production code did not require that fix.

A preflight input-hash check caught the corrupt-fixture manifest hashing its main SQLite file before the Python connection checkpointed its WAL. No timing had started. The generator now commits/checkpoints/closes before recording the hash; initial metadata and the failed preflight log are retained. The 16 corrupt rows were independently checked, and all measurement-time database hashes stayed fixed.

Typical checks from source/:

    cargo +1.85.0 fmt --all -- --check
    cargo +1.85.0 test --locked --offline --workspace --all-targets
    cargo +1.85.0 clippy --locked --offline --workspace --all-targets -- -D warnings
    cargo +1.85.0 build --locked --offline --release --workspace --examples
    cargo +1.85.0 build --locked --offline --release --workspace
    cargo +1.85.0 test --locked --offline --release --workspace --all-targets

`qualification/prepare_baseline.py` creates the baseline comparison copy from the included snapshots without editing the candidate. Build its identical two cache qualification examples into target-baseline. Run generate_fixtures.py, smoke.py, run_bench.py and analyze.py in that order, after correctness and a quiet window. Existing fixtures/results must be archived before deliberately rerunning; measurement scripts refuse to silently replace them.

The checked-in source/SOURCE_MANIFEST.sha256 is historical. Top-level VALIDATED_SOURCE_MANIFEST.sha256 exactly describes the delivered candidate; BASELINE_SOURCE_MANIFEST.sha256 describes its frozen combined input. ARTIFACT_HASHES.json verifies delivered files. Original combined and prior source bundles are not overwritten.

## Follow-on gate

Freeze this mixed result before investigating structural causes such as serial duplicate detection, job/map allocation and unused-cache destruction timing. Do not choose workload thresholds after looking at these timings. Any changed implementation needs separate correctness, mechanism controls and previously unmeasured confirmation shapes. Native Windows/copied-corpus end-to-end preparation, total memory, content compatibility, loading and frame-time/FPS tests remain unrun.
