> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

# TS4 Accelerator: game-engine loading methods current in 2026

Research cutoff: 12 October 2026. Public primary-source research and reading of the two prior Accelerator reports only. No researched software or game was installed, compiled, benchmarked, injected, or run; no game files or settings were changed. Proposed experiments below have **not** been performed.

## Bottom line

The most applicable engine lesson is **remove work from the launch path before trying to execute it faster**. Engines obtain their largest architectural gains by owning both the asset build pipeline and the runtime that consumes its output. Accelerator owns its Rust preparation and C++ physical DBPF redirection, but has no validated TS4 object loader, dependency resolver, decompressor, or renderer adapter. That boundary changes which techniques are actionable.

For this project, prioritize:

1. Measure repeated CPU work and preparation-only dependencies, then pursue the already identified physical-shadow-only launch mode and parse-cache ownership improvements.
2. Separate three graphs: build invalidation, gameplay asset dependency, and observed file-read order. Only the first is currently owned. The third can guide optional prefetch/layout experiments; it cannot substitute for the second.
3. Test locality and queue admission only after identifying an I/O-bound phase. Keep original demand reads and all resource/override semantics intact.
4. Treat async, preloading, deduplication, and shader warmup as trade-offs requiring exact lifetime, readiness, and invalidation rules. They are not automatic reductions in total work.

No TS4 speedup percentage is established by these sources. Ranking is by applicability and evidence quality, not imagined speed.

## What is genuinely new, and what is simply good engineering in 2026?

- **Unreal Zen Loader / IoStore:** a mature UE5 architecture, already documented as the default runtime loader in UE 5.0. Its presence in current documentation does not make it a 2026 invention. [UE 5.0 release notes](https://dev.epicgames.com/documentation/zh-cn/unreal-engine/unreal-engine-5.0-release-notes?application_version=5.0)
- **Unreal DDC / Zen storage:** current documentation dates the default local Zen DDC to UE 5.4. UE 5.5 release notes distinguish production-ready editor loading/shared DDC from beta cooked-output storage and experimental snapshot/streaming features. These are separate systems and maturity levels. [DDC](https://dev.epicgames.com/documentation/unreal-engine/using-derived-data-cache-in-unreal-engine?lang=en-US), [5.5 notes](https://dev.epicgames.com/documentation/es-es/unreal-engine/unreal-engine-5-5-release-notes)
- **Unity Addressables:** the inspected versioned 2.7 documentation identifies itself as 2.7.6, generated 20 November 2025. Async handles, bundle dependencies, and asset churn are established mechanisms. Unity 6.0's PSO warmup documentation was rebuilt 9 October 2026 but still labels GraphicsStateCollection experimental; a documentation rebuild date is not a feature introduction date. [Addressables synchronous loading](https://docs.unity3d.com/Packages/com.unity.addressables@2.7/manual/SynchronousAddressables.html), [Unity PSO warmup](https://docs.unity3d.com/6000.0/Documentation/Manual/shader-prewarm.html)
- **Godot:** pipeline precompilation/ubershaders arrived in 4.4; shader baking in 4.5. The 4.6 documentation retains these distinctions. Neither is first introduced in 2026. [Godot 4.6 pipeline documentation](https://docs.godotengine.org/en/4.6/tutorials/performance/pipeline_compilations.html), [4.5 release](https://godotengine.org/releases/4.5/)
- **O3DE:** inspected generated API pages identify version 26.05.0 and a 26 May 2026 generation date. This establishes current API documentation, not that its deadline scheduler or dependency loading was invented in 2026. [ReadRequestData API](https://docs.o3de.org/docs/api/frameworks/azcore/struct_a_z_1_1_i_o_1_1_requests_1_1_read_request_data)
- **Actual 2026 platform addition, covered more fully by the separate I/O research:** DirectStorage 1.4 and GACL were announced as public previews on 11 March 2026. Zstd and asset conditioning require authored content plus explicit runtime integration; Microsoft explicitly rejects DLL replacement as an enabling mechanism. Native D3D11 does not categorically rule out system-memory I/O, but it does not supply a drop-in GPU asset path. The separate I/O assessment covers the later preview packages and API constraints in detail. [Microsoft announcement](https://devblogs.microsoft.com/directx/directstorage-1-4-release-adds-support-for-zstandard/)

Version caveat: Epic's default pages currently present as UE 5.8 documentation. This report uses them for mechanism descriptions, and versioned older release notes for introduction/maturity claims. GitHub `development`/`master` URLs are moving references. Pin reviewed source revisions before implementation. No engine upgrade or external SDK adoption is recommended merely because a newer version exists.

## 1. Offline dependency compilation: why Zen Loader is more than a big archive

### Verified engine mechanism

Epic describes preprocessing package/object dependencies at staging time. Runtime data is addressed through chunk IDs and an I/O dispatcher; package metadata is collected into a package store. Export creation/serialization dependencies are transformed into bundle nodes. This eliminates part of the runtime dependency-processing work, rather than only reducing physical file count. It also imposes constraints: runtime redirects are not handled like legacy loading, and repeatedly accessed bulk data must be prepared appropriately. [Zen Loader](https://dev.epicgames.com/documentation/en-us/unreal-engine/zen-loader-in-unreal-engine)

An earlier original engineering example is Double Fine's **Data is a Four-Letter Word**, GDC 2010, by Paul Du Bois and Henry Goffin. The official abstract describes separate offline graphs for asset references and dependencies, combined with a cross-platform I/O scheduler. The abstract supports this architectural distinction; it is not a reviewed benchmark or a substitute for the full talk. [Original GDC session](https://gdcvault.com/play/1012445/Data-is-a-Four-Letter)

### Transfer to TS4

Maintain distinct concepts:

- **Build graph:** which source packages, identities, configuration, parser/writer versions, and order constraints determine an Accelerator artifact.
- **Gameplay dependency graph:** which objects TS4 must deserialize/create before another object can safely become usable.
- **Observed access graph:** reads that happened together or before a particular measured phase in one or more runs.

The first can support exact incremental preparation. A TGI winner map is not the second. A startup trace is not a complete second graph either: unvisited mods, different saves, localization, CAS, and dynamic script behavior may reveal additional accesses later.

The highest-confidence application is the prior audit's explicit **PhysicalShadow** mode: do not build/stage an unused compiled runtime resource map solely because a future adapter might need it. This is an existing identified candidate, now supported by the engine principle of matching the build artifact to its actual consumer. A freshly built dependency database with no TS4 consumer could add startup work while changing nothing in the game.

**Inaccessible today:** Zen-style export bundles, direct object-hash resolution, soft-reference conversion, engine object creation scheduling, and package-store replacement. These require a proven engine-level integration and cannot be gained by changing a DBPF file's filename or container shape.

## 2. Derived data caches: cache the right layer with a complete key

### Verified engine mechanism

Unreal DDC stores regenerable products and searches faster caches before slower ones. An important boundary in Epic's own documentation is that cooked games do not need/use DDC. Its role is primarily avoiding repeated derivation during development; it is not a universal shipped-game loading cache. [DDC](https://dev.epicgames.com/documentation/unreal-engine/using-derived-data-cache-in-unreal-engine?lang=en-US)

O3DE distinguishes the build-side Asset Database from the runtime Asset Catalog. Its database tracks source/job/product relationships and builder fingerprints. Its debugging guidance explicitly warns that changing builder behavior without changing its version/fingerprint can leave old outputs in use. [Asset Database](https://www.docs.o3de.org/docs/user-guide/assets/asset-processor/asset-database/), [debugging guide](https://www.docs.o3de.org/docs/user-guide/assets/asset-processor/debugging/)

### Transfer to TS4

Use an explicit cache taxonomy:

- Raw source bytes and strong identity
- Parsed package metadata
- Shadow planning/proof products
- Verified physical output generation
- Optional OS-resident read ranges
- Engine-created resources and driver shader data, which Accelerator does not currently own

For each owned product, document the exact inputs and consumer. Full-content identity alone is insufficient for a product whose behavior also depends on ordered placement, precedence, parser version, writer format, options, or unsupported-resource policy. Avoid invalidating unrelated product layers for a change that does not affect their inputs, but prove the relationship first.

The prior report already identifies eagerly deserialized/cloned parse caches, stable shards, and possible per-unit verification certificates. Do not relabel these as a new “DDC feature.” The useful addition is a layer-by-layer invalidation matrix and **work amplification measurement**: one changed package → how many rows decoded, resources traversed, shards replanned, bytes reverified, and outputs rebuilt?

**Do not copy O3DE's timestamp shortcut blindly.** Its faster-scan mode can accept unchanged timestamps and has specific assumptions about asset-cache mutation. That is weaker than this project's required strong-identity/final-proof contract. The transferable principle is selective recomputation, not downgrading correctness. [O3DE faster scanning](https://docs.o3de.org/docs/user-guide/assets/asset-processor/faster-scanning/)

## 3. Async loading: readiness is a graph property, not “the read finished”

### Verified engine mechanisms

- O3DE gives dependencies distinct behavior: Preload gates parent readiness; QueueLoad begins work without requiring dependency completion before parent readiness; NoLoad leaves it to the consumer. The engine can make this distinction because asset builders/catalogs supply dependency information. [Runtime asset system](https://docs.o3de.org/docs/user-guide/assets/runtime/)
- O3DE's current AssetManager source separates successful data loading, preload-dependency completion, and PostLoad. Its blocking-load helper contains explicit reentrancy/deadlock avoidance. Current source also has cancellation paths; the prose runtime page's older broad cancellation statement must not be generalized across versions/layers. [AssetManager.cpp](https://raw.githubusercontent.com/o3de/o3de/development/Code/Framework/AzCore/AzCore/Asset/AssetManager.cpp)
- Unity Addressables 2.7.6 warns that WaitForCompletion may complete all active asset loads, does not finish scene activation synchronously, and can deadlock main-thread scene integration. [Synchronous loading](https://docs.unity3d.com/Packages/com.unity.addressables@2.7/manual/SynchronousAddressables.html)
- Godot 4.6 says early load_threaded_get blocks, and using subthreads may slow the main thread/game. [ResourceLoader](https://docs.godotengine.org/en/4.6/classes/class_resourceloader.html)

### Transfer to TS4

Give owned preparation stages honest states: bytes available → parsed → generation validated → output independently verified → published → runtime hook ready → final source proof passed. Do not report launch readiness at an earlier stage just because worker tasks returned.

Before adding concurrency, draw the **actual wait-for graph** for companion jobs and publication. Include callbacks, locks, output ownership, cancellation, and “all submissions issued” state. The earlier O3DE splitter and Godot single-flight findings already cover part of this; they are not new methods here.

**Inaccessible today:** forcing TS4's loader, object construction, renderer finalization, or Python/mod initialization onto arbitrary worker threads. File redirection does not expose their object ownership or readiness contracts. An async wrapper that is immediately waited on merely moves the wait; one that changes ready timing can break behavior.

## 4. Deadline-aware scheduling: preserve urgency, exploit locality only where slack exists

### Verified engine mechanism

O3DE's Scheduler.cpp provides more detail than “prioritize loading.” It estimates completion times; requests at risk of missing their deadlines receive special handling. Among non-urgent requests it favors the active file and nearby offsets. It respects available downstream slots and avoids resorting after every queue change because scheduling itself has a cost. Diagnostics separate scheduling time, effective processing rate, and overly immediate requests. [Scheduler.cpp](https://github.com/o3de/o3de/blob/development/Code/Framework/AzCore/AzCore/IO/Streamer/Scheduler.cpp)

### Transfer to TS4

This is a refinement beyond the prior splitter/block-cache sweep:

- For **owned companion work**, compare FIFO, same-file grouping, and observed-phase priority while bounding in-flight bytes and temporary memory.
- For **speculative prewarm**, treat trace-derived need times as hints, not guaranteed deadlines. Never hold a game's demand read waiting for a speculative batch.
- When contention or bad prediction occurs, stop admitting optional prewarm work; preserve every required preparation/verification job and the game's ordinary I/O path.
- Evaluate scheduler CPU/locking overhead against work saved. Tiny operations on warm NVMe data may cost more to schedule than to execute simply.

A deadline borrowed from a different machine, save, or game version is not authoritative. Without a validated internal TS4 adapter, do not reorder game callbacks or intercept reads merely to force a global deadline scheduler.

## 5. Bundle layout and deduplication: smaller is not always cheaper to load

### Verified engine mechanisms

Unity documents that shared implicit dependencies can be copied into multiple bundles, creating separate runtime instances. Making a shared asset explicitly Addressable can remove that duplication, but introduces a bundle dependency: loading one asset can bring in all dependent bundles. [Asset/AssetBundle dependencies](https://docs.unity3d.com/Packages/com.unity.addressables@2.7/manual/AssetDependencies.html)

Unity separately warns about **asset churn** when a bundle's final reference is released and another asset immediately needs it again. Lifetime/retention policy matters as much as byte count. [Addressable asset memory](https://docs.unity3d.com/Packages/com.unity.addressables@2.7/manual/memory-assets.html)

Its bundle metadata includes type information, tables of contents, and per-asset preload information; dependency overlap can enlarge metadata as well as payloads. [AssetBundle optimization](https://docs.unity3d.com/jp/current/Manual/assetbundles-optimizing.html)

### Transfer to TS4

Measure at least four separate quantities: original/physical file count, payload bytes, metadata work, and runtime demand overfetch. A single giant shadow can reduce opens while worsening cache locality, rebuild amplification, or unrelated first-use behavior. Many tiny shadows can do the reverse. Existing shard boundaries already incorporate constraints; this is a measured layout trade-off, not an argument to replace them unconditionally.

A **read-only duplicate census** can classify:

- Same TGI, different content: override semantics, never ordinary deduplication
- Different TGI, identical stored bytes and matching interpretation fields: a storage-redundancy candidate, not proof that runtime identity can be unified
- Repeated requests for one immutable generation: potential companion single-flight, already identified previously
- Identical-looking decoded objects with different ownership/lifetime: not safe to alias without engine proof

Even byte-identical resources may need distinct entries and identities. Do not remove entries, alter winning overrides, alias mutable runtime objects, strip “unused” content from a limited trace, or make distinct packages share mutable state. Payload-offset sharing itself is an unproven DBPF format/runtime assumption and is not recommended for shipment here.

**Inaccessible today:** TS4 asset retention policy, bundle dependency rewriting, dynamic object unload/reload suppression, and an authoritative whole-game reachability analysis. A Windows file cache cannot prevent engine object churn after the bytes are already resident.

## 6. Cooking metadata separately from bulk payloads: only useful with a matching consumer

### Verified engine mechanism

Unity's async upload pipeline depends on build-time separation of texture/mesh headers from bulk data, then runtime streaming through a reusable ring buffer and appropriate upload handling. Ineligible assets take a synchronous path. This is cooperation between serialization layout and the engine; a generic async API call does not make every asset eligible. [Unity 6 texture/mesh loading](https://docs.unity3d.com/6000.0/Documentation/Manual/LoadingTextureandMeshData.html), [versioned detailed description](https://docs.unity3d.com/es/2020.1/Manual/LoadingTextureandMeshData.html)

### Transfer to TS4

For the **owned Rust tooling**, preserve the existing split between index-only parsing, raw stored payload copying, and optional semantic decoding. If only metadata is needed, do not decode textures, tuning, or mesh objects “to optimize” their eventual load. The current raw-copy path already embodies this principle.

For a future trace-guided physical layout experiment, metadata hotsets and large payloads can be evaluated separately, but DBPF compatibility and independent content checks remain mandatory. Do not introduce an unfamiliar container, compression framing, streaming metadata schema, or direct GPU texture format that the existing TS4 consumer does not understand.

**Inaccessible today:** Unity-style header/bulk deserialization split inside TS4 and time-sliced GPU resource creation. D3D11 can support useful threading mechanisms, but that does not establish the game's safety or an integration point.

## 7. Shader warming: useful for hitches, not a universal startup accelerator

### Verified engine mechanisms and pitfalls

Godot distinguishes source-to-intermediate shader compilation from driver/hardware-specific pipeline compilation. Its 4.5 baker moves the first step to export; it does not bake final driver pipelines. Pipeline precompilation depends on the renderer seeing the relevant mesh/shader/features. Ubershaders allow general variants while specialized ones compile. The documented mechanisms apply to Forward+/Mobile, not Compatibility. [Godot pipeline documentation](https://docs.godotengine.org/en/4.6/tutorials/performance/pipeline_compilations.html)

Unreal's PSO precaching has real CPU/memory costs. Driver-cache retrieval can still take time, and retaining compiled state consumes memory. Component-dependent render states may not be available from resource-only precaching. [PSO precaching](https://dev.epicgames.com/documentation/en-us/unreal-engine/pso-precaching-for-unreal-engine)

Unity's GraphicsStateCollection records both variants and graphics states and offers progressive warming; it remains experimental in the inspected Unity 6.0 docs. Older Unity documentation explicitly supports ShaderVariantCollection progressive warmup on DX11, while warning about incomplete state on newer explicit APIs. **It would be wrong to say shader warmup is impossible on D3D11.** [Unity warmup](https://docs.unity3d.com/6000.0/Documentation/Manual/shader-prewarm.html), [DX11 qualification](https://docs.unity3d.com/cn/2023.2/ScriptReference/ShaderVariantCollection.WarmUpProgressively.html)

### Transfer to TS4

First distinguish shader bytecode/file reads, D3D11 shader creation, driver work, texture upload, and unrelated CPU initialization in a measured stall. The existence of shaders in an archive does not prove compilation is the bottleneck.

No validated TS4 shader-state capture/replay or engine warmup adapter is available in the current architecture. Touching file pages cannot create engine shaders or warm all driver states. Instantiating arbitrary hidden game objects can run scripts, allocate gameplay state, or change behavior; it is not a harmless substitute.

Any future authorized warmup prototype must preserve native rendering and every visual feature, use only validated same-build state, account for GPU/driver invalidation, and measure total launch time plus first-use frame tails and memory. Warming everything before the menu can reduce later hitches while making startup worse. Benchmark the intended endpoint; do not call moved work eliminated work.

## 8. A concrete large-gain case study: repeated work can dominate loading

On 28 February 2021, t0st reported a GTA Online investigation in which a CPU-bound loading plateau led to two bottlenecks: repeated string-length scans while parsing a roughly 10 MB catalog, and growing-array duplicate checks across roughly 63,000 entries. On his stated machine, combined proof-of-concept fixes changed the reported loading time from about 6:00 to 1:50, a 69.4% reduction. The original post later reported Rockstar's released fix. This is historical, author-reported, hardware/workload-specific evidence; not a controlled TS4 estimate. [Original investigation](https://nee.lv/2021/02/28/How-I-cut-GTA-Online-loading-times-by-70/)

The useful method is to investigate a long CPU-only interval and count redundant operations before assuming storage throughput is the problem. For Accelerator, the already identified deep clones, repeated scans, unused compiled-map work, and temporary per-package key set are concrete owned-code candidates. For unknown TS4 internals, first establish an actual sampled hot path; do not invent one.

The historical proof of concept bypassed a duplicate check under a specific uniqueness assumption. **Do not transfer that shortcut to TS4 mods.** Duplicate keys and overrides are real features. Replace unnecessary traversals with equivalent exact-key logic, retain collision-aware comparisons and independent winner proof, and validate every supported case. No global string-function hook or foreign game's patches are proposed.

## Ranked no-loss experiment plan

All are specifications for later authorized work. Each requires a baseline and can terminate with “not beneficial.”

| Rank | Experiment | Applicability now | Evidence sought / go-no-go condition |
|---|---|---|---|
| 1 | Phase and operation-count census of the owned launch/prep graph | High | Locate expensive repeated traversal, hashing, allocation, parsing, snapshot staging, and waits. Attribute time before proposing a fix. |
| 2 | Explicit physical-shadow mode; eliminate products with no current runtime consumer | High, existing audit candidate | Same verified outputs, winner proof, hook readiness and final source proof; less actual preparation/staging work. Missing optional snapshot must not trigger unrelated rebuilding. |
| 3 | Layered cache invalidation + ownership transfer for parsed metadata | High, refinement of existing candidates | Changed-input matrix proves reuse validity; measure decode/clone bytes and rebuild amplification. Builder/schema/options changes must invalidate the right products. |
| 4 | Profile-guided optional prewarm, with no-prewarm baseline | Medium, existing idea made testable | Held-out traces show demand stall reduction exceeding preparation/contended-I/O cost. Cold/warm and memory-pressure cases pass. No reliance on prediction for correctness. |
| 5 | Locality-versus-urgency scheduling for owned read/prewarm jobs | Medium | Compare simple FIFO with grouped/deadline-hint scheduling; account for scheduler overhead, in-flight bytes and demand latency. Required work cannot be discarded. |
| 6 | Shadow physical-layout/shard Pareto study | Medium-low until trace/format proof | Preserve every entry, precedence, flags and stored resource bytes; compare read locality, opens, metadata, rebuild cost and later-use behavior. Unknown format cases remain passthrough. |
| 7 | Read-only duplicate/overfetch/retention census | High diagnostic value, low immediate runtime authority | Establish whether duplicate bytes/reads actually exist. Do not mutate identity or gameplay retention from the census. |
| 8 | Shader/readiness stall attribution | High diagnostic value, implementation gated | Establish D3D11 shader/driver/upload cost separately from I/O. No cache transplant or hidden-object warmup without a validated contract. |

### Concrete protocol for ranks 4–6

1. Collect offset/length/time/phase traces tied to strong file generation and exact game/mod configuration; do not collect or expose user-private paths unnecessarily.
2. Partition traces into development and held-out runs across more than one save/usage path. A layout optimized for the trace that created it is not independent validation.
3. Replay candidate access policies offline first. Account for requested bytes, extra bytes, extent count, repeated overlaps, queue delay, CPU scheduling cost, peak temporary memory, and estimated readiness misses.
4. Preserve index/override ordering. Alter physical payload order only on proved-safe inputs; validate flags, lengths, raw compressed bytes, unsupported resources, and all passthrough behavior independently.
5. If runtime testing is later authorized, use counterbalanced repeated baselines/candidates. Measure launcher invocation through defined interactive readiness, world load, CAS/Build-Buy first use, frame-time tails, save/reload behavior, and peak memory. A preparation win that causes later stalls fails acceptance.
6. Keep full demand fallback. Missing/stale trace data means ordinary behavior; corrupt source/output/proof data must trigger the established correctness failure/rebuild path, not merely a performance fallback.

## What this adds beyond the previous reports

Already covered and deliberately **not** counted as new: physical shadows, NTFS journal reuse, raw DBPF copying, stable shard reuse, exact override preservation, O3DE read splitting/edge caching, Godot single-flight, C2ME generation publication, generic prewarm, and the concrete Rust work-elimination candidates.

New value here:

- Evidence that offline dependency compilation's gains require a runtime consumer, and a strict distinction among build, gameplay, and trace graphs
- Current source-level deadline-risk/locality scheduling beyond split/cache mechanics
- Bundle dependency amplification and retention churn as separate causes from duplicate bytes
- Readiness and synchronous-wait hazards documented across three engines
- Cache-layer/build-version boundaries, including why editor DDC is not a shipped-game toggle
- Shader compiler-versus-driver-pipeline distinction, with the precise D3D11 caveat
- An original large loading-time reduction case study that supports looking for repeated CPU work without predicting the same TS4 result
- Version/novelty and experimental-status checks instead of treating every current API as a 2026 invention

## Research limits

This is a bounded primary-source sweep, not proof that no other methods exist. Engine performance claims were not reproduced. GDC's Double Fine abstract was inspected; the complete talk was not reviewed. No engine source was licensed for copying into Accelerator; source-derived implementations require a separate license review and revision pin. No validated TS4 internal adapter was discovered or assumed. No trace, no-loss runtime test, or measured TS4 improvement was produced during this research.


Return to [[Loading Methods 2026]] or [[Home]].
