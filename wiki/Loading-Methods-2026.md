> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

# Best loading methods to investigate in 2026

Research cutoff: **12 October 2026**. This is a scoped primary-source survey, not an exhaustive claim or a benchmark. It builds on the existing research and labels repeated methods honestly. No external code was installed or run; no TS4 speedup is established.

## Recommended order

| Priority | Method | What it could improve | Why this order |
|---|---|---|---|
| 1 | Eliminate unnecessary products, eager parse-cache decode/clones and repeated preparation | Accelerator startup and incremental launches | We own the code and can validate exact outputs; no missing engine adapter |
| 2 | Qualify existing shadow packages and logical-cursor writer | File-count/index overhead; initial/incremental rebuild | Existing architecture and experiments, but large/boundary regression gates remain open |
| 3 | Bounded overlapped I/O plus smarter prewarm | I/O-bound discovery/index loading | Native Windows APIs, controlled buffers and original fallback; only useful if I/O is critical |
| 4 | Trace-guided read locality and shadow layout | Opens, seeks, read amplification and hot-range access | Needs representative held-out traces and unchanged resolution/entry semantics |
| 5 | Optional predecoded uncompressed shadows | Runtime package decompression when CPU-bound | Potential no-hook path, but a new representation contract and potentially large disk/RAM/I/O cost |
| 6 | Profile-guided builds of owned Rust/C++ code | Hot CPU paths and code locality | Requires a stable build and representative profiles; cannot recompile EA's game |
| 7 | I/O rings or DirectStorage to CPU memory | Submission overhead / queueing in owned reads | More complexity; compare against a good overlapped baseline, not a weak toy baseline |
| 8 | GPU codecs, engine object scheduling, shader warmup adapters | Potentially large engine-specific work | Current TS4 integration boundaries are unqualified; not a drop-in feature |

**Recommendation:** first measure the launch critical path, then pursue work elimination and incremental reuse. Use a new I/O backend only when the evidence says requests are the bottleneck. If the game is CPU-bound after data is resident, faster storage alone will not solve it.

## What is actually new in 2026?

### DirectStorage 1.4 preview: Zstd and conditioning

Microsoft announced it on **11 March 2026**. The latest package verified in NuGet is **1.4.0-preview2-2606.904**, dated **16 June 2026**; stable is **1.3.0** in the inspected package list. The SDK landing page lags behind at preview1. Preview2 fixes a conditioning enqueue regression but retains documented GPU/staging/TDR risks. This is research material, not a shipping-default recommendation.

- [Microsoft announcement](https://devblogs.microsoft.com/directx/directstorage-1-4-release-adds-support-for-zstandard/)
- [Exact preview2 package](https://www.nuget.org/packages/Microsoft.Direct3D.DirectStorage/1.4.0-preview2-2606.904)

Important nuance: **D3D11 does not prohibit DirectStorage reads to system memory**. Memory-destination decompression remains CPU work. GPU destinations and new codec/conditioning paths require authored assets, correct resources/synchronization and an actual consumer. Replacing a DLL or changing a DBPF codec label does not enable them.

### MSVC sampled profile-guided optimization

Microsoft introduced SPGO on **19 May 2026**, with build tools **14.51 / Visual Studio 2026 18.6**. It feeds sampled profiles into a rebuild to improve decisions such as inlining and code layout. This can be tested on our C++ code; Rust has its own established PGO workflow. Published general speedup figures are not predictions for this project.

- [Microsoft introduction](https://devblogs.microsoft.com/cppblog/introducing-sample-profile-guided-optimization-in-msvc/)
- [Rust PGO](https://doc.rust-lang.org/rustc/profile-guided-optimization.html)

Many other excellent methods are mature: dependency cooking, DDC, streaming queues, single-flight loading, memory mapping, cached metadata and parallel decompression did not suddenly originate in 2026.

## The engine lessons worth copying

1. **Prepare only what the runtime actually consumes.** Unreal Zen Loader precomputes dependencies because its runtime understands those products. A new dependency database with no TS4 consumer can only add work. Our build-invalidation graph, game dependency graph and observed access graph are different things.
2. **Avoid amplification.** One changed package should not unnecessarily decode every cached package or rebuild unrelated outputs. Preserve complete input/version/config/order keys and final proofs.
3. **Async does not mean ready.** Reads, decoding, dependency completion, object creation and upload are separate stages. Waiting immediately on async work can erase overlap; moving object creation off-thread can break ownership.
4. **Balance urgency with locality.** O3DE's scheduler favors deadline-risk requests, then same-file/near-offset work where slack exists. Optional prewarm must yield to demand and preserve all required work.
5. **Fewer bytes can still mean more work.** Shared bundles can amplify dependencies; retaining assets can avoid unload/reload churn but consume memory. A giant shadow may reduce opens while increasing rebuild cost and overfetch.
6. **Profile repeated CPU work before buying a storage solution.** t0st's historical GTA Online investigation found repeated string scans and growing duplicate checks. Its large reported gain is not transferable to TS4. The transferable method is operation counting and equivalent algorithms, never skipping real mod overrides.

See [[Engine Loading Research 2026]] for primary evidence and explicit boundaries.

## A promising but separate experiment: predecoded shadows

For resources whose outer package compression is fully understood, a generated shadow might store exact decoded bytes in an engine-supported uncompressed DBPF representation. This could move some CPU decode to preparation without modifying original packages or needing a runtime decoder hook.

It is **not** currently qualified. The existing pipeline preserves encoded payloads; this branch instead requires independently verified decoded-byte equality, supported flags/lengths, unchanged resource winners and current-game behavior. Nested image compression is a separate layer. Unsupported inputs stay verbatim or fall back.

Estimate expanded storage, old/new generations, scratch, rollback and a free-space reserve before building. More disk reads and cache pressure may outweigh saved CPU time. Do not enable it based on codec throughput alone. See [[IO and Decompression Research 2026]].

## Pitfalls that change the plan

- Cached/mapped access to a file can suspend a BypassIO path. Existing mapped prewarm and new noncached DirectStorage are not automatically additive.
- Existing 4 MiB buffering is not proof of batching: our writer's position queries can flush it. This is already studied, with 324 byte-equal model outputs and unresolved large/boundary concerns, not a new discovery or a promoted win.
- SQLite already uses transactions/WAL/cached resource inserts. Eager result decoding is a more specific target than blindly adding database pragmas. Memory mapping is not universally faster.
- libdeflate can compare same-format zlib decoding at a qualified boundary. It does not decode every TS4 compression type. Zstd/LZ4/Kraken are not transparent substitutions for the game's existing formats.
- Shader warmup is possible on D3D11 in cooperating engines, but TS4 currently lacks a validated warmup adapter. Touching shader files is not driver-pipeline warmup.
- “Zero copy” may move costs to faults, mapping, retained lifetimes or GPU transfers. Measure the complete read-to-ready path.
- No-loss does not permit lossy GACL variants, stripped resources, lower mips, skipped simulation or unknown “unused” asset removal.

## Concrete next experiments

- [ ] Establish phase timings and operation counts in the actual Rust build, preserving a baseline artifact.
- [ ] Compile/qualify existing cache repair, lazy cache and unused-product elimination candidates.
- [ ] Collect one representative native load trace with file generation, offsets/lengths, phase, scheduling/CPU and memory evidence.
- [ ] Replay identical schedules across mapped/buffered and bounded overlapped backends; include cold/warm and memory-pressure cases.
- [ ] Use held-out traces to test optional prewarm/locality policies; retain demand fallback and all resources.
- [ ] Run a read-only codec/type/size census before any predecoded-shadow prototype.
- [ ] Train PGO only on representative owned-code workloads; verify independent scenarios and memory/latency, not just the training case.
- [ ] Keep new-codec/GPU integration experimental until a real consumer and no-loss contract are demonstrated.

Native Windows/current-game validation remains open. Average FPS, tail pacing, simulation progress and startup time remain separate outcomes. See [[Validation and Implementation Backlog]].

## Detailed research

- [[Engine Loading Research 2026]]
- [[IO and Decompression Research 2026]]
- [[Cache and Build Optimization Research 2026]]

Return to [[Home]].
