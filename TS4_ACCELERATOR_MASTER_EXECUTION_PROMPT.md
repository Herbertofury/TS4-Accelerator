# TS4 Accelerator v8.4 Windows Completion Prompt

Continue the existing v8.4 repository. Do not replace the verified physical-shadow mode, weaken fail-closed behavior, modify real Sims 4 data, or claim a speedup without reproducible game measurements.

## First actions

1. Read `README.md`, `PROGRESS.md`, `VALIDATION.md`, `BENCHMARKS.md`, `docs/ARCHITECTURE.md`, `docs/WEB_RESEARCH_V8_2.md`, `docs/WEB_RESEARCH_V8_3.md`, `docs/SAMPLE_PACKAGE_AUDIT.md`, and all source files.
2. Run Rustfmt, Clippy with warnings denied, all Rust tests, the Windows release build, CMake, and CTest.
3. Run the independent DBPF compact-index self-test, 10,000-resource fixture validation, snapshot validator, USN contract validator, and portable/native cache-policy tests.
4. Fix every compiler, linter, unit-test, FFI, validator, and runtime-test failure before starting game tests.
5. Preserve the real Mods, Saves, Tray, Sims 4 Documents tree, and game installation as immutable inputs.

## Mandatory DBPF compact-index matrix

1. Verify all eight legal constant-field flag combinations parse identically to uncompressed index metadata.
2. Verify full and partial type/group/instance-high compaction.
3. Verify compressed payload bytes, offsets, sizes, compression types, committed fields, TGI order, and conflict winners remain exact.
4. Force stale v8.2 shard reuse attempts and confirm format-version rejection and rebuild.
5. Test empty, single-resource, mixed extended/non-extended, malformed, truncated, oversized, and passthrough packages.

## Mandatory cache-policy matrix

The default policy is `observe`. Do not make `normalize` the default from synthetic reasoning.

1. Run `off`, `observe`, and `normalize` on both standard and FPB builds.
2. Confirm the policy is limited to accelerator-owned generated `.package` files opened with `OPEN_EXISTING` and no write/delete/security mutation intent.
3. Confirm every unrelated CreateFile flag and share/access parameter remains exact.
4. Force normalized-open failure and confirm immediate exact-original retry.
5. Confirm the real Mods tree, Resource.cfg, game files, scripts, and arbitrary TS4 files are never normalized.
6. Run `scripts/benchmark-launch.ps1 -CachePolicy compare` with at least three rotating runs per mode after a reboot and again during a warm-cache session.
7. Recommend normalization only when it is observed, never retries, and repeatedly beats observe by more than the benchmark noise margin. Otherwise retain observe.

## Mandatory journal matrix

Test on Windows 11 NTFS with a disposable Mods corpus:

1. unchanged checkpoint reuse;
2. content write with size/timestamp restored;
3. create, delete, rename, and move package;
4. create, delete, rename, and move directory/subtree;
5. `Resource.cfg` change and restoration;
6. change between first probe and second preparation fence;
7. change between second preparation fence and the suspended-process final fence, confirming TS4 is terminated before resume;
8. change after the final fence and confirmation it is caught next launch;
9. journal deletion/recreation or ID change;
10. checkpoint older than retained journal range;
11. malformed/truncated/corrupted checkpoint;
12. mounted-volume, ReFS/non-NTFS, access-denied, and >64 MiB delta fallback;
13. unprivileged read behavior and administrator fallback.

Every uncertain condition must decline the shortcut and enter the existing strong per-package path. No journal failure may authorize reuse.

## Mandatory mapped-prefetch matrix

1. Confirm validated index ranges map at allocation-granularity-correct offsets.
2. Confirm `PrefetchVirtualMemory` success is reported.
3. Force API absence/failure and confirm bounded-read fallback.
4. Test zero-length, malformed, truncated, very large, and passthrough packages.
5. Compare real launch behavior with prewarm enabled and disabled.

## Real-game release order

1. Build `ts4accel.exe` and `ts4accel_runtime.dll` in release mode.
2. Run every independent validator and native test.
3. Validate exact standard and FPB executable/Simulation pair recognition.
4. Validate suspended launch, session-specific runtime handshake, workspace lease, and final USN fence.
5. Compare controlled duplicate-TGI winners with unaccelerated TS4.
6. Load, save, exit, relaunch, and roll back a disposable save.
7. Verify Sims 4 Tray Importer and other tools still use real mod locations.
8. Run protected-tree before/after hashes.
9. Record cold and warm baseline/observe/normalize timings, raw CSV/JSON, medians, runtime policy evidence, and preparation diagnostics.
10. Use ETW/WPA or equivalent tracing to identify the next dominant bottleneck before adding another I/O, decompression, or memory hook.

## Internal adapter prohibition

Do not patch TS4 resource-manager functions, translate reads into DirectStorage, enable BypassIO, substitute decompressed resources, or delete overridden resources until all physical-mode gates pass. Any future adapter requires exact executable/module hashes, versioned signatures/layouts, prologue and invariant verification, disabled-by-default activation, byte-for-byte winner/stream parity, save rollback, and immediate physical-shadow fallback.

## Required output

Produce a Windows x64 release bundle only after applicable gates pass. Include binaries, source hash, licenses, exact build instructions, raw benchmark data, safety audit, conflict proof, fallback/rollback instructions, and an honest list of disabled experimental features. A slower or statistically inconclusive build is not a successful accelerator release.
