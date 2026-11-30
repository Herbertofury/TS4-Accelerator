> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

# Opt-in omission of compiled snapshot preparation

## Result and scope

This separate candidate is based on the frozen physical-only staging candidate. It adds Launch-only `--snapshot-preparation omit`, accepted only together with `--snapshot-staging physical-only`. The default remains `required`; Scan, Build, InspectSnapshot and ordinary Launch retain snapshot generation/reuse/validation. The preceding staging-only option retains its original preparation behavior unless the new omission option is also selected.

Omission bypasses only the compiled snapshot load/compile operations and its warm-cache prerequisite. Physical shadow generation, manifest maintenance, package parsing, source verification, load-order proof, shadow seals, workspace/game leases, cache policy and launch fences remain. It does not enable a private resource route or change the game. This is owned candidate source, not a deployable release.

## Validation and measured preparation result

Final debug and release checks each passed 126 tests (40 CLI, 83 core, 3 writer differential); the timing test is ignored by default. Formatting, Linux warnings-denied Clippy and Windows-cfg typechecking passed. See retained logs and `validation.json` for exact commands and the compile-only native-dependency limitation.

The separate release timing run passed all 108 paired trials/216 measured calls. The largest empty-workspace fixture changed from 201.1 ms Required to 186.4 ms Omit median, with a paired median ratio of 0.920. Missing-active-metadata medians changed from 2.20→0.79, 16.0→2.51 and 93.9→5.50 ms across the three shapes. Normal-warm results were order-sensitive and are not promoted as a reliable gain. See `benchmark/REPORT.md` for every cell, raw observations, uncertainty and the prominent prewarm/cache-state limitation.

## Selection and migration

    ts4accel launch ... --snapshot-staging physical-only --snapshot-preparation omit

- `--snapshot-preparation required` is the default, including with physical-only staging. `omit` without physical-only staging is rejected before game inspection or preparation side effects. Scan and Build do not accept this Launch-only flag.
- Private Rust prepared-state fields change to `Option<CompiledSnapshotReport>`. There is no public core API or snapshot-format change. The missing-snapshot path computes manifest identity with the existing `compute_manifest_identity` encoder; required mode retains its existing snapshot-report identity clone.
- RuntimeConfig changes its snapshot field to `Option<PathBuf>`, with checked deserialization and validation before launch. Required mode needs a present, nonempty path. Omit needs physical-only staging and no path; a supplied path, including an empty one, is rejected. No dummy file/path is created.
- Old well-formed config JSON still round-trips with its exact default field order and shape. Required-mode serialization omits the new policy field and emits the original snapshot string. Explicit omission emits `snapshot_preparation: "omit"` and omits `snapshot` altogether. A JSON null under omission is normalized to absence on serialization.
- Older consumers requiring a snapshot path cannot consume an omitted config. They must continue using required mode or migrate to the explicit optional-path contract. Do not treat missing paths as ordinary defaults.
- Runtime C++ remains byte-identical to the staging candidate. The new launcher emits the existing physical-only staging token, scrubs every case variant of inherited snapshot path/policy, and emits no snapshot path. A pre-staging runtime has an already-nonfatal absent-snapshot path but lacks the omission diagnostic; mixed-version Windows behavior has not been run. Use matching launcher/runtime builds for the defined contract.
- Existing compiled snapshots/active metadata are left untouched when omitted. Switching back to required mode preserves its established reuse/rebuild/error behavior; omission does not repair or purge snapshot corruption.

## Reports and externally visible behavior

Default runtime config and full-preparation scan summary serialization remain byte-compatible. Launch diagnostics retain schema version 1 with the new field omitted by default; explicit omission adds `snapshot_preparation: "omit"`. Full-preparation scan summaries omit snapshot path/hash only for omission and add the same explicit mode. They do not invent resource-map paths or hashes.

Warm omission prints that the snapshot was intentionally omitted. Required-mode success/fallback text remains unchanged. `last-scan-summary.json` still describes the most recent full preparation and is not rewritten on an unchanged warm launch; `last-launch-preparation.json` records the current Launch selection.

Required behavior remains distinct: missing metadata/binary or stale identity causes the existing full-preparation fallback; malformed active metadata or a corrupt/truncated header still errors. With explicit omission, those snapshot-only conditions do not block a warm physical shadow or force snapshot work. Source and shadow faults still use their established rejection/recovery behavior.

### Generated-index prewarm caveat

The existing prewarm decision remains `prewarm_indexes || !warm_fast_path`. If omission keeps a missing/corrupt-snapshot launch warm, automatic full generated-index prewarm is skipped; `--prewarm-indexes` still forces it. A faster preparation result can therefore shift some I/O into later game reads rather than eliminate it. Preparation-only timing does not establish equal cache state, total startup savings or game speed. Forced-prewarm parity controls are retained in tests; real cold/warm launch measurements remain necessary.

## Correctness and safety evidence

The tests exercise actual `prepare_launch` on bounded owned DBPF fixtures, including an override conflict, a distinct key and an unparsed passthrough package. They compare exact relative physical-shadow names/bytes, generated Resource.cfg, plan and proof bytes, logical manifest/cache data, manifest identity, and original source bytes.

They cover healthy/missing/malformed/stale snapshots, forced full hashing, a regular-file sentinel where a snapshot directory would be created, snapshot-preserving mode changes, same-size/same-mtime source and output tampering, shadow cache faults, default Scan/Build snapshot behavior, invalid policy/path combinations, poisoned inherited environment and forced index prewarm. Required-mode outcomes are checked separately rather than assuming every corruption is an error.

Malformed DBPF input remains the baseline's byte-preserving passthrough behavior. An invalid physical shadow rejects warm reuse and can be rebuilt; removing an extra output can reuse all valid planned packages, so a rebuilt-output counter of zero is not alone a failure.

All core algorithms and C++ runtime sources remain byte-identical to the staging base. Both warm paths still call the existing sealed-shadow and source/journal checks. The final suspended-process fence and resume/checkpoint ordering are unchanged.

The exact comparison contract and intentionally different workspace/report fields are detailed in `benchmark/REPORT.md`. Raw SQLite and cross-workspace seal/report bytes are not claimed identical.

## Inherited limits and outstanding gates

- The existing shadow seal verifies proof/plan location and existence, not their contents. This patch neither introduces nor repairs that limitation.
- Linux tests exercise portable strong identity checks. They cannot prove live NTFS journal behavior, suspended-process freshness or mutation-free execution through resume. Concurrent file mutations remain bounded by the existing checks, with the same unsupported-platform limitations.
- Windows-cfg Rust checks use an altered native-dependency path: SQLite's external-library branch falls back to link metadata plus pregenerated bindings; no SQLite native library is provided or linked. BLAKE3 uses its pure-Rust feature. This is typechecking only, not native C compilation/linking or Windows execution.
- No Windows DllMain, MinHook, launcher injection, actual game startup or game runtime was executed. No FPS or total-load-time gain is claimed.
- Benchmarks, when included, measure only the stated owned preparation boundary. They exclude runtime staging, launch index prewarming, game reads and production data; empty-workspace trials do not flush OS caches.

See the final validation and benchmark records for exact commands, counts, source hashes, raw observations and measured scope. Compiled binaries, build targets and dependency caches are excluded from the deliverable.

## Toolchain-selection incident

An initial formatter command followed the inherited `rust-toolchain.toml` default `stable` selection rather than the intended existing 1.85 toolchain. Rustup auto-installed five stable components before interruption. Installed metadata declares Rust 1.99.0, dated 2026-10-01, with distribution URLs on `static.rust-lang.org`; 166 regular files total 645,977,519 bytes. The interrupted output does not establish whether it had already entered the new formatter before Ctrl-C.

This installation was unnecessary and exceeded this phase's existing-toolchain-only scope. It is retained untouched and excluded from the deliverable. The incident log and read-only installed metadata are preserved. All successful formatting, tests, Clippy, Windows-cfg checks and release compilation use explicitly selected existing Rust 1.85.0; qualification was repeated with `cargo +1.85.0` and rustup auto-install disabled. No source or performance conclusion relies on the added stable toolchain. Further reproduction commands must pin the toolchain and set `RUSTUP_AUTO_INSTALL=0`.


---

# Preparation benchmark results

**Useful result:** omission avoids an irrelevant missing-snapshot fallback while preserving the tested physical results. The largest empty-workspace fixture also showed a modest preparation reduction. Ordinary warm-path results are order-sensitive and are not promoted as a reliable gain.

These are synthetic Linux preparation timings with warm OS caches, not game startup timings. Generated-index prewarm, runtime snapshot staging, launch/injection and game reads are excluded. Missing-snapshot omission changes the existing automatic-prewarm decision; some I/O can move later unless `--prewarm-indexes` is forced.

## Retained results

Twelve pairs per cell. Ratio is the median of paired Omit/Required elapsed times; below 1 means less measured preparation time. Median times are separate arm medians, so their quotient need not equal the paired median.

| Packages × entries | Scenario | Required ms | Omit ms | Paired ratio | Within-run 95% interval | Faster pairs |
|---|---|---:|---:|---:|---|---:|
| 8 × 16 | empty-workspace | 2.796 | 2.683 | 0.951 | 0.856–1.059 | 8/12 |
| 8 × 16 | missing-active-metadata | 2.199 | 0.790 | 0.370 | 0.356–0.391 | 12/12 |
| 8 × 16 | valid-warm | 0.857 | 0.776 | 0.940 | 0.723–0.972 | 10/12 |
| 64 × 128 | empty-workspace | 29.689 | 28.880 | 0.947 | 0.924–1.015 | 9/12 |
| 64 × 128 | missing-active-metadata | 15.999 | 2.506 | 0.151 | 0.142–0.158 | 12/12 |
| 64 × 128 | valid-warm | 2.541 | 2.436 | 0.978 | 0.868–1.083 | 6/12 |
| 128 × 512 | empty-workspace | 201.125 | 186.423 | 0.920 | 0.908–0.945 | 11/12 |
| 128 × 512 | missing-active-metadata | 93.942 | 5.503 | 0.059 | 0.057–0.060 | 12/12 |
| 128 × 512 | valid-warm | 5.408 | 5.042 | 0.960 | 0.817–1.042 | 7/12 |

All 108 pairs and 216 measured calls passed exact shadow/plan/proof/logical-manifest/cache parity and source-byte/identity checks. Required returned a real valid snapshot; Omit returned none and preserved surviving snapshot artifacts. Expected warm/cold path assertions passed per call. The same verified executable was used for both modes; pre/post SHA256 and embedded BLAKE3 hashes match. All source hashes remained unchanged.

## Exact comparison contract

The benchmark arms use different fresh workspaces under one trial directory but share the same unchanged absolute source paths. There is no blanket whole-directory or whole-report byte-equality claim.

- Compared byte-for-byte: each relative physical-shadow file's bytes (including generated Resource.cfg), `last-plan.json` bytes, and load-order-proof JSON bytes. Only the inventory key is made relative to its own shadow root; file contents are not normalized.
- Compared as complete logical values: `WarmManifestSummary` and the decoded manifest parse-cache serialized as JSON values. No fields are stripped. Source canonical paths are identical because the source tree is shared. Raw SQLite/WAL bytes are not compared.
- Independently checked in each arm: the existing seal loader accepts its own shadow, the seal/manifest identity agrees, source counts and winner/conflict counts agree, and original source bytes/metadata/strong identity are unchanged.
- Not required to be byte-identical across separate workspaces: shadow-seal JSON (absolute report paths and output metadata can differ), BuildReport as a whole, workspace paths, timing/created-time diagnostics, snapshot presence or snapshot path/hash fields, and reused/rebuilt/no-op indicators when Required takes a fallback but Omit stays warm.
- In the same-workspace correctness matrix, warm omission additionally preserves the existing seal bytes exactly. Omit preserves all surviving active-snapshot metadata and binary bytes relative to its own before-state; a fresh omitted workspace creates none. Required snapshots are independently deep-validated and their manifest identity matches the shared source manifest.

## Order effects and uncertainty

The largest empty-workspace paired median ratios were 0.917 with Required first and 0.928 with Omit first. It avoided creating a 4,732,032-byte snapshot in that fresh workspace. Missing-metadata savings remained strong in both orders for all three shapes; already-existing binary snapshot bytes were intentionally retained in both arms.

Normal-warm medium/large results changed direction by order: Required-first ratios about 0.868/0.817 versus Omit-first about 1.083/1.030. The small empty-workspace cell also had a broad range and an interval crossing 1. Those results are treated as noisy/order-sensitive, not evidence of a universal warm or small-workload benefit. No outliers, regressions or trials were removed.

Intervals are fixed-seed, 5,000-resample nonparametric bootstrap intervals of paired medians, conditional on this one process, host and fixture set. Fresh per-arm workspaces provide independent preparation state, not independent machines or benchmark processes. The host is shared, CPU affinity/frequency are not controlled, and no OS cache flush was performed. Allocation counts, RSS and page faults were not instrumented.

## Reproduction and provenance

- Raw observations, full schedule and per-call outcome/artifact sizes: `results.json`
- Parsed/validated summary including order strata and min/max: `summary.json`
- Deterministic analysis: `python analyze_benchmark.py benchmark/results.json --output benchmark/summary.json` from the bundle root
- Exact ignored-test harness and run instructions: `source/crates/ts4accel-cli/src/snapshot_omission_bench.rs` and adjacent `.README.md`
- Existing preparation diagnostics were part of the measured function; stdout was redirected to `stdout.log` with test capture disabled. Fixture creation, seed calls, reads/checks, JSON, cleanup and post-run deep validation were outside both timed intervals.
- Actual release executable SHA256: `115be6d58945c9c23d7ff989d007160e75ab4205a46e758d37b5fc8e7feec9de` (executable excluded from bundle).
- Explicit Rust 1.85.0, RAYON_NUM_THREADS=4; source/host/toolchain records in `logs/`.

Recommendation: retain this as an explicit candidate for real Windows cold/warm launch qualification, especially when the compiled snapshot is not a physical-route consumer. Do not change the default based on these measurements.
