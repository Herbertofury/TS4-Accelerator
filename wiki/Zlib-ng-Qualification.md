> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

# zlib-ng 2.3.3 isolated decoder qualification

## Result and decision

The official zlib-ng 2.3.3 source builds and runs in this isolated Linux workspace. Logical decoding checks passed for all 221 owned fixtures and the capacity, null-output, allocation-failure and reset-recovery lanes. This makes it a tested candidate for an owned decoder adapter, not a qualified transparent game replacement.

There is a concrete portability/observability gate: the generic build changes 2–5 bytes after successful logical output in 24 records (12 fixtures × two guard placements), while the system reference leaves those bytes unchanged. The runtime-dispatched build matches the system reference's mapped return and full destination contents on this host and corpus. Its generic fallback cannot inherit that conclusion. Both destination fill patterns, 0xA5 and 0x5A, reproduce these results. Changed bytes are inside the supplied output capacity; no tested outer guard or allocation redzone was violated.

No game binary or private engine routine was executed or modified. No library was installed globally. These tests do not establish Windows ABI compatibility, original bundled zlib 1.2.7 equivalence, real-caller observability or game/FPS/load-time speedup.

## Provenance and build

- Official release: https://github.com/zlib-ng/zlib-ng/releases/tag/2.3.3
- Release commit: https://github.com/zlib-ng/zlib-ng/commit/12731092979c6d07f42da27da673a9f6c7b13586
- Official tag archive: https://github.com/zlib-ng/zlib-ng/archive/refs/tags/2.3.3.tar.gz
- Downloaded archive SHA256: `f9c65aa9c852eb8255b636fd9f07ce1c406f061ec19a2e7d508b318ca0c907d1`
- Archive PAX commit comment matches the official release commit. Source headers and measured runtime both report 2.3.3.

The hash identifies the downloaded bytes; this is official HTTPS provenance plus commit/version consistency, not an independently verified publisher signature. The unchanged source archive and its license are retained in `upstream/`. Third-party source remains attributed to its original authors.

CMake was not installed; the upstream configure/make workflow used existing GCC 14.2.0, make and g++. Both static native-API builds used `CFLAGS='-O3 -march=x86-64 -mtune=generic'`, `--static --without-gzfileops`. The generic build additionally used `--without-optimizations`. The dispatched build compiled supported SSE/AVX variants and retains upstream CPUID/OS-state runtime selection. There is no `-march=native` requirement. Only this AMD EPYC 9V74 cloud host was executed; portability to all x86-64 machines has not been tested.

Both `make test` runs passed. Logs preserve configure feature results, compile commands and upstream test output. Candidate harnesses statically link the selected `libz-ng.a`, use public `zng_*` symbols and do not link system libz. This is an isolated native-API adapter, not a drop-in ABI replacement; some archive-internal symbols are not publicly namespaced.

Measured Linux layouts:

| Library | Header/runtime | Stream bytes | Available-length fields | Total fields |
|---|---:|---:|---:|---:|
| Installed system zlib | 1.3.1 | 112 / 0x70 | unsigned 32-bit | unsigned 64-bit |
| Native zlib-ng | 2.3.3 | 104 / 0x68 | uint32_t | size_t, 64-bit |

The earlier Python reference uses host zlib 1.3.2. None of these is the game's Windows 0x58 stream layout.

## Reproduce correctness

Keep the companion owned `ts4-host-zlib-fixture-corpus` directory and its manifest unchanged. Build only into a scratch directory:

    bash build.sh /tmp/ts4-zlib-ng-rebuild
    bash run_checks.sh /tmp/ts4-zlib-ng-rebuild /path/to/ts4-host-zlib-fixture-corpus /tmp/ts4-zlib-ng-recheck

No install step is present. The build script verifies the archive hash and embedded commit before extracting. Compiled binaries and libraries are excluded from this deliverable; the upstream archive contains source only.

The selected-library harness follows the observed wrapper shape: null destination returns -1 before initialization; otherwise init(windowBits=15), exactly one inflate(Z_FINISH), return total_out only for Z_STREAM_END, -1 otherwise, and end after successful init. Each fresh call owns a distinct opaque allocation context. Zero capacity uses a valid one-byte sentinel address with avail_out=0.

The driver verifies input hashes, output digests, native bounds, cleanup and corpus expectations. The comparison script separately retains full destination differences and native diagnostics; it never consumes failed output as a successful decode.

## Correctness results

Each of three variants ran 546 calls with each of two destination fills: 3,276 calls total.

- 442 baseline calls per run: 221 fixtures × front/tail placement
- 60 capacity calls, including eight valid-pointer zero-capacity calls
- 11 null-output calls, all returning -1 before allocation
- Three fresh valid-invalid-valid lifecycle calls
- 30 allocation-fault/control calls with a union of the relevant allocation indices
- Zero failed logical/bounds checks, decoder guard faults, canary failures, allocator-owner mismatches or leaked callback allocations
- Empty zlib streams succeeded with zero output capacity; tested nonempty streams did not
- Trailing input, concatenated first-stream behavior, dictionaries and malformed-Huffman acceptance agree on this corpus

The generic build has 24 full-destination mismatches per fill. The affected cases are the two 303-byte advertised-window fixtures and 32–64 KiB sequence-pattern fixed/dynamic fixtures. The fixture names containing `dynamic` describe a requested compression strategy; they are not proof every encoded block uses dynamic Huffman coding. The window-32768-header control exercises a distance of 300, not the maximum distance 32768.

The dispatched build has zero mapped-return/full-destination mismatches per fill on this host. Allocation traces differ in 535 records per run, and raw inflate status/totals differ in two injected-failure records. These diagnostic differences remain visible rather than being masked by the outer -1 return.

### Allocation and failure effects

All baseline zlib-ng calls requested one 42,112-byte allocation at init. System zlib usually requested 7,160 bytes at init and sometimes another 32,768 bytes during inflate. Supplied callbacks and opaque owners were used; cleanup was balanced. Allocation layouts, sizes, failure points and peak memory are not equivalent.

In the short-output capacity-260 lane, system allocation #2 failure returns Z_MEM_ERROR and total_out=0 after writing 260 bytes. zlib-ng has already allocated its storage at init, so failure index #2 is untriggered: it returns Z_BUF_ERROR and total_out=260. Both outer results are -1 and the entire destination is equal in this case. Identical numerical failure indices do not identify the same semantic operation across libraries.

The harness now records next_in/next_out offsets independently of total_in/total_out, and hashes the entire capacity-sized destination on success and failure. A failure total_out of zero must never be interpreted as an untouched destination. Fill comparisons cannot detect unchanged-value writes.

### Reset and owner lifetime

A separate guarded probe ran 36 calls across 12 sequential contexts per variant (108 calls total). Each context performs valid → reset → intervening case → reset → valid. Intervening cases are valid control, bad checksum, truncation, short capacity, required dictionary and delayed-allocation-failure injection. Logical output, full fresh-versus-reused destination comparison, guards and final owner-balanced teardown passed within each library.

Only the system library actually encountered the delayed allocation failure in that lane; zlib-ng had preallocated its storage. Retained allocations during reuse are intentional; the opaque owner remains alive until final end. This does not establish concurrent-context, reentrant-allocator or shutdown correctness in the engine.

## Guard and bounded-execution limits

Inputs and output capacities are at most 131,072 bytes. Callback requests above 1 MiB are refused. Known valid fixture payloads are at most 65,537 bytes. Front/tail PROT_NONE guards, read-only input pages, opposite-side canaries and allocation redzones are used. Disposable-child negative controls demonstrate detection of selected guard faults, canary corruption and wrong-owner frees.

Front/tail placement is not a full independent 0..63 input/output alignment matrix. Canaries cannot detect reads within accessible padding or unchanged-value writes. Callback bookkeeping uses separate C++ allocations that are not fault-injected. No candidate sanitizer claim is made. All source and destination buffers here are owned, nonoverlapping and valid.

Still open: original decoder parity; actual Windows integration; real resource corpus; maximum-distance and broader malformed/fuzz coverage; all CPU fallback paths; overflow/alias/alignment matrices; allocator concurrency, ownership and teardown; caller observation of unused-capacity/failure writes; actual load-critical hotness and game performance.

## Performance measurements

See `benchmark/` for separately linked, in-memory fresh-call and clean/dirty-history reset measurements, raw samples and method. Correctness observations above are the integration gates; timings cannot erase a semantic difference. The reserved quiet window completed 1,296 measured batches (12 balanced randomized rounds) in 70.8 seconds. Every batch passed its surrounding output checks. Each process was pinned to CPU 8, warmed up, then measured a calibrated approximately 40 ms batch. Raw order, iterations, elapsed time, ns/call, medians, quartiles and paired ratios are retained.

Selected fresh-call medians, including callback calloc/free and init/decode/end:

| Synthetic output | System zlib ns/call | Dispatched zlib-ng ns/call | Interpretation |
|---|---:|---:|---|
| 32-byte repeat | 214 | 474 | Candidate regression |
| 32-byte seeded fixed literals | 228 | 597 | Candidate regression |
| 32-byte stored | 141 | 456 | Candidate regression |
| 64 KiB repeat | 139,542 | 5,033 | Large improvement on this highly repetitive fixture |
| 64 KiB seeded fixed literals | 212,802 | 164,099 | More modest improvement |
| 64 KiB stored | 20,627 | 2,659 | Improvement on this stored-block fixture |

The generic build regressed against system zlib on all three non-tiny stored cohorts; fresh paired ratios were approximately 0.76–0.94 (system time / candidate time). Clean reset reuse substantially changed the tiny-call tradeoff, but pooling is a separate lifecycle/ownership change, and its init/end costs are outside the repeated loop. Dirty-history reuse retains a previously allocated window; it does not mean every measured call immediately follows a failed operation.

These are hot in-memory synthetic workloads, not a representative game resource distribution. System zlib is dynamically linked and the candidate is statically linked, so tiny results include linkage overhead differences. The symmetric calloc policy differs potentially from the engine's allocator. Timing includes lightweight checks/checksum overhead, not guard mapping, file reads, JSON or full-output hashing. Affinity does not remove co-tenancy, VM scheduling, frequency or cache effects. The largest within-group IQR/median was about 12.5%; raw ranges are retained rather than treating point estimates as universal constants. No aggregate or game-speed claim is justified.

## Artifact map

- `harness.cpp`, `context_harness.cpp`: owned bounded fresh/reset probes
- `run_tests.py`, `run_context_tests.py`, `compare_results.py`: validation and explicit difference reports
- `capture_differences.py`, `difference-snapshots/`, `destination-byte-differences.json`: both complete destination snapshots and exact changed offsets for the 48 paired generic mismatch observations across two fills
- `*-results.json`, `*-differential.json`, `differential-summary.json`: native observations and comparison, retaining failure diagnostics
- `benchmark/`: owned measurement sources, bounded fixtures, raw observations and detailed report
- `build.sh`, `run_checks.sh`: isolated reproduction; no install step
- `provenance.json`, `logs/`, `upstream/`: exact archive, version, build, source license and test provenance
- `SHA256SUMS`: packaged artifact hashes


The fresh/reset correctness lanes were independently rerun with the same logical outcomes and retained differences. See [[Decoder Synthetic Benchmarks]] for the complete workload table.
