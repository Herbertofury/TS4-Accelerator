> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

# Isolated hash-buffer allocation candidate

13 October 2026. Based on the frozen 101-test combined preparation v2 source. This candidate removes only the redundant outer `BufReader` from the content-hash path selected by a size hint above 4096 bytes. The small-hint branch and the 1 MiB hashing scratch remain unchanged. It is separate from v2; no integration, deployment, native Windows release, or game-loading claim is made.

## Result and decision

- 107 distinct tests pass in debug and again in release: 93 core, 11 CLI, 3 writer integration. The six new tests exercise exact read traces and adversarial readers. No failed or ignored tests.
- Formatting, warnings-denied Linux all-target Clippy, release all-target build, and limited Windows-cfg check/Clippy pass.
- 24 smoke, 288 timed and 72 allocation trials pass exact full-hash token comparison and before/after source-content fences. All 384 records and all 524 input-file hashes were independently checked. No trial was discarded or rejected; all raw records remain.
- In the allocation-only binary, each eligible operation removes exactly one allocation request of 1,048,576 bytes. Reallocation counts/bytes are unchanged. Ineligible small-hint controls show no allocation reduction. This is cumulative allocator-request volume, not measured peak live memory or RSS.
- Warm Linux timing is mixed. The 64 MiB shape is slower in 9 of 12 pairs, with median candidate/reference ratio 1.0311. Speed nonregression is unresolved. Treat this as an allocation-reduction candidate, not a general speedup.

## Exact eligibility and semantics

The change is reached only when a call performs a content hash, either forced or as a fallback, and its effective size hint is greater than 4096. A successful NTFS-USN identity query avoids this branch and is unaffected. Calls without an explicit hint still use the file metadata length as a hint. Hints select scratch capacity; they never limit the number of bytes read.

`hash_stream` is byte-identical to frozen v2. It still reads into its entire scratch slice, hashes every successful nonzero read, stops on the first `Ok(0)`, and propagates the original read error. In particular, `Interrupted` remains an error without an added retry. Growth visible before the first zero read is consumed even beyond the stale hint. Growth after a zero read is not promised. Neither version establishes an atomic snapshot or concurrent-writer freshness proof.

The justification is specific to the actual Rust 1.85.0 standard-library implementation. A newly created `BufReader` starts empty. Its `Read::read` forwards directly when it is empty and the destination is at least its capacity. Here both capacities are 1 MiB and every call passes the full scratch slice; the outer buffer stays unused even after short reads. Removing it preserves underlying read-call order, destination lengths, returned bytes and error propagation. This is read-path equivalence, not equivalence of allocation failures or allocator-observable side effects.

Official source references: [Rust 1.85.0 BufReader implementation](https://raw.githubusercontent.com/rust-lang/rust/1.85.0/library/std/src/io/buffered/bufreader.rs) and [Rust 1.85.0 Read contract](https://raw.githubusercontent.com/rust-lang/rust/1.85.0/library/std/src/io/mod.rs). No custom replacement buffering or metadata-only hashing is introduced.

## Six added regressions

1. Short reads of 1, 7 and 4095 bytes on a multi-MiB input preserve full 1 MiB requests and the exact digest.
2. Other, UnexpectedEof and PermissionDenied errors after partial progress preserve error kind and stopping position across small/large/extreme hints.
3. Immediate and mid-stream Interrupted propagate without retry in both branches.
4. Zero followed by a reader capable of returning more still terminates at that first zero.
5. Empty, 4 KiB, 1 MiB and multi-MiB boundaries with zero, stale, actual and maximum hints preserve exact read traces and complete hashes.
6. A real temporary file appended after the first read is hashed through the new end, beyond its original hint.

The legacy test helper uses Rust's actual BufReader with the unchanged hash loop. Whole-call qualification also compiles the exact frozen-v2 file_identity.rs alongside the candidate, avoiding separately rebuilt source arms sharing a Cargo artifact cache.

## Whole-hash measurement

Both implementations are selected in one optimized executable built in this candidate's isolated target directory. The call measured is the actual `strong_change_token_with_hint(path, true, hint)`, including file open, all reads, BLAKE3, scratch allocation/drop and token creation. Supplied hints avoid metadata queries in this benchmark. Output tokens are retained in a preallocated vector, so output-drop cost is outside the interval. No unchanged-file scan, parse-cache lookup, DBPF writer, preparation pipeline, or game launch is measured.

Expected tokens are independently computed from one-shot BLAKE3 before the interval. Every produced token is checked afterward. Input content is re-read and checked afterward as well, and all fixture SHA-256 manifests agree across phases. These fences cannot prove an atomic read during concurrent mutation; fixtures are controlled and unmodified here.

Files are fully read before each interval: this is warm synthetic page-cache evidence. Cold-cache/disk measurements were not run. Twelve rounds per shape use adjacent paired variants with balanced alternating order and seeded shuffled shape order. Child processes are pinned to CPU 0 in the allowed 0–8 affinity set, without exclusive host access. Other project compiler/benchmark workers were idle during measurement. Load and binary hashes are retained. All timing samples, including tails, are reported without exclusions.

Allocation counting uses a separate executable with a counting System allocator enabled only during the call loop; timing uses no counting allocator. Each shape/variant was checked in three allocation rounds and every count agreed. Requested allocation bytes do not measure resident memory, committed pages, memory-bandwidth savings or allocator internals.

### Timing and allocation summary

Ratios below are medians of the 12 paired candidate/reference ratios, not ratios of separately aggregated medians. Times are median milliseconds per entire shape invocation. A ratio above 1 means slower candidate. Full min/max, every sample, order splits, allocation totals and paired deltas are in qualification/results.json, paired-analysis.json and results.csv.

| Shape | Calls | Reference ms | Candidate ms | Paired ratio | Slower / 12 | Median interval* | Allocation bytes removed |
|---|---:|---:|---:|---:|---:|---|---:|
| below4k | 1000 | 5.968 | 6.004 | 1.0373 | 8 | 0.974–1.092 | 0 |
| at4k | 1000 | 3.939 | 3.911 | 1.0240 | 7 | 0.971–1.063 | 0 |
| above4k | 1000 | 18.781 | 18.237 | 0.9807 | 3 | 0.930–1.002 | 1,048,576,000 |
| many_small | 1032 | 3.388 | 3.424 | 0.9797 | 5 | 0.820–1.132 | 0 |
| many_mid | 1024 | 23.515 | 23.087 | 0.9711 | 3 | 0.949–1.016 | 1,073,741,824 |
| below1m | 32 | 7.683 | 7.566 | 0.9819 | 3 | 0.919–1.050 | 33,554,432 |
| at1m | 32 | 7.560 | 7.487 | 0.9908 | 5 | 0.959–1.029 | 33,554,432 |
| above1m | 32 | 7.486 | 7.437 | 0.9758 | 4 | 0.952–1.023 | 33,554,432 |
| large16m | 4 | 15.736 | 15.302 | 0.9662 | 4 | 0.909–1.030 | 4,194,304 |
| large64m | 1 | 18.957 | 19.331 | 1.0311 | 9 | 0.981–1.071 | 1,048,576 |
| small_hint_grown | 16 | 7.736 | 7.740 | 1.0014 | 6 | 0.964–1.049 | 0 |
| large_hint_tiny | 1000 | 15.623 | 15.935 | 0.9962 | 5 | 0.986–1.092 | 1,048,576,000 |

*The interval is the third through tenth ordered paired ratios. For 12 independent, identically distributed continuous paired ratios, its exact median coverage is 96.142578125%: `1 - 2*(1+12+66)/4096`. Shared-host temporal correlation may violate those assumptions; intervals are exploratory, not a prespecified noninferiority acceptance test. No multiple-comparison conclusion is made. Every shape's interval includes 1.

Shapes: below/at/above4k contain one 4095/4096/4097-byte file; many_small contains 258 files repeating 26, 512 and 4096 bytes; many_mid contains 256 files repeating 4097, 8192, 16384 and 65536 bytes. Below/at/above1m contain one 1 MiB minus one/exact/plus one-byte file. Large16m is four calls to one 16 MiB file; large64m is one call to one 64 MiB file. Small_hint_grown is a 1 MiB+1 file with hint 4096; large_hint_tiny is a 26-byte file with hint u64::MAX. Their complete specs and iteration counts are retained.

The unchanged below4k and at4k controls have paired medians 1.0373 and 1.0240. This demonstrates variability in this environment but does not establish that the 64 MiB regression signal is noise. The 64 MiB paired ratio range is 0.7472–1.1683; its paired delta median is +0.617 ms, range −6.323 to +3.195 ms. Reference/candidate individual maxima are 25.016/22.178 ms. Candidate was slower in 4/6 direct-first pairs and 5/6 reference-first pairs; order-group median ratios are 1.0184 and 1.0474. More controlled, longer-duration real-workload qualification would be needed before accepting speed nonregression.

### Code-generation cross-check

Saved symbol/GOT/disassembly evidence concerns the actual uninstrumented timing binary with SHA-256 `b40dd09f7f1ed6c9ae003eddb63fa27ce034bd1927226e7dc9ccc0ff6fbcb886`. The reference's eligible branch retains a 1 MiB call to `__rust_alloc` followed by a separate 1 MiB `__rust_alloc_zeroed` call. The candidate retains one capacity-selected `__rust_alloc_zeroed` call. Thus the removed allocation was not simply optimized out of this timing build.

Reference/candidate whole-function symbol sizes are 1963/976 bytes; branch structure and code layout differ. These observations do not attribute the measured regression to any particular phase. Allocation/free, open/close, reads and BLAKE3 were not timed separately; no causal explanation for the mixed timings has been established.

## Correctness/build gates and limitations

All commands use official Rust/Cargo 1.85.0, the unchanged lockfile, offline cached dependencies and an isolated target. Logs and zero exit statuses are included. The frozen v2 baseline had 101 passing debug/release tests; the parent also independently reran its 101 debug tests before this task. This candidate adds six tests, for 107 distinct tests in each profile. No newly failed baseline or candidate gate was observed. Repeated profiles and benchmark cases are not counted as new unit tests.

The limited Windows-cfg check uses `--target x86_64-pc-windows-msvc --features blake3/pure` plus `LIBSQLITE3_SYS_USE_PKG_CONFIG=1`. BLAKE3's native assembly is disabled; SQLite uses pregenerated Rust bindings/external link metadata without supplying or linking a Windows native library. It does not validate default-feature Windows native compilation/linking, the Windows SDK, ABI behavior or runtime. Windows native tests executed: zero. No SDK or new dependency install was required for this task.

Inherited v2 limitations remain: original journal refresh can warn and continue after errors/no certificate; final-fence acquisition can remain optional. No final portable inventory/config proof, immutable source acquisition, open-writer protection or ABA solution has been added. Cache repair fencing is non-atomic and not rechecked at commit; writer parity does not qualify Windows durability/rename behavior. Mixed owned-cache, partial refresh remediation, physical staging and decoder experiments are not integrated.

Unrun here: native Windows default-feature compile/link/runtime; Windows/NTFS behavior; C++ and PowerShell gates; real copied-mod-corpus preparation; cold-cache measurements; peak memory/RSS; complete preparation timing; game loading, FPS, frame-time or save/content/runtime parity. A reduction in allocator-request volume does not fill any of those gaps.

## Independent review and evidence integrity

A separate read-only review found no blocking semantic or measurement defect. It checked the actual diff, unchanged loop, byte-exact reference source, six tests, separated instrumentation, all 384 raw records against the frozen plan, 524-file manifest equality and recomputed timing/allocation summaries. A nonblocking robustness observation was addressed: the summarizer now verifies complete plan coverage, success/mode flags, stdout/result consistency, environment counts and source manifests rather than relying solely on the runner. The originally executed runner is retained as qualification/run_benchmarks_executed.py. No measurements or compiled Rust source changed for that hardening; all summaries were recomputed from unchanged raw records.

The sole changed existing source file is file_identity.rs; five new files contain six tests and the two qualification examples/support. The 108-file candidate source manifest and clean patch reconstruction are verified against all files. Frozen v2's complete source manifest and archive remain unchanged. Cargo.toml and Cargo.lock are unchanged. The historical source/SOURCE_MANIFEST.sha256 is retained as recovered-input history; use top-level VALIDATED_SOURCE_MANIFEST.sha256 for this delivered candidate.

## Reproduce

From a fresh extracted artifact root (substitute an available official toolchain/cache location):

```sh
export CARGO_HOME=/workspace/shared/ts4-toolchains/cargo
export RUSTUP_HOME=/workspace/shared/ts4-toolchains/rustup
export PATH="$CARGO_HOME/bin:$PATH"
export CARGO_TARGET_DIR="$PWD/target"
cd source
cargo +1.85.0 fmt --all -- --check
cargo +1.85.0 test --locked --offline --workspace --all-targets
cargo +1.85.0 clippy --locked --offline --workspace --all-targets -- -D warnings
cargo +1.85.0 build --locked --offline --release --workspace --all-targets
cargo +1.85.0 test --locked --offline --release --workspace --all-targets
LIBSQLITE3_SYS_USE_PKG_CONFIG=1 cargo +1.85.0 check --locked --offline \
  --workspace --all-targets --target x86_64-pc-windows-msvc --features blake3/pure
LIBSQLITE3_SYS_USE_PKG_CONFIG=1 cargo +1.85.0 clippy --locked --offline \
  --workspace --all-targets --target x86_64-pc-windows-msvc --features blake3/pure -- -D warnings
cd ..
```

For a new benchmark run, create a fresh sibling qualification directory to retain all delivered results and generate new absolute input paths. The runner uses the root's target/release/examples binaries. Keep compilers and other measurements idle and allow enough disk for the generated synthetic corpus (roughly 92 MiB):

```sh
mkdir qualification-rerun
cp qualification/run_benchmarks.py qualification/analyze_paired.py qualification-rerun/
python qualification-rerun/run_benchmarks.py prepare
python qualification-rerun/run_benchmarks.py smoke
python qualification-rerun/run_benchmarks.py timing
python qualification-rerun/run_benchmarks.py allocations
python qualification-rerun/run_benchmarks.py summarize
python qualification-rerun/analyze_paired.py
```

The executed commands here used CARGO_TARGET_DIR=/workspace/shared/ts4-hash-buffer-candidate/target and the same flags above. The focused regression command was `cargo +1.85.0 test --locked --offline -p ts4accel-core file_identity::hash_buffer_tests`.

Apply hash-buffer.patch only to a fresh copy of frozen v2 source with `git apply --check --whitespace=error` then `git apply --whitespace=error`. Do not apply it to recovered original or silently combine other candidates. SOURCE_VALIDATION.json records exact patch/reconstruction commands and hashes. Packaging excludes compiled binaries, target directories, downloaded dependencies, Python bytecode/caches and the generated benchmark corpus, while retaining its generator, specs, plans, full trial records and hashes. Original repository synthetic fixtures remain.
