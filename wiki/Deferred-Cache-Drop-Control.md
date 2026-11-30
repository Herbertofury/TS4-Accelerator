> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

# Deferred residual-cache drop control: qualified, not recommended for integration

13 October 2026. The control preserves tested output and error behavior but does not establish a remedy for the earlier deletion-heavy regression. No thresholds, workload-dependent fallback or integration were introduced. The frozen mixed owned candidate and combined baseline are unchanged.

## Findings

The corrected three-arm run does not support the hypothesis that delaying residual-cache destruction consistently improves the troublesome deletion shapes. Defer versus original-owned paired total changes are +4.36% for the original 60-unused-row shape, -1.81% for the 24-unused holdout, and +0.05% for the 384-unused holdout. All three exploratory intervals cross zero. Scan-phase medians are +6.07%, +3.28%, and -0.50%, also inconclusive. These observations do not prove destruction timing never matters; they provide no basis to adopt this change.

The old +8.60% owned/baseline deletion regression is not reproduced at that magnitude here: the same shape is +0.96%, interval -7.75% to +3.62%. Both runs remain available; the older result is not discarded, pooled with this one, or rewritten into a no-regression claim.

There are remaining regression signals. Deferred versus baseline all-64 hits is +5.67%, exploratory interval +1.41% to +10.30%. Deferred versus original-owned medium-8 is +8.78%, interval +2.71% to +27.40%. These are exploratory unadjusted intervals across many comparisons, not population guarantees.

Both ownership arms retain the expected large-vector allocation savings and large-hit median improvements over borrowed baseline. The 65000-entry holdout is -13.59% original-owned and -12.98% deferred; the 100000-entry shape is -17.54% and -13.11%. Delaying destruction has not established an additional benefit.

Memory lifetime is a real tradeoff: at 384 unused rows, median peak tracked Rust allocation rises from 5,820,789 bytes original-owned to 10,052,853 bytes deferred (+72.7%); borrowed baseline is 9,534,503. Every one of six deferred peak observations exceeds every original-owned observation for that shape, although worker concurrency changes the exact peak. Deleted-60 rises from 4,772,718 to 5,971,874 bytes. Legacy JSON rises from 7,655,759 to 9,748,004. Other shapes have mixed peaks, so no universal peak trend is claimed. Gross requested allocation remains approximately unchanged between the two owned arms, as expected for a lifetime-only control. These counters exclude C SQLite allocations, allocator retention, page cache and RSS.

All outliers remain. Examples: original-owned unused-384 reaches 46.007 ms versus borrowed 8.476 and deferred 7.597; deferred medium-8 reaches 10.351 ms versus original-owned 1.933; deferred large-hit reaches 18.758 ms versus original-owned 8.838. A few maxima cannot establish stable tail latency or allocator causality. Source hashing, scheduler effects and eager decode remain in these whole-pipeline measurements; this is not a destructor microbenchmark.

## Change and semantic scope

Only `crates/ts4accel-core/src/scanner.rs` differs in production from the frozen owned candidate. The normal unique-candidate path stores the complete parallel Result, drops the residual map, then returns that Result. The residual HashMap allocation/capacity is delayed along with unused decoded rows, even when the table is fully drained. Stale selected rows still drop in their jobs. Rejected corrupt encodings remain in the manifest's separate provenance map. Full-hash/empty-cache bypass and duplicate-path fallback are unchanged.

Public borrowed API, eager load/decode/error timing, eligibility, sequence, fresh identities, full-hash bypass, source fences, repair eligibility, exact encodings and SQL transaction checks remain in place. Retaining memory changes exhaustion risk and scheduling. Identical concurrent mutation or selected error among multiple parallel failures is not promised. See SOURCE_REVIEW.md.

## Correctness evidence

- 107 distinct workspace tests pass in debug and release: 11 CLI, 93 core, 3 integration. This includes ten owned/borrowed differential tests and all sixteen inherited corruption/repair tests.
- Formatting, warnings-denied all-target Clippy, release workspace/examples compile pass with Rust 1.85.0, locked offline dependencies.
- Corrected smoke: 108 outputs across 18 shapes, three real Rust arms and two driver kinds. Exact report bytes, manifest identity and source-fence count match.
- Corrected semantic/update parity: 26 scenarios, 78 process runs. Exact stdout/stderr and SQLite logical contents match. Covers every shape's update statistics and final rows, postscan source mutation, changed unselected rejected encoding, SQL type errors including obsolete unused rows, missing directory, and a successful fresh reload after failed load. Failure checks assert no unexpected database mutation.
- Corrected measured run: 1296 timing outputs and 324 allocation outputs all match full expected report bytes and fences. Input database and source SHA-256 remain unchanged. Output serialization/comparison and source-fence verification are outside timing.
- Frozen baseline and owned comparison source hashes match their originals except the identical parity-only example. Final deferred source has 108 files; only scanner.rs differs from owned-source. Shared driver hashes match across arms.

## Artifact-identity failure and correction

The first three-arm attempt is wholly rejected, not pooled. Cargo reused the baseline binaries when baseline and owned source copies were built sequentially against one shared target directory. Post-run binary hashes and missing clone-allocation savings exposed the error. Source-tree hashes alone were insufficient. `qualification/rejected-stale-artifact-run/` retains all its raw outputs, schedules, summary and rejection reason; its numbers are unusable as the declared three-arm evidence.

The corrected owned arm was built in its own fresh isolated target. Both time and allocator executable hashes exactly match the previously qualified frozen owned executables; baseline hashes exactly match its frozen executables, and all three arms are distinct. Effective allocation negative controls require approximately 4000000 and 2600000 fewer gross bytes for the owned arms on 100000- and 65000-entry hits. `verify_arm_identity.py` runs before measurement and aborts on any mismatch. The original frozen two-arm study has been separately checked against its actual distinct binaries and effective clone-saving rows; it is unaffected. See ARM_IDENTITY_PREFLIGHT.json and ORIGINAL_STUDY_BINARY_AUDIT.json.

## Measurement design

PREDECLARED_PLAN.md was written before new measurements. All eleven original shapes plus six declared holdouts and explicit cached-None control are retained. Each shape has 24 fresh-process triplets, balanced across all six orders four times; randomized shape/order scheduling, fixed seed 2026101305. Allocation controls have six separate triplets, all six orders. Four Rayon threads and four allowed CPU affinities. Other workers confirmed compiler/test inactivity during the corrected window. Corrected metadata and binary hashes are in qualification/environment.json.

The identical actual Rust driver measures eager SQLite cache load plus complete scan/repair wrapper. Database opening/current schema checks, process startup, pool creation and explicit page warming are excluded. This is a warm-page synthetic DBPF-index/SQLite preparation experiment; no real mod corpus, manifest update, shard build, snapshot creation, game or FPS measurement is included. Allocator-instrumented timings are not used. Medians of paired ratios differ from ratios of per-arm medians.

## Corrected full timing matrix

Milliseconds are per-arm total medians. Delta columns are medians of paired total ratios; positive is slower. All 24 observations and load/scan phases, intervals, maxima, gross/peak allocation counts are in qualification/summary.json and raw JSONL.

| Shape | Borrowed ms | Owned ms | Deferred ms | Owned / borrowed | Deferred / borrowed | Deferred / owned |
|---|---:|---:|---:|---:|---:|---:|
| all_64 | 2.752 | 2.867 | 2.941 | +0.51% | +5.67% | +4.32% |
| cached_none | 1.977 | 1.940 | 2.010 | -5.56% | +2.16% | +1.42% |
| corrupt | 3.204 | 3.007 | 3.150 | -5.32% | -2.92% | -0.13% |
| deleted | 1.711 | 1.708 | 1.810 | +0.96% | +2.43% | +4.36% |
| empty | 0.331 | 0.320 | 0.325 | -1.86% | -0.43% | +1.37% |
| full_hash | 3.009 | 2.940 | 3.102 | -3.75% | -4.27% | +3.05% |
| json | 11.268 | 11.030 | 11.238 | -1.55% | +0.51% | +1.73% |
| large_65000 | 5.912 | 5.214 | 5.272 | -13.59% | -12.98% | +1.61% |
| large_hit | 9.252 | 7.608 | 7.798 | -17.54% | -13.11% | +5.42% |
| many_hits | 5.162 | 5.058 | 5.001 | -2.16% | -2.62% | -2.21% |
| many_tiny | 4.255 | 4.136 | 4.249 | -0.15% | +1.97% | +5.49% |
| medium_8 | 1.389 | 1.351 | 1.393 | -3.92% | +4.09% | +8.78% |
| one_tiny | 0.478 | 0.477 | 0.463 | +0.24% | +1.07% | +4.59% |
| passthrough | 2.256 | 2.213 | 2.258 | +0.31% | -0.00% | +2.51% |
| small_8 | 0.563 | 0.580 | 0.621 | +0.17% | +5.69% | +4.58% |
| stale | 2.998 | 3.099 | 3.100 | +0.82% | -0.03% | +0.81% |
| unused_24 | 1.127 | 1.164 | 1.127 | +1.95% | +2.66% | -1.81% |
| unused_384 | 6.644 | 6.594 | 6.735 | -3.30% | +1.25% | +0.05% |

## Reproduce / review

The delivered source is the deferred candidate. Apply `defer-unused-drop.patch` to the frozen owned source for the one-file production control. `qualification/reconstruct_controls.py` reconstructs exact borrowed/owned comparator trees from a fresh unpacking and verifies whole-tree manifests. `build.sh` uses a unique target directory for every arm. It uses the existing official Rust 1.85 toolchain and cached locked dependencies; no new dependencies.

On a fresh bundle: run reconstruct_controls.py, build.sh, generate_fixtures.py, smoke.py, verify_arm_identity.py and check_parity.py. Request a quiet window, then run run_bench.py and analyze.py. Scripts intentionally reject overwriting measured JSONL or fixtures. Byte hashes of regenerated binaries should match in this same toolchain/platform; a different toolchain/platform must be separately qualified rather than bypassing the identity check. Original preparation-script logs are included for provenance; reconstruct_controls.py is the standalone comparator reconstruction path.

Source fixtures are synthetic. Large generated fixtures, expected full report files, targets, executables, dependencies and bytecode are excluded from the bundle. The existing small synthetic.package repository test fixture is data, not executable code. Manifests describe exact delivered source and payload files; the delivered manifest excludes itself to avoid self-reference. Native Windows compile/link, copied real corpus, game/content behavior, loading, FPS/1% lows and deployment remain unrun gates. Recommendation: retain the validated combined baseline; do not integrate either ownership proposal on this evidence.
