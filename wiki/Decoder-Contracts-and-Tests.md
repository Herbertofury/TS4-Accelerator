> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

# TS4's identified zlib boundary: candidate contracts and differential tests

13 October 2026. Follow-up to `ts4-native-loading-boundaries.md`. Research and specification only: no library was installed, compiled or executed, no vendor binary was run, and no game hook was changed.

## Decision

For a future transparent native replacement, qualify a privately namespaced **zlib-ng 2.3.3** adapter first, then **zlib-rs/libz-rs-sys 0.6.8**. Both can express the observed one-call stream and allocator contract. **libdeflate 1.26** is especially worth testing for owned, validated whole-buffer workloads, but its known malformed-Huffman acceptance differences prevent assuming it is a transparent substitute.

This is a ranking by contract and integration risk. There is no TS4 speed ranking or evidence that decompression is load-critical. Reusing decoder contexts may save allocations, but must be measured and qualified separately from the decoder algorithm.

Pinned versions were checked against official release/source pages: [zlib-ng 2.3.3](https://github.com/zlib-ng/zlib-ng/releases/tag/2.3.3), [libdeflate 1.26](https://github.com/ebiggers/libdeflate/releases/tag/v1.26), [zlib-rs 0.6.8](https://github.com/trifectatechfoundation/zlib-rs/releases/tag/v0.6.8). Record full commits, build flags and artifact hashes when implementing. A repository's moving main branch is not a reproducible build pin.

## 1. The actual boundary to reproduce

In the supplied Simulation_x64.dll, SHA-256 `dd3dc6a36b026fe5b162502646ff0f7c4fe7b8d8074bc867e33bdf9bb3bd1f80`, wrapper RVA `0x8c0fd0` constructs an `0x58`-byte stream, installs host allocation/free callbacks with the codec object as opaque context, initializes with windowBits=15, then calls inflate once with numeric mode 4. It accepts only result 1, returns actual output length, maps other decoder results to signed `-1`, and cleans up. Source and capacity fields are 32-bit. A null destination immediately fails. No separate consume-all or exact-output-capacity check is visible.

The constants correspond to Z_FINISH and Z_STREAM_END in the [zlib 1.2.7 interface](https://raw.githubusercontent.com/madler/zlib/v1.2.7/zlib.h). Its single-shot contract permits output below capacity and dictionary demand is a distinct return code. This supports the interpretation; it does not prove the shipped vendor implementation is identical to upstream.

The game registration, native Resource lifetime, selected call threads, malformed-input expectations and allocation ownership remain runtime gates. None of the following authorizes calling private engine addresses.

## 2. Ranked candidates

### 1. zlib-ng: closest practical stream adapter

Use a private prefixed compat build, or create a separate native zng_stream behind a narrow adapter. Compat uses conventional zlib field widths; native totals use size_t. On ordinary Windows x64 packing, their inferred sizes are respectively `0x58` and `0x68`. Never reinterpret the game's stream as the native layout; verify sizeof, alignment and field offsets in the actual build. [Compat header](https://github.com/zlib-ng/zlib-ng/blob/2.3.3/zlib.h.in), [native header](https://github.com/zlib-ng/zlib-ng/blob/2.3.3/zlib-ng.h.in).

The source's DONE state succeeds without requiring all input consumed. A single Z_FINISH call may return fewer bytes than capacity; insufficient capacity, truncation, dictionary demand and corrupt/checksum-failing streams do not satisfy the host's result==1 condition. Preserve that collapsed result policy. Importantly, initialization allocates a combined window/state/metadata buffer through zalloc(opaque,1,size); cleanup returns it through the paired callback. Thus Z_FINISH does not avoid up-front window allocation in 2.3.3, despite inherited documentation about deferred windows. This can matter for tiny resources. [Inflate implementation](https://github.com/zlib-ng/zlib-ng/blob/2.3.3/inflate.c).

Fast copies can change slack after logical output while staying inside capacity. Strict advertised-window distance enforcement is optional; it is different from rejecting references before available history. Do not enable permissive recovery or disable checksums to manufacture a gain. Original build strictness is unknown. [Fast path](https://github.com/zlib-ng/zlib-ng/blob/2.3.3/inffast_tpl.h), [build options](https://github.com/zlib-ng/zlib-ng/blob/2.3.3/CMakeLists.txt).

For distribution, retain runtime CPU detection and a baseline x64 build; avoid machine-native global ISA flags. Dispatch has baseline paths and CPU/OS checks before advanced AVX paths. Keep exports private to prevent unrelated zlib users from being affected. License notices must be retained and altered sources marked. [Dispatch](https://github.com/zlib-ng/zlib-ng/blob/2.3.3/functable.c), [CPU/OS detection](https://github.com/zlib-ng/zlib-ng/blob/2.3.3/arch/x86/x86_features.c), [license](https://github.com/zlib-ng/zlib-ng/blob/2.3.3/LICENSE.md).

### 2. zlib-rs: viable Rust stream implementation, not an automatic safety/performance win

Use libz-rs-sys's C stream entrypoints for the closest experiment. Its public API supports explicit zalloc/zfree/opaque and stream init/inflate/end; its pointer safety requirements still apply. Check the chosen Windows C ABI and isolate/prefix symbols. Do not substitute a high-level convenience call solely because it is written in Rust. [C API implementation](https://github.com/trifectatechfoundation/zlib-rs/blob/main/libz-rs-sys/src/lib.rs).

The pinned 0.6.8 core returns StreamEnd at completion, NeedDict when required, and changes unfinished Z_FINISH processing to BufError. It retains explicit supplied allocator callbacks and opaque context, allocating combined state/window storage up front with internal alignment. Its high-level uncompress helper instead loops with NoFlush and remaps errors; that is an additional adaptation to test. The core also has a disabled strict-advertised-window check and contains unsafe optimized paths. These facts support feasibility, not blanket memory safety or identical malformed-input behavior. [Pinned inflate source](https://raw.githubusercontent.com/trifectatechfoundation/zlib-rs/v0.6.8/zlib-rs/src/inflate.rs).

Runtime x86 feature detection is available with std; forcing target features can turn them into baseline requirements. The workspace declares Rust 1.75 and Zlib licensing; newer optional ISA features have higher toolchain requirements. Review the selected feature set and keep internal checksum-disabling fuzz options out of release builds. [CPU selection](https://raw.githubusercontent.com/trifectatechfoundation/zlib-rs/v0.6.8/zlib-rs/src/cpu_features.rs), [workspace](https://raw.githubusercontent.com/trifectatechfoundation/zlib-rs/v0.6.8/Cargo.toml), [crate features](https://raw.githubusercontent.com/trifectatechfoundation/zlib-rs/v0.6.8/zlib-rs/Cargo.toml).

Current CI includes Windows GNU coverage and custom symbol-prefix checks; that does not certify the proposed MSVC-target artifact or game integration. [CI configuration](https://github.com/trifectatechfoundation/zlib-rs/blob/main/.github/workflows/checks.yaml). Retain the applicable [license notice](https://github.com/trifectatechfoundation/zlib-rs/blob/main/LICENSE).

### 3. libdeflate: strongest API simplification, narrower equivalence claim

The matching operation is libdeflate_zlib_decompress_ex with a **nonnull actual_out pointer**. On success return actual_out; otherwise return -1. Do not require actual_out==capacity or actual_in==input length. The API stops after the first stream, leaving trailing junk or another stream unused; passing NULL for actual_out would wrongly introduce an exact-size requirement. Failure output is unspecified. A decompressor is sequentially reusable but cannot be used concurrently by multiple calls. [Pinned public contract](https://raw.githubusercontent.com/ebiggers/libdeflate/v1.26/libdeflate.h).

The zlib layer validates header constraints and Adler-32 and rejects FDICT. That rejection is compatible with the visible host wrapper's coarse failure policy, provided the actual caller contract agrees. Reported output length must not be treated as success before the final checksum succeeds. [Wrapper decoder](https://raw.githubusercontent.com/ebiggers/libdeflate/v1.26/lib/zlib_decompress.c).

Two integration limits are material. Per-instance malloc/free callbacks lack opaque context, so the host callback pair cannot simply be cast. Also, the decoder intentionally accepts some degenerate Huffman inputs that zlib rejects. Candidate-only acceptance is a parity failure; falling back only on candidate errors cannot catch it. [Decoder implementation](https://raw.githubusercontent.com/ebiggers/libdeflate/v1.26/lib/deflate_decompress.c).

Optimized output copies can modify unused destination slack within capacity. Check external bounds, not an assumed untouched tail. Unsupported input/output overlap needs an admission rule, not an optimistic in-place call. [Decode core](https://raw.githubusercontent.com/ebiggers/libdeflate/v1.26/lib/decompress_template.h).

Use a baseline x64 build with runtime selection, without globally requiring BMI2/AVX2. Current build requirements include C11 and MSVC VS2019 16.8 or later. MIT distribution requires its notice. [Build documentation](https://raw.githubusercontent.com/ebiggers/libdeflate/v1.26/README.md), [feature selection](https://raw.githubusercontent.com/ebiggers/libdeflate/v1.26/lib/x86/cpu_features.h), [license](https://raw.githubusercontent.com/ebiggers/libdeflate/v1.26/COPYING).

A defensible early use is an owned offline decoder or independently validated corpus path. Restricting a live optimized path to known buffers requires a reliable identity/invalidation gate whose cost is included. No such gate exists in the current investigation.

## 3. Concrete differential-test specification

`ts4-decoder-contract-spec/differential-tests.json` contains 24 test families, exact record fields, candidate pins and gates. `huffman-divergence-recipes.md` supplies three exact source-motivated construction recipes and an advertised-window control/mutation pair. Every family is marked **not_run**. The accompanying generator only creates/validates the specification; it is not a decoder harness.

### Oracle ladder

1. Reconstruct the observed one-call wrapper around an isolated upstream zlib 1.2.7 test build, recording compiler, layout and strictness. Use it only as a behavioral proxy in a guarded offline harness; do not distribute that legacy build as the replacement.
2. Compare an independent current reference to separate legacy quirks from format validity.
3. Only with separately authorized runtime work, qualify the actual loaded vendor boundary, its callers and lifetime. A proxy match cannot satisfy this final gate.

### Required cases

- Valid empty/small buffers; stored, fixed and dynamic blocks; repeated bytes and deterministic random payloads; long-distance and overlapping LZ copies; boundaries around 16/32/256/258/260 bytes and 32/64 KiB.
- Capacity 0, N-1, N, N+1 and generous spare capacity. Use a nonnull output address for the zero-capacity case; separately check the wrapper's null-destination rejection. Never add automatic growth/retry to the one-call contract.
- Trailing junk and concatenated zlib streams, including a broken second stream. Expected success returns only the first stream's output when the oracle does.
- Raw/gzip framing, bad CMF/FLG/FCHECK, wrong Adler-32, FDICT, every proper prefix of small streams and focused truncations of large streams.
- Degenerate and malformed Huffman/distance cases, including missing EOB, invalid code repeats, exhausted history and a smaller advertised window. For libdeflate specifically, test a single-symbol EOB tree encoded through its unused branch, a single distance symbol's unused branch, and an empty distance tree nevertheless used by a match. Those are source-motivated divergence fixtures, not yet generated or validated.
- Independent input/output alignment offsets 0..63 and guard pages at actual bounds. Compare `[0,actual_out)` on success; log slack changes without assuming that spare capacity is untouched. On failure, compare acceptance and memory safety, and do not consume partial output.
- Allocation-failure injection at every allocation index, correct opaque-owner/free pairing, failure cleanup, sequential valid-invalid-valid reuse, distinct-context concurrency and teardown/reentrancy tests.
- Integer-width and range-arithmetic tests. Values above UINT32_MAX belong in admission/arithmetic tests unless real backing ranges exist; never pass a fake huge length to a decoder. Input/output overlap is an admission test until its support is proved.

### Pass/fail and fallback

For admitted valid buffers: success/failure, returned length and successful bytes must match; no outside-range access, leaked allocations, races or mismatched owners are allowed. Candidate-only success on oracle-rejected input fails strict substitution qualification. Logical-output equality and an intact outer guard are not sufficient for universal transparent replacement. Prove that callers do not observe or consume inside-capacity slack and partial failure writes, or reproduce the host side effects; otherwise retain the original path. This caller proof has not been performed.

Keep original inputs intact for fallback. A fallback after a failed candidate must not consume its partial output. Conversely, fallback-on-error cannot repair broader malformed-input acceptance. Any corpus/identity gate must precede admission and remain correct across hotload, pack or file changes.

## 4. Ownership and performance gates

Begin with per-call lifecycle and an owned, correctly typed stream/context. Do not change codec state, global allocators, thread-local contexts or host pointer lifetimes until those contracts are known. A global allocator swap is particularly unsuitable for libdeflate; callback casts cannot synthesize the missing opaque argument.

Record whole-operation time, including allocation, initialization, checksums, decode, cleanup, adapter conversion and fallback. Report size/type/ratio buckets, cold and warm contexts, allocation bytes, peak memory, p50/p95/p99 and worst case. Compare single-threaded implementations first; adding workers changes a separate scheduling contract.

Context pooling is a separate candidate: distinguish algorithm gains from reuse gains, keep each mutable context exclusive, preserve its allocator owner until teardown and bound retained memory. For a native game adapter, identify selected codec coverage and thread affinity before measuring in-process impact. End-to-end load timing is needed before a local decoder improvement can be called game acceleration.

No production change or performance acceptance is justified until the semantic, memory, runtime and end-to-end gates all pass.
