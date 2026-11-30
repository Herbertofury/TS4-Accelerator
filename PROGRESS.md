# Progress — 0.7.1-dev.1

Last reconciled: 2026-11-30.

- [x] Recover and verify the complete 103-file Cargo 0.7.0 source lineage.
- [x] Require complete source/configuration freshness checks and guarded publication with rollback.
- [x] Preserve Win32 last-error and original file-request semantics; retain benchmark diagnostics.
- [x] Add equivalent allocation-free ASCII path ordering and record paired microbenchmark results.
- [x] Add bounded read-only actual-binary PE reporting without private hook assumptions.
- [x] Pass the complete native Windows Rust/MSVC/actual-DLL/actual-launcher/package checkpoint ([run](https://github.com/Herbertofury/TS4-Accelerator/actions/runs/46480580716)): 131 Rust tests and all nine CTests.
- [x] Perform the four mandated optimization assessments with explicit applicability and no unsafe cuts.
- [x] Repair suspended-loader initialization and Windows physical-path containment, with native regressions.
- [x] Verify the locked dependency/license inventory and include exact third-party notices and required source availability.
- [x] Complete the actual Rust-launcher synthetic integration gate; final documentation/package commits rerun the same required gates.
- [ ] Verify the final unpublished draft's exact source/binary assets and readback.
- [ ] Obtain the actual current game binary pair and working Windows game-test environment.
- [ ] Complete current-game conflicts/scripts/tools/save/restart/data/performance acceptance.
- [ ] Public release: blocked until those exact-build game gates pass.

Detailed evidence is in VALIDATION.md, SOURCE_RECOVERY_STATUS.md and docs/evidence/optimization-review.md. GitHub source checkpoints are durable. The automatic approval review rejected the separate Drive source-archive upload because that upload/destination was not explicitly authorized; no upload retry or indirect workaround was attempted.

Draft asset creation/readback is a workflow outcome, not a source checklist assumption. The draft workflow attaches exact source/binary identities only after both jobs pass for its commit. Consult that run and BUILD-INFO.json before treating any later artifact as verified.

## Historical progress

The original checklist follows for lineage. Its checked implementation items are not current-game acceptance claims for this build.

> **2026-10-11 recovery development candidate:** the exact v8.4 source was recovered and hardened. See [recovery report](docs/RECOVERY_VALIDATION_2026_10_11.md), [Rust/offline validation](docs/OFFLINE_VALIDATION_2026-10-11.md), [runtime audit](docs/RUNTIME_AUDIT_2026_10_11.md), and [unattended benchmark integration](docs/UNATTENDED_BENCHMARK.md). This is source/test evidence, not a native Windows or Sims 4 release. Historical statements below describe their original checkpoints.

# TS4 Accelerator v8.4 Progress

## Implemented

- [x] Real Mods tree remains read-only and outside the workspace.
- [x] Deterministic Resource.cfg precedence and exact duplicate-TGI winner proof.
- [x] Strong source/output identities, transactional shadow, rollback, and corruption self-repair.
- [x] NTFS journal-certified unchanged path with final suspended-process fence.
- [x] Immutable fixed-width global TGI snapshot.
- [x] Mapped and bounded generated-index prewarming.
- [x] Allocation-safe DBPF index preflight.
- [x] Legal DBPF constant type/group/instance-high compaction in generated packages.
- [x] Shard format bump, hash-domain bump, and explicit version gate preventing stale-layout reuse.
- [x] Narrow generated-package cache policy with default observe-only behavior, opt-in normalization, and original-request retry.
- [x] Removal of unmeasured global process-priority and power-policy overrides.
- [x] Structured preparation diagnostics.
- [x] Three-way baseline/observe/normalize real-game benchmark harness with source hash audit and noise-margin recommendation.
- [x] Independent compact DBPF, snapshot, USN, C++ snapshot, and C++ cache-policy tests.
- [x] Real-world CAS package audit covering 84 resources and mixed raw/zlib LRLE layouts.
- [x] Strict partial resource-range collision and uncompressed-size validation with safe passthrough fallback.
- [x] Independent generated-shard unique-TGI proof before and after writing.
- [x] Deep DBPF auditor, real-world hash contracts, and byte-copy round-trip oracle.
- [x] Obsolete/corrupt parsed-metadata cache rows fail closed to read-only reparsing.

## Required before compiled public release

- [ ] Windows MSVC Rustfmt, Clippy, tests, release build, CMake, and CTest.
- [ ] Standard and FPB real launches on the supplied Bin pair.
- [ ] Three or more rotating baseline/observe/normalize main-menu runs on the target machine.
- [ ] Cold, warm, one-change, output-corruption, journal-reset, and cache-policy off/observe/normalize matrix.
- [ ] Disposable save/load/save rollback and Tray Importer parity.
- [ ] OneDrive, antivirus/filter-driver, non-NTFS, and restricted-journal fallback tests.
- [ ] ETW/WPA evidence before adding another I/O or decompression layer.

## Deliberately disabled

- [ ] Guessed TS4 resource-manager addresses.
- [ ] Broad ReadFile/NtReadFile virtualization.
- [ ] Winner-only resource deletion.
- [ ] Unknown decompression-result substitution.
- [ ] DirectStorage/BypassIO translation without engine-level proof.
- [ ] Claims of a game speedup without paired benchmark output.
