> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

# TS4 Accelerator: current loading, I/O and decompression options

Research date: 12 October 2026. Read-only primary-source research and inspection of the recovered source checkpoint. No software installed, game launched, Windows benchmark run, runtime hook qualified, or production setting changed. These are ranked engineering experiments, not measured TS4 speedups.

## Bottom line

The best immediate priorities remain qualification of the existing Accelerator-owned preparation candidates, followed by a controlled comparison of bounded overlapped reading with the current mapped/index-prewarm path. The earlier writer experiment already found both small-resource gains and large/boundary concerns. DirectStorage is a useful later comparator, but cannot make an unchanged closed engine request assets differently by itself.

A genuine 2026 development is DirectStorage 1.4's Zstd support. The latest preview verified in the actual Microsoft NuGet package history is **1.4.0-preview2-2606.904**, dated **16 June 2026**; **1.3.0 remains the latest stable package shown**. Microsoft's SDK landing page still lists preview1, so it is insufficient for identifying the newest package. [NuGet version history](https://www.nuget.org/packages/Microsoft.Direct3D.DirectStorage), [Microsoft SDK landing page](https://devblogs.microsoft.com/directx/directstorage-api-downloads/).

**Important correction to a possible overreading of the earlier sweep:** native D3D11 does not prohibit DirectStorage system-memory I/O. A queue can have no D3D12 device when its destination is system memory. That creates a possible companion-side use, or a future carefully qualified CPU-buffer loader integration. It does not give the current DBPF redirection path GPU decompression. [Microsoft queue contract](https://github.com/MicrosoftDocs/win32/blob/docs/desktop-src/dstorage/dstorage/ns-dstorage-dstorage_queue_desc.md).

## Source baseline and what is already present

Inspected `crates/ts4accel-core/src/prewarm.rs`, `dbpf.rs`, and Cargo dependencies under the recovered `source/source` checkpoint. Compared both earlier GitHub loading and graphics sweeps before selecting findings.

- Index prewarm already enumerates packages in parallel using Rayon, validates each header/index, maps the Windows index range, calls PrefetchVirtualMemory, touches pages, and has a bounded-read fallback. This is existing functionality, not a newly discovered technique.
- Physical-shadow construction copies opaque stored payloads and preserves compression metadata. It already uses a 4 MiB BufWriter and maps source packages. No decoder dependency appears in the core manifest.
- Current payload layout calculation and repeated position checks are in `dbpf.rs:472–597`. Existing integrity checks and final flush, sync and publication must survive any optimization.
- No TS4-owned decompression, resource-init, dependency-discovery or GPU-upload boundary is qualified in this checkpoint.

## Ranked applicability

### EXISTING PRIORITY. Qualify the already-studied logical-cursor writer

**Reconfirmed existing finding, not new:** `write_front_indexed_shard` calls `writer.stream_position()` before resources and twice after each payload (`dbpf.rs:555`, `584`, `585`; line numbers refer to the inspected checkpoint). Rust's documented Seek default uses a current-position seek; the inspected BufWriter implementation flushes its internal buffer when seeking and has no special stream-position implementation. Consequently, these checks can flush each resource/padding and defeat cross-resource write batching despite the 4 MiB capacity. [Seek implementation](https://doc.rust-lang.org/src/core/io/seek.rs.html#145-147), [BufWriter implementation](https://doc.rust-lang.org/src/alloc/io/buffered/bufwriter.rs.html#699-707).

**Prior evidence must carry forward:** the existing portable C++/POSIX writer study produced 324 byte-equal controlled outputs and 10 fault/short-write cases. Tiny/mixed workloads improved, but large and buffer-boundary cases did not establish non-regression; the same-fstat large-payload comparison had a concerning slowdown signal. That model is not a Rust, Windows or TS4 result. Rust compilation was not run because the toolchain was absent. The earlier study already checked the declared Rust 1.85 behavior as well. Do not rerun or count this experiment as new. A future actual Rust counting-sink/integration test must preserve expected offsets, measured logical byte counts, checked arithmetic, alignment, final flush/sync, publication and failure behavior. A buffer drain is not a durable fsync.

**Boundary/cost:** entirely owned writer code; low-to-medium qualification cost. It affects rebuild/preparation, not unchanged launches that skip the writer. This is existing roadmap method 1. Current online Rust docs identify 1.99.0; pin the actual project compiler when testing. Retain the prior large/boundary regression gates rather than promoting from operation counts.

### NOW 1. Bounded, dependency-aware I/O scheduling in the companion

Windows overlapped ReadFile plus thread-pool I/O or IOCP is a practical comparison against synchronous Rayon workers. Header reads from independent packages can overlap; validated index reads follow their corresponding headers. Preserve deterministic index/resolution order separately from completion order.

Microsoft recommends simpler thread-pool I/O for moderate concurrency and raw IOCP where custom concurrency/thread management is needed. IOCP is a completion mechanism, not a guarantee that requests complete in submission order. [IOCP guidance](https://learn.microsoft.com/en-us/windows/win32/fileio/i-o-completion-ports).

**Qualification details:** stable unique OVERLAPPED structures and buffers until completion; correct immediate-success, pending, EOF, partial-read and cancellation handling. Excess outstanding reads can fail because of buffer, memory or page-lock quotas. Cancellation must still drain completions before storage is recycled. [ReadFile contract](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-readfile).

**Experiment:** sweep queue depth and in-flight bytes independently on the eventual Windows machine, stratified by device and package-size distribution. Record CPU time, completion tails, bytes actually read, open handles and peak private memory. A temporary queue budget may delay requests, never drop packages or impose a content cap. Keep the synchronous fallback. Medium implementation cost; value depends on whether current workers are I/O-bound rather than parsing-bound.

### NOW 2. Refine existing prewarm using evidence, not more indiscriminate reads

PrefetchVirtualMemory is a hint, may fail under memory pressure, and may itself cause pressure when ranges are too large. Its prefetched pages enter physical cache before process working-set access. [Microsoft API contract](https://learn.microsoft.com/en-us/windows/win32/api/memoryapi/nf-memoryapi-prefetchvirtualmemory).

**Inference for this code:** touching each index page establishes that a read occurred; it does not guarantee the page remains resident until TS4 consumes it. Extend the existing implementation only after measuring the delay between prewarm and use, hard faults, and interference with the game. Phase-local payload-range prewarm should use actual offset traces and file-generation identity. Incorrect predictions can waste bandwidth and evict useful content while preserving bytes, so fidelity alone is not enough.

Cache hints need restraint. SequentialScan can help sequential buffered reads, while RandomAccess disables OS prefetch and is not a general speed switch. Current Microsoft troubleshooting guidance cautions against indiscriminate RandomAccess use. [CreateFile caching flags](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/ns-fileapi-createfile2_extended_parameters), [cache-pressure guidance](https://learn.microsoft.com/en-us/windows-server/administration/performance-tuning/subsystem/cache-memory-management/troubleshoot).

The often-cited description of exactly doubled read-ahead and eviction behind the pointer explicitly describes Windows 7 heuristics, not a 2026 contract. Its distinction that ordinary cache-manager flags do not tune mapped-file access is useful. Do not apply historical multipliers as current measurements. [Microsoft explanation, 20 January 2012](https://devblogs.microsoft.com/oldnewthing/20120120-00/?p=8493).

**Cost:** low-to-medium tuning cost, potentially substantial extra reads/RAM. Retain the current bounded index-only default until controlled results justify a change.

### LATER 1. Windows I/O rings as an optional read backend

I/O rings provide asynchronous offset-based file reads and batched submission, with runtime capability/op checks. The read API requires Windows build 22000 or later; it is a Windows 11-era mechanism, not a 2026 invention. A full submission queue is backpressure requiring submission and completion processing, not permission to drop work. [BuildIoRingReadFile](https://learn.microsoft.com/en-us/windows/win32/api/ioringapi/nf-ioringapi-buildioringreadfile), [capability query](https://learn.microsoft.com/en-us/windows/win32/api/ioringapi/nf-ioringapi-queryioringcapabilities), [submission](https://learn.microsoft.com/en-us/windows/win32/api/ioringapi/nf-ioringapi-submitioring).

**Boundary/cost:** companion-owned buffers, handles and reads; medium/high Windows-specific lifetime and fallback complexity. Compare against overlapped I/O using identical access schedules, not against an intentionally weak single-read baseline. Prefer the simpler backend unless rings measurably reduce overhead. No game-runtime win follows solely from a faster companion microbenchmark.

### LATER 2. DirectStorage CPU-memory I/O, without a codec change

A first DirectStorage experiment should read unchanged payload bytes into owned CPU buffers with compression disabled. That tests queue submission/CPU overhead separately from decoder and asset-format changes. It can apply to companion processing; an in-process TS4 application still needs a verified consuming boundary.

Microsoft's current developer guidance says memory destinations always use CPU decompression. It recommends request batching and warns that dependency-chain loading is a poor fit; queues can block when full, and staging size can limit throughput or consume rendering memory. Compressed requests must each contain a complete independently decodable unit. These constraints matter more than the name of the API. [Developer guidance](https://github.com/microsoft/DirectStorage/blob/main/Docs/DeveloperGuidance.md).

DirectStorage 1.3 introduced EnqueueRequests on 1 July 2025, permitting a batch with an optional D3D12 synchronization fence. Its main GPU orchestration examples do not map directly to native D3D11 TS4. [1.3 announcement](https://devblogs.microsoft.com/directx/directstorage-1-3-is-now-available/), [API contract](https://learn.microsoft.com/en-us/windows/win32/dstorage/dstorage/nf-dstorage-idstoragequeue3-enqueurequests).

**Costs:** additional native runtime/deployment and license review, staging/copies, queues, errors, and device-specific benchmarking. DirectStorage's default noncached I/O must compete with Windows' warm file cache. Buffered mode was added in 1.2 for appropriate HDD workloads and is incompatible with BypassIO; it is not an automatic SSD improvement. [1.2 announcement](https://devblogs.microsoft.com/directx/directstorage-1-2-available-now/).

**Important interaction:** BypassIO is per handle. Cached or mapped use of the same file can suspend it until data sections/cache maps are torn down. Thus mapped prewarm plus noncached DirectStorage is not automatically additive. The documented fast path is Windows client/NVMe/NTFS/noncached reads; filter/storage support can vary. Query the actual path without disabling security or storage filters. [BypassIO architecture, updated 7 November 2025](https://learn.microsoft.com/en-us/windows-hardware/drivers/ifs/bypassio).

### LATER 3. Faster same-format decode at a qualified boundary

libdeflate remains a sensible whole-buffer **zlib/DEFLATE** comparator. Upstream currently lists **v1.26** (tag commit `92e6a0d`); the reviewed newest notes chiefly cover compiler/build support, platform optimizations and Windows binary packaging, not a new universal x86 decoding leap. MIT. [Upstream releases](https://github.com/ebiggers/libdeflate/releases), [v1.26 notes](https://github.com/ebiggers/libdeflate/blob/v1.26/NEWS.md), [API](https://raw.githubusercontent.com/ebiggers/libdeflate/v1.26/libdeflate.h).

**Boundary:** a decoder test/extraction tool can use it now; current raw-copy shadows cannot benefit from faster decoding they never perform. Runtime replacement needs verified ABI, exact input/output lengths, checksum/error semantics, ownership and caller-thread expectations. RefPack and DBPF internal/streaming markers need separate handling. Replacing a game's arbitrary DLL or guessing a zlib signature is not an integration plan.

**Scheduling:** decode independent resources on bounded workers only after dependencies and publication order are known. Count output-plus-input-plus-scratch memory, not merely compressed bytes. Never publish a partly decoded buffer. Codec state must not be concurrently reused unless its own API explicitly supports it. A faster inner loop can lose overall through allocation, FFI, copying or contention.

DirectStorage also exposes custom-decompression request queues, but the application must service every dequeued request and report completion. That is an owned job-system integration, not automatic support for TS4 compression. [Microsoft custom queue contract](https://learn.microsoft.com/en-us/windows/win32/dstorage/dstorage/nf-dstorage-idstoragecustomdecompressionqueue1-getrequests1).

### LATER 4. Opt-in predecoded, uncompressed generated shadows

This is a distinct hypothesis worth testing when CPU decoding is a measured bottleneck: decode selected, format-qualified resources once during preparation and store their exact decoded bytes using an engine-supported uncompressed DBPF representation. It might remove some runtime decompression **without an engine hook**.

The recovered parser recognizes uncompressed entries and enforces equal stored/uncompressed lengths. LlamaLogic independently distinguishes uncompressed, internal/streaming and zlib resource methods. Neither is proof that changing every TS4 resource's representation is safe in the current game. [Independent DBPF implementation](https://raw.githubusercontent.com/Llama-Logic/LlamaLogic/main/LlamaLogic.Packages/DataBasePackedFile.cs), [method enumeration](https://raw.githubusercontent.com/Llama-Logic/LlamaLogic/main/LlamaLogic.Packages/CompressionTypeMethodNumber.cs).

**Strict gate:** this is outside the current opaque encoded-payload invariant. Original packages remain unchanged. Qualify only known resources with independently checked full decode, exact resulting bytes, supported metadata and resolution equivalence. Preserve all unsupported resources verbatim or fall back to originals. Do not confuse nested image/stream compression with the outer package envelope.

**Costs and user constraint:** expanded generated files can consume substantial storage; present target free space is unknown. Forecast expansion from actual stored and decoded lengths, plus simultaneous old/new shadow generations, temporary files, rollback and an OS/game reserve. Recheck space while building and fail safely before publication if reserve is threatened. Expanded resources may exceed current DBPF size/offset limits and require format-valid reshards. More bytes read and cache occupancy can erase CPU savings, especially on HDDs. Report rebuild time, disk cost and break-even launches; never enable by default from a decoder throughput number.

### LATER 5. 2026 DirectStorage Zstd/GPU decompression and reversible conditioning

DirectStorage 1.4 was announced on **11 March 2026** with CPU/GPU Zstd support, a public GPU shader baseline, and D3D12 CreatorID scheduling integration. Initial shader tuning targets chunks at or below 256 KB. The public article also explicitly says replacing DLLs does not enable the feature: appropriately authored assets and explicit API use are required. [Microsoft announcement](https://devblogs.microsoft.com/directx/directstorage-1-4-release-adds-support-for-zstandard/).

Preview2 repairs a GACL BC1–BC5 enqueue-throughput regression. Its published notes still identify failures with some GPU staging configurations above 256 MB and possible TDRs in the Zstd fallback shader. It remains an experimental comparison, not a reliable TS4 default. [Exact preview2 package](https://www.nuget.org/packages/Microsoft.Direct3D.DirectStorage/1.4.0-preview2-2606.904).

GDeflate is a differently arranged DEFLATE-derived stream, not ordinary zlib-compatible compressed bytes. Zstd is another format. Neither can be inserted under existing DBPF codec metadata and consumed unchanged by TS4. [Microsoft GDeflate definition](https://raw.githubusercontent.com/microsoft/DirectStorage/main/GDeflate/README.md).

**Boundary/cost:** GPU destinations and synchronization use D3D12 resources. An experimental D3D12 helper plus readback/interop is theoretically different from saying D3D11 makes all GPU work impossible, but it adds missing resource ownership, copies, synchronization, device-failure and lifetime work. It is a high-cost research branch with no currently qualified route. Lossless GACL shuffling also needs an inverse-transform boundary; the earlier graphics sweep already covers it. Lossy RDO/BLER/CLER are excluded.

## Codec selection and licensing, without a transparent-swap claim

- **Zstd:** upstream latest release shown is v1.5.7, from February 2025; this is not a newly invented 2026 codec. BSD-3-Clause or GPLv2 license choice. Its 1.5.7 default multithreaded compression does not make arbitrary decompression parallel. Suitable for owned containers/caches with a real decoder, not stock DBPF codec substitution. [Releases](https://github.com/facebook/zstd/releases), [license](https://raw.githubusercontent.com/facebook/zstd/v1.5.7/LICENSE).
- **LZ4:** upstream release list shows v1.10.0. Its CLI overlaps decode and I/O; this is useful pipeline evidence, not TS4 data. Library BSD-2-Clause; CLI is GPL-2.0-or-later, an important packaging distinction. Benchmark storage expansion and memory bandwidth alongside decoder speed. [Releases](https://github.com/lz4/lz4/releases), [version notes](https://github.com/lz4/lz4/blob/v1.10.0/NEWS), [library license](https://raw.githubusercontent.com/lz4/lz4/v1.10.0/lib/LICENSE).
- **Oodle/Kraken:** Kraken is lossless and supports a two-thread decoder; vendor speed ratios are not TS4 measurements. Oodle **2.9.16, 25 March 2026**, is primarily a bug-fix release. Licensing is generally per game/platform with other arrangements; EA's or Unreal's access must not be assumed to license an independent accelerator. Do not source a decoder DLL from another game. [Kraken](https://www.radgametools.com/oodlekraken.htm), [history](https://www.radgametools.com/oodlehist.htm), [licensing](https://www.radgametools.com/sales.htm).

## Not fit for the current pipeline

- Renaming codec markers, using a new decompressor on incompatible streams, or swapping DirectStorage DLLs as an enablement trick.
- Solid-compressing the entire shadow and expecting unchanged random-offset DBPF reads to work.
- Treating unbuffered I/O as always faster. Its alignment and sector-size rules require explicit handling; normal buffered asynchronous reads do **not** universally require 4 KiB alignment. [File buffering](https://learn.microsoft.com/en-us/windows/win32/fileio/file-buffering).
- Treating ReadFileScatter as arbitrary many-file batching. It reads a contiguous file range into page-aligned buffers and requires overlapped, unbuffered handles. [ReadFileScatter](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-readfilescatter).
- Global cache clearing, disabling antivirus/encryption/filter drivers, pinning unlimited RAM, dropping assets, reducing mips/quality, or moving gameplay resource initialization to arbitrary threads.

## Concrete experiment sequence and stopping rules

1. **Advance the existing writer qualification only when Rust/native execution is available.** Reuse the prior model fixtures/results, then test the actual Rust candidate with tiny, empty, large, padded, compressed-metadata and error-injected resources. Require full shadow byte identity and retained final durable-publication checks. Preserve large/boundary non-regression gates; the prior model alone does not pass them.
2. **Capture one representative Windows load trace when access exists.** Separate Accelerator discovery/rebuild/prewarm from TS4 launch, world load, CAS, Build/Buy and first use. Record file generation, offset/length, thread, synchronous/overlapped mode, completion delay, CPU stacks where available, hard faults and read amplification. Stop backend speculation if I/O is not on the relevant critical path.
3. **Replay identical requests across backends.** Existing mapping/bounded reads; bounded overlapped I/O; optional I/O rings; then optional DirectStorage uncompressed-to-CPU. Sweep batch size, queue depth and in-flight bytes rather than choosing maximum concurrency. Include cold and warm states, HDD/SATA/NVMe where available, and low-memory pressure. Count all prep time and bytes, not just the final phase.
4. **Qualify decoded-shadow feasibility offline before runtime.** Determine per-codec/type size distributions and disk expansion; use a trusted independent decoder and exact equality, never image-quality scores. Only proceed to explicitly authorized isolated TS4 tests if format, space, rollback and complete resource-resolution gates pass.
5. **Codec/GPU experiments only after a consumer exists.** Measure full read → decode → copy/upload → ready timeline, scheduling interference and scratch peak. A theoretical throughput improvement or compressed-size reduction is insufficient.

The current pipeline's acceptance contract is exact stored payload preservation plus equivalent resource resolution. The optional predecoded branch needs a separately stated contract: exact decoded bytes, supported representation and identical resource/game behavior, while original packages remain untouched. Both require no missing mods/resources, no changed winner ordering, correct invalidation/fallback, and no displacement of launch work into worse first-use stutter. Statistically supported end-to-end benefit on tested configurations is possible to establish; universal zero regressions is not.

## What changes the previous conclusions

1. Split DirectStorage into viable CPU-memory research and currently unqualified GPU/new-codec integration; avoid a blanket D3D11 exclusion.
2. Pin the real latest 2026 preview from NuGet and carry its documented failure risks, instead of trusting the stale SDK landing page.
3. Account for cached/mapped access suppressing BypassIO; do not add projected gains from mutually interacting paths.
4. Add a separately opt-in predecoded-shadow hypothesis, with explicit disk-space constraints and a different fidelity contract. It is not an implementation recommendation yet.

The earlier conclusions about the logical-cursor writer and its regression gates, raw-copy preservation, independent DBPF validation, trace-driven layouts, bounded pressure and no guaranteed TS4 gain remain intact. Bounded concurrency and prewarm are refinements of prior proposals, not newly counted techniques. No part of this research establishes a new runtime hook or a measured game performance result.


Return to [[Loading Methods 2026]] or [[Home]].
