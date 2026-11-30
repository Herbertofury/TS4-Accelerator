> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

# Actual Rust DBPF writer: isolated logical-cursor candidate

13 October 2026. Source-development qualification on Linux x86_64 with Rust 1.85.0. This is not a Windows release, deployed mod, game-loading benchmark, or FPS result. The recovered source and other optimization candidates remain unchanged. This candidate is not merged with the separately validated parse-cache repair.

## Result

The actual Rust writer now counts accepted bytes instead of asking `BufWriter` for its position 3N+1 times. On Rust 1.85, those position queries drain pending buffered bytes. The candidate keeps the buffer intact, verifies measured logical positions against the index plan, explicitly flushes, independently checks the physical file length, retains `sync_all`, closes, and uses the same rename installation.

Qualification passed:

- The unchanged baseline passed its 67 existing workspace tests and formatting.
- The candidate passed all 81 distinct workspace tests in both debug and release profiles: 67 existing tests plus 11 new unit tests and 3 new integration tests. No failures or ignored tests. The two example targets contain zero tests.
- Warnings-denied all-target Clippy, full-workspace formatting, and locked offline Linux release compilation passed. The first Clippy run found one unnecessary test-only Vec; this was fixed and the failing log retained.
- Thirty release-mode smoke outputs and all 720 benchmark outputs matched independently constructed expected DBPF bytes exactly, with comparison outside timing.
- Nine real output-file EFBIG failures, induced by reducing only each child process's file-size resource limit, propagated without replacing any existing destination.
- Exact regeneration of both the candidate and baseline support module, exact patch reconstruction, source hashes, and unchanged original manifest verification passed.

The strongest result is a substantial preparation-writer improvement for synthetic many-small-resource packages. Large and buffer-boundary cases remain inconclusive. There is no proof of universal non-regression and no evidence here about actual game loading, frame rate, or frame-time lows.

## Production change and scope

Only `crates/ts4accel-core/src/dbpf.rs` changes production behavior. Four additional paths are tests or a qualification example. Public writer API, dependency versions, lockfile, DBPF key order, compact flag calculation, compressed payload bytes/metadata, source mapping/range checks, alignment (16 bytes before payloads, 4 after each resource), and returned length are retained.

`ShardLayout` performs checked index-end and alignment arithmetic and retains the original DBPF size/address restrictions. `LogicalWriter<W>` implements Write but not Seek. It checks addition before an inner write and counts exactly the bytes the inner writer successfully accepts, including short writes. Standard write_all retries Interrupted and propagates WriteZero and other errors. The emitter validates the exact measured end of the header/index, every payload offset, and the final logical length. This does not rely only on the predicted index size.

The success path is emission → explicit flush → physical file-length check → sync_all → drop → rename. There are no writes through get_mut. Existing downstream full byte/source verification remains necessary: a size assertion alone cannot detect equal-length corruption or changed input content.

Error behavior is intentionally not promised to be byte-for-byte identical. Deferred buffer drains can expose a later source/mapping error before a pending output-write error, whereas the original forced an earlier flush. Failed temporary bytes, error timing, and Drop retry timing can differ. Checked arithmetic and length invariants add rejection paths. No observed failure installs a shard or damages the previous destination.

The fixed temporary filename, lack of directory fsync, source mutation/mmap assumptions, and rename semantics are inherited. The physical-length query is a snapshot, not protection against concurrent temporary-file mutation. The new accounting is not a concurrent-writer or source-snapshot design.

## Correctness coverage

The added unit tests cover short writes, Interrupted retry, WriteZero, partial write errors, explicit flush error propagation, overflow before sink access, alignment near u32/u64 boundaries, DBPF 31-bit stored-size and 32-bit output-address bounds, byte-for-byte emitter parity under short/interrupted writes, every failure byte boundary across three buffer sizes, mismatched index/payload/final positions, physical truncation/extra bytes using real files, and actual Rust BufWriter position-query buffer draining.

The integration tests invoke three concrete Rust file writers: recovered original, original with only the same physical-length check, and candidate. They cover all eight compact flag combinations; alternating sources; exact key/order/stored-size/uncompressed-size/compression/committed/payload preservation; raw, zlib-marker, RefPack-marker, deletion, and unknown opaque metadata; no entries; 1,000 zero-length entries; 1/2/3/4/15/16/17 byte payloads; 4 MiB buffer boundaries and payloads above 8 MiB. Missing/out-of-range sources, invalid size fields, temp creation failure, and rename failure preserve existing destinations.

Compression is not interpreted by the writer. The independent zlib fixture includes 500 genuine zlib streams checked with Python zlib before benchmarking. Its 500 RefPack-marked byte strings are intentionally opaque and are not valid-decoder parity evidence. Special-marker and arbitrary committed-field tests preserve values exactly. Real user CAS package payloads are not present in this bundle and were not executed in this qualification.

The output failure subprocesses use RLIMIT_FSIZE limits of 0, 50, and 4,096 bytes for each arm and ignore SIGXFSZ in that child so Rust receives a real File error. All nine keep the original synthetic destination byte-for-byte. For the cursor arm these failures occur during its final buffer drain. Unit sink failures and these EFBIG checks do not establish real fsync/close failures or power-loss durability. Ptrace/strace injection was attempted but is denied by the sandbox; no bypass was attempted.

## Benchmark method

`examples/qualify_writer.rs` executes the production candidate directly. Its comparison arms are extracted from the unchanged recovered writer, with only Rustfmt formatting. The `checked` arm adds only a metadata length comparison before the original sync_all. Exact module regeneration from `qualification/original_dbpf.rs` is verified by `verify_reconstruction.py`.

The Rust Instant interval includes the entire writer call: layout/index computation, output creation, individual index writes, source opens and mmap, payload copy, padding, buffer flush, physical check for the relevant arms, sync_all, close, and rename. Parsing the expected fixture, warming source pages, reading back output, comparing bytes, hashing output, process startup, and output deletion are outside the interval.

For each of ten synthetic shapes, all six arm-order permutations occur four times, randomly ordered using seed 2026101301. Workload order is separately shuffled within each of 24 blocks. Each arm is a fresh process pinned to CPU 0. Thus 24 paired triplets per shape produce 720 observations. The complete precomputed order is retained. No measurement was discarded. A quiet project-work window was used during the 20.8-second run. These fresh process executions still share a Linux host, page cache, and overlay filesystem; they are not statistically independent host/storage replicates. CPU affinity is not exclusive core ownership.

Environment, load snapshots, executable hash, and mount/CPU details are retained in `qualification/environment.json`. Inputs are warm, synthetic distributions rather than a measured player corpus. Container fsync is not representative of every Windows storage device. This isolates the preparation writer, not full first/dirty preparation, unchanged journal reuse, runtime decoding, game launch, or rendering.

## Actual Rust timing results

Per-arm medians in milliseconds. Deltas are the median of paired ratios, so they need not equal ratios of the displayed medians. Negative means faster.

| Synthetic shape | Original | Original + physical check | Cursor + check | Paired delta vs original | Slower pairs / 24 | Delta vs checked |
|---|---:|---:|---:|---:|---:|---:|
| 20,000 tiny | 18.013 | 18.021 | 2.175 | -87.80% | 0 | -87.95% |
| 2,200 mixed | 11.746 | 11.471 | 8.811 | -26.72% | 1 | -24.90% |
| 8 large | 22.967 | 23.266 | 22.852 | -0.51% | 12 | -0.93% |
| 12,000 zero-length | 3.038 | 3.032 | 0.787 | -74.11% | 0 | -74.17% |
| 8 buffer-boundary | 10.759 | 10.754 | 10.604 | -0.08% | 12 | -2.63% |
| 8,000 mixed-zero | 6.606 | 6.611 | 1.911 | -71.18% | 0 | -71.06% |
| 5,000 flags=4 | 4.552 | 4.580 | 0.579 | -87.38% | 0 | -87.98% |
| 5,000 flags=5 | 4.404 | 4.479 | 0.479 | -89.30% | 0 | -89.59% |
| Empty | 0.053 | 0.054 | 0.054 | -3.48% | 9 | -0.04% |
| 2,000 mixed opaque/zlib | 1.626 | 1.618 | 0.278 | -82.88% | 0 | -82.71% |

Uncertainty and retained regressions:

- Large: 12/24 pairs slower than original; paired range -10.95% to +24.05%; exploratory 95% bootstrap interval [-3.13%, +2.20%]. Against the same-check arm: 9/24 slower, interval [-4.12%, +0.63%]. This establishes neither gain nor non-regression.
- Buffer-boundary: 12/24 pairs slower than original; range -14.41% to +116.34%; interval [-5.04%, +3.89%]. Against same-check: 11/24 slower; range to +174.88%; interval [-7.77%, +3.42%]. The slow observation is retained unchanged. This is inconclusive, including for tail behavior.
- Mixed has one slower pair against either baseline. Empty-package ratios are noisy at approximately 54 microseconds and establish no practical gain.
- Intervals use 10,000 seeded resamples of the 24 paired ratios. They are exploratory, have no multiple-comparison correction, and do not establish a preregistered native noninferiority margin.
- The earlier C++ model's large/boundary concerns are not erased by this Rust run. The implementations, source behavior, allocation, and experimental setup differ. Neither set of synthetic measurements substitutes for native qualification.

No syscall-count or game-speed number is claimed from this run; ptrace was unavailable. The Rust buffer-drain unit test verifies the mechanism directly.

## Commands and reproduction

`logs/*.command`, `.log`, and `.exit` record actual cargo commands and results. Toolchain details are in `logs/toolchain.txt`. All cargo commands used explicit +1.85.0, locked dependencies, offline mode, and a separate target directory. No package/tool installation was needed for this task.

Executed checks include:

```sh
cargo +1.85.0 fmt --all -- --check
cargo +1.85.0 test --locked --offline --workspace --all-targets
cargo +1.85.0 clippy --locked --offline --workspace --all-targets -- -D warnings
cargo +1.85.0 build --locked --offline --release --workspace --examples
cargo +1.85.0 build --locked --offline --release --workspace
cargo +1.85.0 test --locked --offline --release --workspace --all-targets
python qualification/generate_fixtures.py
python qualification/verify_file_failures.py
python qualification/run_bench.py
python qualification/analyze.py
python qualification/verify_reconstruction.py
```

Run cargo from `source/` with CARGO_TARGET_DIR pointing to this bundle's `target/`. The qualification scripts resolve the bundle root automatically. `run_bench.py` refuses to overwrite an existing results.jsonl; move results to a new archive before deliberately rerunning. Timing should be rerun only after correctness and a quiet window. Fixture packages are generated locally, not included as 145+ MB of redundant artifacts. The small original `source/fixtures/synthetic.package` remains as repository test data.

The full source tree and its historical baseline SOURCE_MANIFEST.sha256 are retained. Use top-level VALIDATED_SOURCE_MANIFEST.sha256 for the delivered candidate. ARTIFACT_HASHES.json covers delivered artifacts except itself and the final ZIP. ARTIFACT_SHA256.txt gives the ZIP hash. No compiled executables, build targets, downloaded dependencies, Python bytecode, game binaries, or user game data are bundled.

## Required unrun gates

- Native Windows/MSVC compilation/execution, Windows-specific Rust tests, supported rename/NTFS/source identity semantics, PowerShell and C++ runtime gates.
- Real copied-corpus full first/dirty preparation on native Windows storage, both warm and controlled-cold observations, memory/allocation measurements, and appropriate large/boundary/tail non-regression qualification. Unchanged-reuse preparation skips this writer.
- Real fsync/close/directory durability failures, power-loss recovery, transient Drop-retry behavior, concurrent source/temp mutation, and an actual approximately 4 GiB output. Only arithmetic boundaries were tested at those sizes.
- Actual game loading, content/save/tool compatibility, FPS and frame-time low/tail measurements. No game/vendor executable was run or deployed.

Recommendation: retain this as a well-tested, narrowly scoped preparation candidate. Review and integrate separately, then require the native and end-to-end gates before production promotion or any no-loss/game-performance claim.


Independent rerun: all 81 workspace tests, formatting and warnings-denied Clippy passed again.
