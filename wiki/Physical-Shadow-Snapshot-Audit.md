> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

# Physical-shadow snapshot: avoidable-work audit

Read-only audit, 13 October 2026, of `ts4-combined-rust-validation/source`. Exact source hashes and a reproducible reference inventory accompany this report. No source edits, compilation, benchmarks, vendor execution, new dependencies or private-route activation occurred.

## Finding

**Yes: physical-shadow mode builds and stages a compiled-resource lookup that has no in-tree production lookup consumer.** It is not wholly unused today: Rust preparation requires its metadata, and runtime reports its counts. Those bookkeeping dependencies must be separated before omitting generation. The physical-shadow safety proof itself does not consume snapshot bytes.

The smallest candidate is to skip runtime staging in explicitly physical-only mode. The larger cold-start candidate also omits snapshot generation/reuse in Rust. Neither change is implemented or benchmarked here.

## Consumer and dependency trace

Paths below are relative to the audited source root.

| Boundary | Source evidence | Consequence |
|---|---|---|
| Cold/full preparation | `crates/ts4accel-cli/src/main.rs:703-733` | Always load or compile snapshot after manifest update, including physical-only launches. Scan and Build share this preparation (`164-191`). |
| Warm preparation | `main.rs:478-491,538-551` | Both journal and portable paths require `Some(snapshot)` as well as a sealed shadow. Missing/stale snapshot can force full preparation; malformed metadata can propagate an error. |
| Snapshot-derived bookkeeping | `main.rs:616,726-772,777-785` | Cold journal summary takes manifest identity from snapshot report; diagnostics carry path/hash/counts. Prepared types and RuntimeConfig require snapshot (`123-129,391-410`). |
| Launch | `main.rs:332-344`; `windows_launch.rs:66-85` | Serializes snapshot path and always exports `TS4ACCEL_SNAPSHOT`; no expected snapshot digest is passed. |
| Runtime staging | `runtime/src/dllmain.cpp:14-16` | Installs/maps/validates snapshot before installing physical hooks. Failure is explicitly nonfatal (`29-32`). |
| Actual lookup | `runtime/src/compiled_snapshot.cpp:335-454`; `runtime/tests/snapshot_tests.cpp` | Lookup/source-path APIs are only called by tests or their own wrapper. No in-tree physical redirect uses them. |
| Physical route | `runtime/src/path_redirect.cpp:315-345`; `runtime/CMakeLists.txt:17-28` | Six kernel32 file/enumeration hooks use roots/session/cache policy, not snapshot data. No compiled private resource-manager adapter exists, even for recognized game profiles. |
| Other maps | `crates/ts4accel-core/src/prewarm.rs:71-109,193-265` | Generated DBPF-index prewarming is separate and must not be removed by a broad “skip snapshots” edit. |

### Safety and final proof remain independent

- `shard.rs:102-109` has no snapshot path/digest in ShadowSeal. `115-218` validates manifest/options/counts, proof/plan paths, Resource.cfg hash, output strong tokens and exact output inventory.
- `shard.rs:432-434,601-604,761-839` separately constructs the load-order proof, verifies generated packages and checks source stability. Do not remove these resource-entry traversals merely because snapshot construction is skipped.
- `snapshot.rs:743-760` computes manifest identity from package metadata, without constructing snapshot tables. The same encoder is used by warm manifest matching (`manifest.rs:305-327`), and shadow generation already calls it directly (`shard.rs:454,498,660`). Replace the incidental `state.snapshot.manifest_identity` dependency, not the identity algorithm.
- Journal checkpoints include `SNAPSHOT_VERSION` in a format-contract string (`change_journal.rs:106-112`); that is a compatibility tag, not a dependency on an existing snapshot file. Preserve its established identity semantics in the initial candidate.
- Runtime readiness precedes the final source NTFS fence and immediate resume (`windows_launch.rs:115-148`). Keep workspace/game leases, path-hook failure handling, source fences and post-resume checkpoint ordering intact. Snapshot absence already permits readiness; slow synchronous staging can still consume the shared 15-second readiness budget (`24,116-122`). No timeout was measured here.

## Work and allocation cost

Let P be package count, R parsed resource occurrences, U unique TGIs, and L encoded source-path bytes. The encoded file is exactly `128 + 64P + 48R + 32U + L` bytes for this format (`snapshot.rs:14-19,262-306`).

- Compilation creates source-path tables, an R-entry metadata vector, sorts it O(R log R), builds U chains and materializes the complete byte vector (`209-330`). This work is additional to independent shadow ordering/proof work.
- It hashes/validates the encoded data, hashes the complete content, writes or reuses the file, then rereads and deeply validates it (`65-116,198-206,552-576`). Existing same-name files get two file validations (`91,98`). The original encoded vector remains in scope while file validation allocates another file-sized vector; this is source-level allocation structure, not measured RSS.
- Rust warm reuse reads only JSON/header/metadata (`133-195`), so its normal per-launch saving is small. More importantly, removing an irrelevant missing-snapshot prerequisite avoids a fallback rebuild.
- Runtime mapping performs O(P + R + U) structural traversal (`compiled_snapshot.cpp:116-175,265-307`) and retains the mapping to process exit (`dllmain.cpp:45-47`). Mapped file size is not equivalent to committed/resident RAM. Runtime does not verify the snapshot payload checksum, so do not call this an additional cryptographic seal.
- Existing `examples/profile_preparation.rs:61-69` exposes `snapshot_ms`. No isolated time or allocation measurement was run; no FPS or game-startup percentage is justified.

## Smallest testable proposal

1. **First candidate, runtime-only:** branch immediately before `dllmain.cpp:15` on an explicit physical-only staging policy. Skip `InstallCompiledSnapshot`; continue the unchanged lease, path hooks and readiness path, reporting “not requested” rather than “unavailable.” Keep snapshot APIs/tests for explicit diagnostics. This saves mapping/traversal but does not yet save Rust compilation.
2. **Second candidate, preparation:** make snapshot presence optional only for the explicitly physical-only path. Guard `main.rs:726-733`, and make warm acceptance at `491/551` require the existing sealed shadow/source proof without requiring a snapshot. Compute manifest identity directly from the report; make report/config path/hash optional; omit the environment value instead of inventing an empty file. Preserve inherited-environment scrubbing. Keep explicit snapshot generation/inspection available, initially retaining Scan/Build behavior if that minimizes compatibility changes.
3. Do not infer mode from “unknown game build”: recognized builds also have no active private adapter. Do not enable one as part of this optimization.

**Acceptance tests before promotion:** physical mode with valid/missing/corrupt/stale snapshot must produce identical shadow bytes, winners, seal and source proof; explicit snapshot mode retains existing checks. Missing/mutated shadow output, changed source identity, dirty final fence, invalid roots/session, lease failure and hook failure must still fail or rebuild exactly as before. Verify no snapshot open/map or compile/write occurs in the omitted mode, and that inherited snapshot variables cannot revive staging. Test mode transitions and old workspace/config data. Reserve a quiet window for paired cold/one-change/warm preparation measurements and peak-allocation evidence; Windows runtime initialization/readiness remains a separate required gate.
