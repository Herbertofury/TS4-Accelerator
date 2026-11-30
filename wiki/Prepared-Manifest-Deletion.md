> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

# Prepared manifest-deletion experiment results

Status: MEETS the predeclared synthetic performance criteria. No source/default integration or promotion performed.

## Main result

The sparse full-boundary paired median changed -5.08% (exploratory paired 95% interval -6.67% to -0.94%). The accepted material-benefit gate required at least 5% improvement and an interval below zero; every shape also had a 3% median-regression guard.

Material-benefit gate: True. Per-shape guard failures: none.

The sparse pass is narrow: the 5% criterion applies to the paired-median point estimate, while its interval also includes improvements smaller than 5%. Passing the paired-median guards does not establish an absence of control or tail regressions. The stale control is slower in 17 of 24 pairs and its interval extends to +5.32%; the unchanged-control maximum is 28.624 ms versus 10.178 ms in baseline. These adverse observations are retained, not filtered.

## Fixed study

Two separately built eager arms differ only in guarded prepared-statement reuse for removed-package DELETEs. Original removed-ID traversal, exact SQL, explicit child-first per-ID execution, one transaction, repair checks, data fields, and durability settings are unchanged. No-removal calls prepare no removal statements. Both statement lifetimes end before commit.

There are 24 randomized AB/BA pairs per declared shape, 288 independent timing processes total. Every process uses a pristine DB copy and a fresh snapshot workspace, with identical explicit warming outside the measured interval and four scan threads. All observations are retained. The boundary is load + scan + full manifest update/commit + snapshot, excluding open/migration/setup. There is no OS-cold-cache claim.

| Shape | Baseline median ms | Prepared median ms | Paired median change | Exploratory 95% interval | Prepared slower /24 |
|---|---:|---:|---:|---:|---:|
| sparse_2048_32_128 | 789.700 | 746.589 | -5.08% | [-6.67, -0.94]% | 5 |
| deleted | 17.019 | 16.314 | -6.93% | [-9.53, -2.02]% | 7 |
| unused_384 | 198.798 | 191.585 | -4.01% | [-5.79, -0.35]% | 7 |
| cfg_192_24_512 | 235.173 | 232.085 | -1.62% | [-6.22, +2.43]% | 10 |
| all_64 | 6.757 | 6.806 | +0.10% | [-3.84, +5.98]% | 12 |
| stale_256_128 | 105.798 | 112.015 | +1.39% | [-0.21, +5.32]% | 17 |

Paired percentage medians are calculated per matched pair; they need not equal the ratio of the two arm medians. Intervals are exploratory paired bootstrap intervals without multiplicity correction. P95/max remain descriptive at 24 pairs.

## Manifest-update phase and tails

| Shape | Baseline update median ms | Prepared update median ms | Paired update change | Baseline full P95 / max ms | Prepared full P95 / max ms |
|---|---:|---:|---:|---:|---:|
| sparse_2048_32_128 | 769.381 | 725.353 | -4.87% | 831.370 / 832.368 | 822.553 / 854.800 |
| deleted | 14.737 | 14.101 | -5.64% | 23.664 / 27.193 | 19.312 / 20.264 |
| unused_384 | 191.400 | 184.762 | -3.60% | 223.047 / 229.407 | 218.607 / 225.701 |
| cfg_192_24_512 | 224.822 | 221.244 | -1.48% | 274.243 / 279.776 | 250.898 / 260.952 |
| all_64 | 0.120 | 0.120 | +3.64% | 8.542 / 10.178 | 9.502 / 28.624 |
| stale_256_128 | 91.770 | 97.360 | +1.72% | 125.978 / 154.176 | 121.521 / 145.514 |

## Exact correctness and failure behavior

Every preflight and timing run passed byte-exact complete logical database dump, report JSON, and snapshot comparison. All package/resource columns, IDs, ownership, payload bytes, placement, source identity fields, source-entry indices, and order-sensitive report/snapshot semantics are retained. No logical fields were excluded or remapped. The independent semantic suite compares typed full rows in explicit primary-key order, which provides deterministic relational comparison without changing stored IDs or fields.

Each final ordinary arm passed 11 CLI tests, 87 core tests, and 3 integration tests in both debug and release, plus formatting and all-target clippy with warnings denied. Each separately instrumented semantic arm passed 97 core tests and 3 integration tests, including 10 added semantic/index/legacy gates; 10 complete output artifacts matched exactly. See gates/SEMANTIC_PASS.json for evidence hashes.

Real SQLite authorizer denials test preparation failures after mixed active writes; injected triggers test step failures. All tested failures fully roll back both tables and repaired payloads, and retries succeed. Hoisting deliberately changes parent-preparation failure timing: baseline may execute the first child DELETE before parent preparation fails; prepared denies the parent before either removal executes. Database rollback parity is proven; unrestricted external callback-history equivalence is not claimed.

Linked SQLite 3.46.0 plans show indexed resource deletion and indexed child lookup for parent DELETE. The absent/wrong/nonleading/restrictive-partial/NOT-NULL-partial matrix remains separate evidence: the candidate does not fix malformed same-name index definitions and introduces no migration. Existing legacy, repair, concurrency, and offline writer-differential tests remain covered.

## Diagnostic attribution, not primary timing

Six separate instrumented-copy runs cover sparse, ordinary deleted, and no-removal cases. They are not extra performance samples and were not used to change the candidate or schedule. Diagnostic preparation/step spans exclude their own aggregate-counter bookkeeping, while the overall removal-loop span includes instrumentation overhead and finalization.

| Shape / arm | Removal preparations | Child / parent executions | Child rows | Removal-loop ms | Commit ms | Full-scan steps |
|---|---:|---:|---:|---:|---:|---:|
| sparse_2048_32_128 / baseline | 4032 | 2016 / 2016 | 258048 | 748.388 | 21.450 | 0 |
| sparse_2048_32_128 / prepared | 2 | 2016 / 2016 | 258048 | 738.341 | 20.620 | 0 |
| deleted / baseline | 120 | 60 / 60 | 15360 | 17.428 | 1.183 | 0 |
| deleted / prepared | 2 | 60 / 60 | 15360 | 14.280 | 0.911 | 0 |
| all_64 / baseline | 0 | 0 / 0 | 0 | 0.000 | 0.003 | 0 |
| all_64 / prepared | 0 | 0 / 0 | 0 | 0.000 | 0.003 | 0 |

The sparse source-proven change is 4,032 removal preparations to 2, retaining 2,016 child and 2,016 parent executions and 258,048 deleted resource rows. Resource INSERTs already reuse prepared statements and were unchanged. No-removal instrumentation independently proves zero removal preparations. Native SQLite memory and total RSS were not measured; no allocator or total-memory claim is made.

In the single sparse diagnostic per arm, recorded SQL preparation totals were 13.646 ms in baseline and 0.034 ms with reuse; child-step time alone remained about 697–702 ms. These instrumented single observations establish counts and suggest that resource deletion remains dominant. They do not causally explain the entire primary-study difference or provide a separate speedup estimate. Diagnostic executable identities retain the original-arm origin labels; their complete instrumented sources and actual binary hashes are separately frozen in diagnostics/SOURCE_FREEZE.json and diagnostics/build.json.

## Scope, provenance, and retained attempts

Installed Rust 1.85.0, locked offline dependencies, separate source/target identities, and the matching bundled SQLite were used. Raw schedule, all 288 raw rows, full summaries, commands, binary hashes, and correctness evidence are retained. Primary source and prior fixture hashes/inventories were checked unchanged. No game/native vendor executable, real-mod-corpus experiment, native Windows benchmark, source promotion, or integration was performed.

The initial harness attempt passed exact parity and linked plans but failed formatting on the added probe example. It was preserved; only that example was formatted before fresh final builds. A read-only WAL-mode probe also created an empty WAL and SHM beside the original sparse fixture. Both completed probe processes had closed before the sidecars were moved into evidence quarantine, preserving bytes and metadata. All six exact original fixture inventories and hashes were verified restored. All final probes use disposable database copies. See HARNESS_FORMATTING_CORRECTION.md and READONLY_PROBE_SIDECAR_INCIDENT.md.

The first primary-timing launch stopped before any sample because later Cargo workspace checks had rebuilt the example binaries after their initial hash capture. Both ordinary release examples were relinked after all checks and re-certified for exact outputs and plans; no Cargo command touched the timing targets afterward. The zero-sample stop, observed hashes, final commands, and certification are retained. The six valid diagnostic runs were not repeated. See FINAL_EXECUTABLE_RECERTIFICATION.md.

## Files

- measurement/timings.jsonl, schedule.json, summary.json, COMPLETE.json: complete fixed study
- preflight/PASS.json and linked-SQLite JSON: final ordinary-tree and exact-output gates
- gates/SEMANTIC_GATE_REPORT.md, SEMANTIC_PASS.json: full semantic/fault/legacy/index gates
- diagnostics/SOURCE_FREEZE.json, build.json, results.json: separately instrumented evidence
- setup.json, build.json: source, harness, compiler and executable identities
- final-certification/PASS.json: post-check final executable and exact-output certification
- report/PREDECLARED_PLAN.md and AUTHORIZED_FREEZE.md: accepted plan and criteria

Stop condition reached: the declared fixed study and criteria are reported. No extra samples or automatic follow-on tuning.
