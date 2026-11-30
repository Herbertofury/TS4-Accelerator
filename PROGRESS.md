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
