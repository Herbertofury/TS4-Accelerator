# Web Research v8.3: Proven Game-Loading Acceleration Patterns

Research date: 2026-07-11

This review deliberately separates techniques that have accelerated real games from attractive-sounding tweaks that cannot be proven. No external project code was copied.

## Patterns that repeatedly succeed

### 1. Compute dependency and lookup metadata offline

Unreal Engine's Zen Loader reduces runtime CPU overhead by computing an optimized package and object dependency graph during staging rather than rebuilding equivalent relationships at every launch.

Applied to TS4 Accelerator:

- retain the immutable ordered TGI snapshot;
- retain strong manifest identity and conflict chains;
- compact generated DBPF indexes using legal constant TGI fields;
- keep direct TS4 resource-manager installation disabled until exact build adapters are verified.

Source: https://dev.epicgames.com/documentation/unreal-engine/zen-loader-in-unreal-engine

### 2. Replace loose-file traversal with a prebuilt index

RAPID for Skyrim intercepts loose-file traversal, loads an on-disk cache, and injects cached entries into the engine's resource registration flow. Its key ideas are offline indexing, a narrow engine interception point, one-time cache loading, diagnostics, and native fallback when the cache is invalid.

Applied to TS4 Accelerator:

- the NTFS journal certificate removes unchanged 10,000-file discovery;
- the compiled resource snapshot provides the future registration input;
- the physical shadow remains the verified fallback;
- direct registration remains staged until TS4 callsites and object layouts are proven for each executable pair.

Source: https://github.com/raziell74/rapid

### 3. Reduce files and metadata before runtime

Modern loaders commonly group assets into archives or containers and use compact catalogs to locate them, reducing loose-file opens and repeated metadata traversal. Unity's AssetBundles group runtime assets into archives, while Addressables builds a catalog that maps asset keys to physical locations. TS4 Accelerator follows the same broad pattern through deterministic generated DBPF packages plus a sealed TGI catalog, while preserving exact override winners and passthrough for unsafe inputs.

Applied in v8.3:

- generated indexes now use DBPF constant type, group, and instance-high fields whenever every entry permits it;
- only metadata bytes are removed; compressed payload bytes and TGI winners remain exact;
- the shard format version and per-unit hash domain are bumped, and cross-version physical-output reuse is explicitly forbidden.

Sources:

- https://docs.unity3d.com/6000.0/Documentation/Manual/assetbundles-section.html
- https://docs.unity3d.com/Packages/com.unity.addressables@2.0/manual/build-content-catalogs.html

### 4. Measure the actual launch rather than infer success

The Skyrim Load Time Profiler records concrete startup phases and exports machine-readable traces. Successful performance work requires paired measurements, not a faster-looking preparation log.

Applied in v8.3:

- every launch writes `state/last-launch-preparation.json`;
- `scripts/benchmark-launch.ps1` rotates baseline, accelerated-observe, and accelerated-normalize runs;
- the benchmark records median process-start-to-interactive-menu time;
- the benchmark hashes the real Mods tree before and after by default;
- CSV and JSON results record whether cache-bypass flags were actually observed, normalized, or retried.

Source: https://github.com/QTR-Modding/SKSELoadTimeProfiler

### 5. Use the Windows cache deliberately and narrowly

Microsoft documents that `FILE_FLAG_NO_BUFFERING` disables normal system file caching and imposes alignment requirements. `FILE_FLAG_WRITE_THROUGH` changes write behavior. For immutable generated packages opened read-only, those flags may bypass useful caching or carry write semantics that do not help that read. That is a hypothesis to measure, not a default assumption.

Applied in v8.3:

- normalization is limited to accelerator-owned `.package` files;
- the request must be `OPEN_EXISTING` and contain no write, append, delete, ownership, DACL, EA, or attribute-write intent;
- only `FILE_FLAG_NO_BUFFERING` and `FILE_FLAG_WRITE_THROUGH` are removed;
- all sharing, asynchronous, random/sequential, security, and attribute flags are preserved;
- a failed normalized open is immediately retried with the game's exact original flags;
- `off`, `observe`, and `normalize` modes are exposed through `--cache-policy`; `observe` is the safe default, while the three-way benchmark requires a repeatable >=3% normalize-over-observe win with no retry before recommending normalization.

Sources:

- https://learn.microsoft.com/windows/win32/fileio/file-buffering
- https://learn.microsoft.com/windows/win32/api/fileapi/nf-fileapi-createfilew


### Process priority and power policy

Windows combines process priority class with per-thread priority and already applies dynamic boosts to foreground and newly unblocked work. Raising the entire TS4 process to Above Normal does not eliminate package parsing or I/O, and overriding system-managed power policy for the whole gameplay session creates an unrelated behavioral change.

Decision: v8.3 removes the inherited unconditional priority and power-throttling overrides. Any future scheduling experiment must be isolated, timed only to a measured loading phase, and proven through the three-way benchmark plus ETW/WPA evidence.

Sources:

- https://learn.microsoft.com/windows/win32/procthread/scheduling-priorities
- https://learn.microsoft.com/windows/win32/procthread/priority-boosts
- https://learn.microsoft.com/windows/win32/api/processthreadsapi/nf-processthreadsapi-setprocessinformation

## Techniques researched but not enabled

### DirectStorage and BypassIO

DirectStorage is designed for engines that submit many small asset reads through its API. It is not a transparent acceleration switch for an existing game that does not use the API. BypassIO also has filesystem and filter-driver compatibility requirements. Hooking ordinary TS4 reads and translating them speculatively would add more risk than evidence currently supports.

Decision: defer until profiling proves payload I/O, rather than package discovery/index parsing, is the dominant remaining bottleneck and a complete stream-semantic adapter exists. DirectStorage targets engines that deliberately submit queued asset reads, while BypassIO can be vetoed by the filesystem/filter/storage stack; neither is a transparent flag for an unmodified loader.

Sources:

- https://learn.microsoft.com/windows/win32/dstorage/dstorage-portal
- https://learn.microsoft.com/windows-hardware/drivers/ifs/bypassio

### Broad cache-flag modification

A public game “disk cache enabler” project was archived by its author with a notice that it did not work and produced a placebo effect. Therefore v8.3 does not add sequential-scan hints, remove asynchronous flags, or alter arbitrary game files. It ships in observe-only mode by default. The optional narrow read-only generated-package normalization described above is measured separately and records whether it was ever exercised or retried.

### Winner-only resource deletion

Removing overridden resources can reduce metadata further, but special resource classes may depend on enumeration, package identity, or non-obvious side effects. Exact mode remains mandatory until resource-class-specific parity tests prove otherwise.

### Persistent decompressed-resource cache

Optimized DEFLATE libraries can be much faster than traditional zlib, but TS4 uses multiple compression methods and private lifetime/ownership rules. No decompressed bytes are substituted until exact decompression callsites, allocators, invalidation keys, and return ownership are verified.

### Direct compiled-map installation

This remains the largest possible startup improvement and is consistent with RAPID and Zen-style designs. It is also the highest-risk layer. It will activate only after a build-specific adapter proves:

- exact executable and Simulation DLL hashes;
- package-registration callsite signatures;
- resource-table structure layout;
- stream ownership and allocator ABI;
- byte-for-byte parity with physical-shadow mode;
- clean fallback before the game thread resumes.

## v8.3 implementation conclusion

v8.3 adds only improvements whose correctness can be independently checked:

1. legal DBPF index compaction;
2. cache-policy observation and fail-safe read-only normalization;
3. structured launch diagnostics;
4. three-way real-game benchmark tooling with source-tree safety auditing;
5. explicit stale-format output-reuse rejection;
6. removal of unmeasured global scheduler overrides;
7. independent compact-index and cache-policy tests.

The project still refuses to claim a real TS4 speedup until the included rotating benchmark records one on the target Windows machine.
