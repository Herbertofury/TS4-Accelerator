> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

# Isolated native system-zlib reference harness

This advances the decoder specification using installed tools and owned fixtures. No game binary, private engine routine, candidate decoder library, installation, download or runtime patch is involved. Compiled executables are deliberately excluded from this deliverable.

## Reproduce

The companion `ts4-host-zlib-fixture-corpus` directory is required; keep its manifest and fixture bytes unchanged. With the system C++ compiler and zlib development headers already available:

    g++ -std=c++17 -O2 -Wall -Wextra -Wpedantic -Werror harness.cpp -lz -o /tmp/ts4-host-native-harness
    python run_tests.py --binary /tmp/ts4-host-native-harness --corpus /path/to/ts4-host-zlib-fixture-corpus

The driver checks every corpus file against its manifest, writes bounded temporary plans/output, invokes the harness, checks results, runs harness negative controls, and writes `results.json`. Temporary raw outputs are removed afterward. To preserve published results, pass `--results /tmp/my-native-results.json`.

The harness alone accepts `PLAN.tsv OUTPUT_DIRECTORY`. Plan columns are: tag, fixture path, capacity, null-output flag, allocation failure index (0 disables), and placement (`front` or `tail`). Its `--self-test` mode intentionally faults three short-lived child processes to verify protections; core dumps are disabled for those children.

## Exact native sequence and ABI

Each admitted nonnull-destination call uses:

1. Zero-initialized native z_stream with source pointer, unsigned 32-bit source length, owned allocation/free callbacks and per-call opaque context
2. inflateInit2(windowBits=15)
3. Exactly one inflate(Z_FINISH) after successful initialization
4. Result `total_out` only for Z_STREAM_END; otherwise signed `-1`
5. inflateEnd after every successful initialization, including decode failures

Null destination returns `-1` before initialization. Zero capacity uses a nonnull address backed by one accessible sentinel byte and passes avail_out=0; the sentinel must remain unchanged.

Measured environment:

- GCC 14.2.0
- Installed zlib header and runtime: 1.3.1
- Linux x86-64 pointers: 8 bytes; uInt: 4 bytes; uLong: 8 bytes
- Native z_stream: 112 bytes (`0x70`), alignment 8
- Offsets: next_in 0, avail_in 8, total_in 16, next_out 24, avail_out 32, total_out 40, zalloc 64, zfree 72, opaque 80

This is not the game's Windows `0x58` stream layout. It also differs from the preceding Python reference, which uses host zlib 1.3.2. Versions, offsets, library/header hashes and compiler commands are recorded. Raw status 999 in a record means the corresponding function was not called; it is a harness sentinel, not a zlib status.

## Results

546 native invocations passed in each of three builds: optimized, unoptimized/debug, and UBSan-enabled owned harness. All three result documents were byte-identical.

- 442 baseline calls: all 221 corpus fixtures, each with front and tail placement
- 60 capacity sweeps, including 8 valid-pointer zero-capacity calls
- 11 null-destination calls, all failing before any allocation
- 3 sequential valid-invalid-valid calls with fresh per-call state
- 30 allocation-fault/control calls; 16 actually triggered an allocation failure
- Zero decoder guard faults, canary failures, mismatched frees or leaked callback allocations
- Zero-capacity empty streams succeeded in both placements; nonempty streams failed
- Baseline successful bytes, lengths and consumed-input counts matched the recorded Python 1.3.2 corpus observations; baseline failure acceptance also matched

This is agreement between these two host references on this corpus, not vendor or candidate equivalence. The malformed-Huffman controls, first-stream/trailing data, dictionary errors and smaller-advertised-window observation retain that limitation.

### Allocation behavior observed

The system decoder requested a 7,160-byte state allocation at initialization. Most successful single-shot paths used only that callback allocation. Some incomplete/error paths additionally requested 32,768 bytes during inflate. Allocation event phase 1/2/3 means init/inflate/end.

Injection covers every observed allocation index in selected representative cases, plus a fail-index-beyond-last control. Callback scratch allocations are zero-initialized and have independent 32-byte redzones. Accounting concerns allocations requested through zlib's supplied callbacks; harness bookkeeping/standard-library allocations are not fault-injected or included in those totals. This is not an assertion about the engine allocator's behavior.

### Concrete failure-write caveat

When a 261-byte payload was decoded into capacity 260 and its second allocation was forced to fail, native inflate returned Z_MEM_ERROR with total_out=0, yet all 260 destination bytes differed from the initial sentinel. Both placements showed this. Cleanup remained balanced.

These are observed failure side effects, not usable decoded output. A failed operation can modify bytes beyond the amount reported in total_out. Therefore neither total_out nor the return sentinel proves the destination remained untouched. A replacement still needs proof that callers do not observe failure/slack writes, or it must preserve those effects or retain the original path.

The field `slack_bytes_changed` records bytes differing from the sentinel in `[reported total_out, capacity)`. On failure that range need not be genuine unused output slack. There were two such failure cases and no successful-slack-change cases in this corpus. Sentinel comparison is only an observation of changed byte values; writing the same value would not be counted.

## Guard and control coverage

For each baseline fixture:

- Tail placement ends the readable input and writable output range at a PROT_NONE page boundary (except the intentional accessible zero-capacity sentinel)
- Front placement starts the range immediately after a PROT_NONE page
- Input's accessible pages are made read-only after copying
- Opposite-side 64-byte canaries detect selected writes into accessible padding
- Callback allocations have their own redzones and owner/free accounting

Harness self-tests verified SIGSEGV for an exact trailing-boundary write, leading-boundary read and write to a read-only input page. Separate deliberate canary corruption, allocation-redzone corruption and wrong-owner-free attempts were detected. These intentional child faults are not decoder failures.

Limits: front/tail placements are not an exhaustive independently varied 0..63 alignment matrix. Canaries cannot detect reads into accessible padding or unchanged-value writes. No finite corpus establishes universal memory safety. UBSan instrumented the owned harness only; the installed shared zlib was not rebuilt or established to be sanitizer-instrumented.

## Bounds and remaining gates

Input and output capacity are each limited to 131,072 bytes; callback requests above 1 MiB are refused. Known valid corpus payloads are at most 65,537 bytes. No unbounded flush, decompression bomb, invalid-pointer probe, overlap call or giant fake buffer is used in decoder tests. Guard self-tests touch only explicitly allocated owned memory in disposable children.

Still unrun: libdeflate/zlib-ng/zlib-rs candidate parity; vendor decoder execution; actual Windows ABI; native reset/pooling; concurrent contexts, reentrant allocators and teardown; host ownership/thread affinity; full overflow/alias/alignment matrices; real resource corpus and caller observability; game profiling and speed tests. The guards/allocation tests here do not close those gates.

## Deliverables

- harness.cpp: own-source C++ harness
- run_tests.py: stdlib driver and validation
- results.json: all 546 native records, environment and self-test results
- build-verification.json: toolchain/library/source hashes and three-build agreement
- SHA256SUMS: artifact hashes, excluding itself

No compiled executable or copied system library is included.
