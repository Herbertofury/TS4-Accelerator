> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

# Loading research: cache retrieval and profile-guided builds

Research date: 12 October 2026. Primary-source research plus inspection of the separately recovered Cargo 0.7.0 checkpoint. No compiler installation, native game execution, production change or measured TS4 speedup. These recommendations complement, rather than replace, the I/O and game-engine reports.

## Ranking for this accelerator

1. **Avoid constructing cache results that will never be consumed.** The actual manifest loader queries all package rows and materializes both candidate payload columns before checking parser-prefix compatibility. It then eagerly deserializes each accepted payload into an owned object. This is a stronger source-backed target than a generic database tuning switch.
2. **Keep SQL transaction/statement benefits already present.** The source already uses WAL, synchronous=NORMAL, a transaction for update_scan, and a cached statement for per-resource inserts. Do not count these as new optimizations or weaken durability further for speed.
3. **Use PGO on owned code after a valid build and representative workload exist.** Rust PGO is mature; MSVC sample PGO has a verified May 2026 introduction. Both need actual workload coverage and a rebuild; neither optimizes the closed EA executable by attaching to it.
4. **Treat SQLite memory mapping and query-plan changes as measured experiments.** They may remove some copies or change query costs, but they cannot remove subsequent Rust decoding/allocation work and can introduce tradeoffs.

## Source-specific cache opportunities

Inspected paths in the recovered source:

- `crates/ts4accel-core/src/manifest.rs:39–108`: load_cache selects every package and reads parsed_blob/parsed_json before compatibility checks and decoding.
- `manifest.rs:214–216`: update_scan is transactional.
- `manifest.rs:227–230`: WAL/NORMAL/foreign_keys/temp_store configuration already exists.
- `manifest.rs:465–489`: per-package ID lookup and resource rewrite; inserts use prepare_cached.
- `prewarm.rs:31–67`: discovery, parallel warming, result collection; the Windows path maps/prefetches and touches index pages, with a bounded-read fallback.

The immediate design remains lazy encoded-row handling, not a claim that all SQL should become one giant query. Preserve SQL type validation, legacy/corruption behavior, error ordering where contractual, source identity fences, and transaction outcomes. Moving the parser-prefix condition into SQL is not automatically equivalent: SQL NULL/type/coercion or matching rules could change which malformed rows fail versus skip. Verify exact behavior before predicate pushdown.

Potential staged experiment:

1. Instrument bytes retrieved, rows materialized, decoded-entry counts, allocation peaks and wall time per phase on a copied synthetic database and later an authorized representative manifest.
2. Compare eager decode, encoded-row ownership passed to jobs, and metadata-first payload retrieval. A separate per-row lookup can reduce transferred payload but increase query/lock overhead. Include mostly-hit, mostly-stale, corrupt and full-hash workloads.
3. If metadata and payload come from separate reads, bind them to a consistent database generation/read transaction or revalidate exact row identity. Do not create a race where a payload from a new row is accepted under old metadata.
4. Preserve the already designed corruption repair: no stale/changed row overwrite, exact expected payload/provenance and all-or-nothing transaction behavior.
5. Include cache maintenance, cold start, warmed reads, peak memory and preparation-to-interactivity in the final decision. A lower decoder timer alone is insufficient.

These are implementation experiments; no new cache patch was produced by this research pass.

## SQLite guidance: current practice, not a 2026 invention

SQLite's in-process design means many small queries do not incur the network round trips of a client/server database. Query count alone therefore does not establish the bottleneck. Evaluate the actual indexed lookup, binding, allocation and payload costs. [SQLite: many small queries](https://www.sqlite.org/np1queryprob.html).

The current ANALYZE documentation recommends scoped PRAGMA optimize; the modern automatic limit dates to SQLite 3.46.0 on 23 May 2024. Statistics can improve complex plan choices but may regress pathological workloads. An unfiltered scan that intentionally visits every package cannot skip its required payloads merely because statistics improve. Pin the actual bundled SQLite version and inspect representative query plans before changing maintenance policy. [SQLite ANALYZE](https://sqlite.org/lang_analyze.html).

SQLite mmap can avoid selected pager copies and shares mapped pages with the OS, but is not universally faster. Windows mapping limits file truncation, and mapping has distinct I/O failure behavior. Writes still copy pages; mapping is predominantly a read-path option. Do not blindly set a large mmap_size, call mapping a RAM limit, or remove the normal fallback. [SQLite mmap](https://www.sqlite.org/mmap.html). The underlying feature dates to 2013; it is not new in 2026.

## A real 2026 addition: MSVC Sample PGO

Microsoft introduced SPGO on **19 May 2026**, identifying MSVC build tools **14.51 / Visual Studio 2026 18.6**. It uses sampled execution data and build metadata to guide code layout, inlining and hot/cold decisions during a subsequent build. Exact binary/profile identity matters. Its published general speedup figures are not TS4 predictions. [Announcement](https://devblogs.microsoft.com/cppblog/introducing-sample-profile-guided-optimization-in-msvc/).

For this project it is a potential later build experiment for the owned C++ runtime, not a way to recompile EA's executable. Current Microsoft guidance requires the associated tools and collection setup. No tool installation or profiler configuration occurred here. Sampling and ETW still need observer-overhead measurement; marketing descriptions of negligible overhead do not prove it for our workload. [Current tutorial](https://learn.microsoft.com/en-us/cpp/build/sample-profile-guided-optimization?view=msvc-170).

**Project-specific inference:** the runtime is small and much of its hook cost is library/OS work. Work elimination may dominate layout optimization. A loading-oriented companion must train its important loading paths rather than blindly follow advice oriented toward a long-running application's steady state. Use independent held-out startup/content scenarios; do not train only on a coverage test or the easiest package set. Keep baseline release artifacts and compare correctness, startup, frame tails and memory.

## Rust PGO and whole-program optimization

The rustc book documents profile generation, training, profile merging and profile-use compilation. Keep compiler/LLVM/profile compatibility and paths controlled, and train representative code rather than assuming an instrumented run is a benchmark of the optimized release. [Rust PGO](https://doc.rust-lang.org/rustc/profile-guided-optimization.html).

**Project-specific inference:** trial it on the owned scanner/parser/planner/writer after the workload is stable and algorithmic duplication is removed. Compare release, explicit LTO choices and PGO as distinct builds, one change at a time. Do not enable target-cpu=native as a universal distribution setting; compatibility and dispatch need explicit treatment. No source or build profile was changed here.

LLVM BOLT's documented targets are x86-64/AArch64 ELF binaries. It is not a supported turnkey optimizer for the supplied Windows PE game executable. Do not confuse PGO of owned source with post-link rewriting of protected vendor code. [BOLT README](https://github.com/llvm/llvm-project/blob/main/bolt/README.md?plain=1).

## What would change the priority

If cold storage I/O dominates while CPU preparation is small, cache-decoder/PGO work will have limited total benefit. If a warm launch spends substantial time rebuilding indexes or deserializing unchanged metadata, work elimination rises to the top. If the game stalls after reads finish, native initialization/upload may dominate and an I/O change alone will not fix it. Obtain a phase/critical-path profile before claiming which case the user's installation is in.


Return to [[Loading Methods 2026]] or [[Home]].
