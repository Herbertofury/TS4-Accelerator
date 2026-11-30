# Offline source-candidate validation — 2026-10-11

This is a source development checkpoint, not a Windows release or proof of faster Sims 4 startup. Original archive SHA256: `f26942b5f6995d122f9cbc77d16f2d8b7e25d28cbb19b97c2f29e77de7f041a5`.

## Correctness and build bring-up

- Original archive and complete original source manifest verified before edits.
- Linux Rust stable 1.99.0 workspace compilation, tests, warnings-denied Clippy, formatting and release build run successfully. All 67 Rust tests passed (11 CLI + 56 core), including EOF hash coverage and the lock-hardlink regression.
- Windows `x86_64-pc-windows-msvc` Rust code was type-checked/linted from Linux. This used pure-Rust BLAKE3 and external SQLite binding configuration to avoid unavailable native MSVC dependencies. It did **not** link or execute Windows binaries and does not validate native SQLite/assembly, runtime DLL, injection or game behavior.
- Workspace minimum Rust version raised from the inaccurate 1.82 declaration to 1.85, matching locked dependencies. Official Rust 1.85.0 passed all 67 Linux tests and the same Windows-cfg all-target typecheck.
- Fixed snapshot self-test fixture: it now writes a real BLAKE3 checksum when the dependency is present and checks that structurally legal body corruption is rejected. Structural-only self-tests explicitly report an unchecked checksum when the dependency is absent. Real snapshots still require checksum verification unless the caller explicitly allows structural-only validation.
- Boxed the private journal checkpoint in its in-memory fence to satisfy the enum-size lint without changing serialized checkpoint format. Regression test confirms checkpoint advancement preserves tracked references and manifest summary.
- Added portable wait-status, finite-timeout, module-identity, export-rebasing, address-overflow, executable-span, PE-header and memory-scan-progression regression tests.

## Real-package verification

Three recovered CAS packages matched every existing hash/structure contract. They contain 84 resources: 68 zlib streams and 16 raw payloads.

The actual Rust builder produced one 84-resource shard. It is byte-identical to the independent Python merge oracle, SHA256 `9c35d2e00d39a6aee24fa8ca0729a6c76c3e2b106701d0f86ed955acf8c11f12`. Independent deep DBPF/zlib audit and BLAKE3-enabled snapshot validation passed. The original source files were not changed. Copyrighted source and merged CC payloads are excluded from the source deliverable.

## Measured preparation optimization

The verifier previously allocated and zero-initialized two 1 MiB buffers for every resource, even a 26-byte payload. Buffers now use `min(stored resource length, 1 MiB)`. Every byte is still compared. Large resources retain the same streaming chunk limit; empty resources allocate no payload buffer.

For the 10,000-resource tiny-payload corpus, aggregate requested buffer storage across comparisons changes from 20,971,520,000 to 520,000 bytes. These are allocation-volume figures, not peak resident memory.

Six AB/BA alternating pairs on the same unchanged 10,000-package corpus/workspace:

- Before median: 1.3086 seconds
- After median: 0.6024 seconds
- 54.0% lower elapsed preparation time in this measured Linux workload
- All runs preserved all 10,000 exact winners and reused all 46 verified shards

This is not a Windows journal-path, game-startup or FPS measurement. The first baseline was built during toolchain setup and is not used for the controlled improvement claim.

After optimization, the phase profiler measured approximately 197–241 ms for shadow processing, 118–131 ms for scan, and 77–86 ms for the final source fence. No further integrity checks were removed or bypassed to improve these numbers.

### Varied payload and failure regression matrix

A separate deterministic 64-package corpus covers empty/raw/zlib payloads, tiny resources, 4 KiB/64 KiB, 1 MiB boundaries and 2 MiB+ resources, including incompressible zlib streams. Four alternating pairs per scenario produced:

| Scenario | Before median | After median |
|---|---:|---:|
| Unchanged | 71.09 ms | 69.39 ms |
| One changed source, same size/restored timestamp | 49.09 ms | 45.89 ms |
| Corrupted generated output, same size/restored timestamp | 68.74 ms | 68.01 ms |

These short-run differences are small and not a robust general speed claim. A single first-build pair was 61.49 vs 65.52 ms and is inconclusive; first-build is not OS cold-cache. Every pair produced byte-identical generated packages, passed independent deep zlib/DBPF audit and preserved all source hashes. Each changed-source run reparsed the changed package. Each corruption run refused all previous generated output reuse and rebuilt the shadow.

The 10,000-package safety matrix also verified one source mutation reparsed exactly one package/reused 45 shards, and one generated-output mutation forced zero reuse/all 46 shards rebuilt.

### Reproduce

Build a pre-change binary and the candidate binary with the same Rust toolchain/profile and locked dependencies. Then run:

```sh
python tools/benchmark_buffer_verification.py --before OLD_BINARY --after NEW_BINARY --output NEW_DIRECTORY --pairs 4
```

The output directory must not already exist. The command writes full raw logs, binary hashes, exact fixture dimensions and `report.json`. All mutation tests touch only its generated corpus. For phase timings:

```sh
cargo run --release --locked -p ts4accel-core --example profile_preparation -- MODS WORKSPACE
```

The source Mods tree and its parent remain protected; choose a workspace outside both. The profiler does not launch the game. Optional `--full-hash` forces the full parser path and should not be mixed with cached-scan measurements.

## Follow-on development validation

The conservative small-file hash-buffer change and full paired matrix are documented in [HASH_BUFFER_OPTIMIZATION_2026_10_11.md](HASH_BUFFER_OPTIMIZATION_2026_10_11.md). The 10k tiny unchanged workload measured 41.6% lower elapsed preparation time in its own controlled comparison. Mixed and large workloads remain inconclusive; this result must not be chained with the earlier 54% figure. Larger files retain their original hashing buffer implementation.

A full `x86_64-pc-windows-gnu` release and all-target test executable cross-link now pass with bundled SQLite and default native BLAKE3. This strengthens compilation evidence, but is not native MSVC compilation or Windows execution. The earlier MSVC-cfg check remains a separate, limited gate.

## Launcher hardening and remaining native gate

The launcher now shares a finite 15-second budget between DLL loading and readiness, handles non-signaled wait results, and gives failed-process cleanup a finite 5-second wait. It does not free the remote DLL path while a loader thread may still use it. A failed termination/cleanup is explicitly reported with the process ID. It no longer treats a truncated DWORD thread exit value as proof of a 64-bit module load; the session-specific readiness handshake remains required.

The remote loader entry is no longer assumed to share the local process's absolute address. A read-only public-Win32 resolver:

1. Requires both processes to be native x64.
2. Locates the local export's containing executable Kernel32/KernelBase image.
3. Enumerates remote committed image allocations using `VirtualQueryEx`, without depending on an initialized loader list.
4. Requires matching backing mapped-file path, PE machine, image size and timestamp; rejects duplicate matches.
5. Rebases a checked export offset into the remote image.
6. Requires the full 16-byte entry span to be inside both image bounds and executable regions, and those entry bytes to match.
7. Rechecks the launch deadline before remote thread creation.

This is an entry-compatibility check, **not whole-module cryptographic authentication**. Copy-on-write modifications can remain labeled `MEM_IMAGE`. Missing mappings, unavailable names, identity differences, ambiguous matches, malformed headers, non-executable spans, differing entry bytes or timeout all decline injection. There is no blind local-pointer fallback and the game is not resumed merely to make a resolver succeed.

The actual availability of Kernel32/KernelBase images before loader initialization remains untested. A native Windows child-process fixture must prove both successful resolution and all failure/cleanup paths before game installation or launch is recommended. NTFS journal behavior, C++ DLL linking/injection, standard/FPB startup, conflict/save/Tray parity and paired real-game benchmarks remain mandatory.

Primary API references:

- [VirtualQueryEx](https://learn.microsoft.com/en-us/windows/win32/api/memoryapi/nf-memoryapi-virtualqueryex)
- [GetMappedFileNameW](https://learn.microsoft.com/en-us/windows/win32/api/psapi/nf-psapi-getmappedfilenamew)
- [ReadProcessMemory](https://learn.microsoft.com/en-us/windows/win32/api/memoryapi/nf-memoryapi-readprocessmemory)
- [Toolhelp limitations for uninitialized/suspended processes](https://learn.microsoft.com/en-us/windows/win32/api/tlhelp32/nf-tlhelp32-createtoolhelp32snapshot)
