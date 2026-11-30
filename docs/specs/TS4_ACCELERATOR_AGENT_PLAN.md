# TS4 ACCELERATOR AGENT PLAN

## Objective

Build a Windows-only, DX11-only accelerator that materially reduces The Sims 4 startup time with large Mods folders and improves runtime smoothness without editing the user’s real mod library in place.

This plan is strict. Follow the execution order exactly.

## Core truth

A universal guarantee is not available before profiling the exact TS4 build, mod set, storage device, and GPU driver stack. The closest thing to a practical guarantee is to attack the parts of the path that are deterministic and externalized:

1. file count and directory enumeration cost
2. file layout and seek behavior
3. DBPF decompression cost
4. `.ts4script` ZIP decompression cost
5. residual DX11 present and pacing overhead

Do not start by patching random internal engine functions. Start by forcing a faster content path.

---

## Verified current facts

### Public facts

- EA moved The Sims 4 forward on a DX11 path on Windows and states that DX11 can improve performance and graphics quality. NVIDIA and AMD users are defaulted toward DX11 in current guidance.
  Source: https://www.ea.com/games/the-sims/the-sims-4/news/update-5-28-2024
  Source: https://forums.ea.com/discussions/the-sims-4-technical-issues-pc-en/directx-11-dx11-for-the-sims-4---a-step-by-step-guide/11811172

- EA’s Memory Boost / FPB path is an official PC performance feature intended to optimize memory usage, reduce lag, improve frame rates, and reduce memory-related crashes.
  Source: https://forums.ea.com/blog/the-sims-game-info-hub-en/memory-boost---step-by-step-guide/12559448
  Source: https://forums.ea.com/blog/the-sims-game-info-hub-en/memory-boost---early-access---faq/12559451

- TS4 `.package` files are DBPF containers. The DBPF layout is header, resource data, and resource index. The reference explicitly notes that the index can technically be stored anywhere after the header. Resources can be compressed using supported compression types.
  Source: https://thesims4moddersreference.org/reference/dbpf-format/

- TS4 also uses a Maxis-specific internal compression format for some package resources, especially STBL text resources.
  Source: https://thesims4moddersreference.org/reference/internal-compression-dbpf/

- `.ts4script` files are renamed ZIP archives containing Python bytecode or related script assets.
  Source: https://thesims4moddersreference.org/reference/file-types/

- Windows ProjFS can project a virtual file hierarchy from a user-mode provider.
  Source: https://learn.microsoft.com/en-us/windows/win32/projfs/projfs-programming-guide

- Windows provides I/O rings and `PrefetchVirtualMemory`, both of which are relevant to aggressive prefetching and warmup.
  Source: https://learn.microsoft.com/en-us/windows/win32/api/ioringapi/
  Source: https://learn.microsoft.com/en-us/windows/win32/api/memoryapi/nf-memoryapi-prefetchvirtualmemory

- PresentMon is a mature ETW-backed graphics telemetry stack for Windows applications.
  Source: https://github.com/GameTechDev/PresentMon

- MinHook and Detours are mature Windows hooking stacks.
  Source: https://github.com/TsudaKageyu/minhook
  Source: https://github.com/microsoft/Detours

- `zlib-ng` and `libdeflate` are both modern, optimized replacements or alternatives for zlib-family decompression.
  Source: https://github.com/zlib-ng/zlib-ng
  Source: https://github.com/ebiggers/libdeflate

- The closest current analogue from Bethesda-land is not “engine rewrite.” It is faster decompression interposition on an engine that still uses zlib 1.2.7.
  Source: https://www.nexusmods.com/fallout4/mods/102435
  Source: https://www.nexusmods.com/skyrimspecialedition/mods/174643

### Facts verified from the uploaded `Bin.zip`

- The current Bin layout includes:
  - `TS4_x64.exe`
  - `TS4_x64_fpb.exe`
  - `Simulation_x64.dll`
  - `Simulation_x64_fpb.dll`
  - `python37_x64.dll`
  - `Bin/res/Shaders_DX11.precomp`

- `Simulation_x64.dll` imports the exact Win32 file APIs that matter for startup tracing:
  - `CreateFileW`
  - `GetFileAttributesExW`
  - `ReadFile`
  - `SetFilePointerEx`
  - `FindNextFileW`
  - `GetQueuedCompletionStatus`
  - `GetQueuedCompletionStatusEx`

- `Simulation_x64.dll` contains strings for:
  - `inflate 1.2.7`
  - `deflate 1.2.7`
  - `ResourceSystem/PackedStream/IndexCompressed`
  - `EACore/ResourceMan/CompressionRefPack`
  - `Time for InitResourceSystem`

- `python37_x64.dll` contains strings for:
  - `zipimport`
  - `zipimporter`
  - `zlib.decompress`
  - `ZipImportError`

These local facts are enough to justify a first implementation aimed at file path cost, DBPF path cost, and optional script ZIP cost.

---

## Highest-confidence acceleration order

### Rank 1: Shadow Mods filesystem with hot-store backing

This is the first build target.

Build a projected Mods filesystem that exposes normal `.package` and `.ts4script` names to the game, but actually serves them from a compact optimized backing store.

#### Why this is first

- It attacks the deterministic startup bottleneck: huge numbers of filesystem operations over thousands of mods.
- It does not require brittle internal engine patches to start delivering value.
- It creates the substrate for every later optimization.

#### Implementation

Build `TS4AccelFS`.

- Preferred backend: ProjFS provider
- Fallback backend: WinFsp-based user-mode filesystem if ProjFS constraints are awkward on the target system
- Real user Mods folder remains untouched
- Game is launched against a projected `Mods` view rooted at a controlled accelerator directory

#### Backing-store design

Create a `hotstore` directory with these components:

- `manifest.sqlite` or `manifest.lmdb`
- `pack_0001.bin`, `pack_0002.bin`, ...
- `shadow_mods/` only for files that must remain one-file-per-mod physically
- `cache/` for decompressed resources and rewritten shadow artifacts

Each virtual `.package` or `.ts4script` file seen by the game maps to one of:

- a byte range inside a large contiguous packfile
- a rewritten shadow file on disk
- the original file as passthrough

#### Rules

- Never overwrite original mods
- Every shadow artifact must be content-addressed and reversible
- Every mapping must be deterministic from manifest state
- Allow per-mod passthrough and per-mod opt-out

#### Expected gain surface

- lower metadata churn
- less random read behavior
- fewer cold seeks
- less NTFS fragmentation exposure
- easier antivirus and cache locality behavior

### Rank 2: Shadow package compiler for `.package`

This is the strongest out-of-box method for TS4 specifically.

Do not destructively merge mods. Compile shadow-optimized DBPF files and expose them through the projected filesystem under the original filenames.

#### Why this is powerful

The DBPF reference explicitly says the index can technically sit anywhere after the header. That means a shadow compiler can rewrite physical layout for faster read patterns while preserving logical content.
Source: https://thesims4moddersreference.org/reference/dbpf-format/

#### Compiler goals

For each original `.package` file, build an optional shadow version that:

1. places the DBPF index immediately after the header
2. reorders resource payloads by startup hotness once telemetry exists
3. aligns important payloads to 64 KiB boundaries
4. strips standard zlib compression from selected hot resources when beneficial
5. preserves resource keys and external behavior exactly
6. preserves or passthroughs Maxis internal text compression until there is a validated rewrite path

#### Practical mode split

- `safe-rewrite`
  Index-first layout only. No codec changes.

- `warm-rewrite`
  Index-first plus resource ordering by observed hotness.

- `turbo-rewrite`
  Index-first plus hot-resource de-zlib for selected resources plus ordering.

#### Hard rule

Do not touch STBL internal compression in v1 unless round-trip tests are bit-for-bit validated and resource consumers are proven compatible.

### Rank 3: Shadow script compiler for `.ts4script`

This is the strongest out-of-box method for script mods.

A `.ts4script` is a renamed ZIP. The goal is not to inject Python first. The goal is to rewrite script archives offline so Python has less decompression work at startup.
Source: https://thesims4moddersreference.org/reference/file-types/

#### Compiler goals

Build a shadow `.ts4script` rewriter that:

1. rewrites ZIP members containing `.pyc` to `STORE` where size tradeoff is acceptable
2. sorts entries so Python hot paths are as contiguous as possible
3. aligns local file headers to favorable boundaries
4. preserves archive semantics and filenames exactly
5. emits the shadow file under the same visible name through the projected filesystem

#### Why this beats premature Python injection

- Much lower compatibility risk
- No need to modify interpreter import semantics at first
- Eliminates decompression work directly if stored entries are used

#### Optional later step

If telemetry proves zipimport remains hot even after shadow rewrite, add an early Python hook to preseed import caches or redirect known archives to an extracted immutable cache directory.

### Rank 4: Runtime DLL for measurement first, patch second

Build `ts4_accel.dll` and inject it at process start.

This DLL has two jobs:

1. collect hard numbers
2. apply a narrow set of validated patches

#### Injection method

Use a launcher that starts the selected TS4 executable suspended, injects the DLL, and resumes.

Preferred launcher stack:

- Rust controller executable
- DLL injection with Detours helper or classic remote-thread `LoadLibraryW`
- internal hooks with MinHook or Detours

#### First hooks

Hook only for logging at first:

- `CreateFileW`
- `GetFileAttributesExW`
- `FindFirstFileExW` if present
- `FindNextFileW`
- `ReadFile`
- `SetFilePointerEx`
- `GetQueuedCompletionStatus`
- `GetQueuedCompletionStatusEx`

Record:

- path
- open count
- total bytes read
- read sizes
- seek count
- time spent per file
- timeline correlation to menu arrival and save load arrival

#### Why this order matters

Do not patch decompression before proving how much of startup is still CPU-bound after the shadow filesystem and shadow-file rewrites.

### Rank 5: Internal decompressor replacement

This is the direct analogue to the Bethesda “Faster Decompression” pattern, adapted to TS4.

The uploaded `Simulation_x64.dll` already exposes zlib 1.2.7 strings, so there is a concrete reason to investigate replacing or interposing the old inflate path. The same binary also exposes RefPack-related strings, which means there are at least two compression families worth tracing locally.

#### Exact plan

1. Use Ghidra to locate the zlib 1.2.7 inflate path in `Simulation_x64.dll`
2. Use Frida or x64dbg to verify it is active during startup with a large mod set
3. Build a pattern-scanned hook that intercepts the game’s standard zlib resource inflate path
4. Replace that path with:
   - `libdeflate` for raw DEFLATE / zlib payloads where compatible
   - `zlib-ng` as the compatibility fallback or drop-in path
5. Add a persistent decompressed resource cache keyed by:
   - original file path
   - file size
   - file mtime
   - codec
   - resource key
   - compressed offset
   - compressed size
   - uncompressed size

#### Cache policy

- content-addressed
- versioned by game build plus accelerator build
- LRU bounded
- invalidated on mod change

#### Hard rule

Do not patch unknown internal compression consumers blindly. Patch standard zlib first. Treat RefPack as a separate workstream with its own golden tests.

### Rank 6: DX11-only runtime improvement work

Do not waste time on DX9.

This project is DX11-only.

#### What DX11 work is actually worth doing

1. confirm current launch target is DX11 path
2. benchmark official FPB on and off
3. hook swap-chain creation and present only for telemetry first
4. measure whether load-screen present pacing, resize behavior, or frame queue depth is a real problem
5. only then consider patching DXGI behavior

#### Worth trying only after earlier wins land

- startup-only present throttling changes if load-screen present spam is measurable
- swap-chain flag experiments if the creation path is easy to hook and stable
- DX11 load-screen frame cap or present suppression if the game is burning CPU/GPU during startup screens

#### Not a day-1 plan

- DX12/Vulkan translation experiments
- allocator replacement across the entire process
- random shader patching
- generic “graphics optimization” folklore

### Rank 7: Optional kernel-grade path later

If user-mode virtualization is not enough, write a minifilter or kernel-level redirector later.

This is not day 1.

---

## What is most likely to deliver the biggest startup win

If the target library is heavily modded, the best severe startup-win path is:

1. projected Mods filesystem
2. shadow `.package` compiler with index-first rewrites
3. shadow `.ts4script` compiler using `STORE` for hot `.pyc`
4. content-addressed decompressed resource cache
5. zlib path interposition in `Simulation_x64.dll`

This combination is stronger than “just inject a faster DLL” because it cuts both file-system overhead and decompression overhead.

---

## What is most likely to deliver the biggest overall runtime smoothness win

If the game is already at main menu or in-world, the most likely improvements are:

1. official FPB path if it helps that hardware and build
2. less decompression work on streamed or lazily-read resources
3. fewer stutters from cold page faults due to prefetch and memory mapping
4. lower render-thread waste during loading screens if present spam is real

Deep simulation speedups are not a day-1 guarantee target. They require hard profiling inside the world simulation and may produce much lower payoff than content-path acceleration.

---

## Day 1 execution order

### Step 0: Build baseline harness

Build a controller that can launch all relevant current binaries from the uploaded Bin layout:

- `TS4_x64.exe`
- `TS4_x64_fpb.exe`

For each executable, test at least:

- cold boot to main menu
- warm boot to main menu
- cold load into a representative save
- warm load into the same save

Record:

- wall clock
- file-op totals
- bytes read
- time inside file APIs
- time inside decompression hooks once added
- PresentMon metrics during load and in-world

### Step 1: Implement metrics-only DLL

Do not patch behavior yet.

Build a metrics DLL that logs:

- startup timeline
- file API timings
- candidate internal decompressor call counts
- zipimport activity if instrumentable without breakage

### Step 2: Build `TS4AccelFS`

Implement projected Mods view with passthrough backing first.

Goal: prove the filesystem control layer works safely before any rewrite logic exists.

### Step 3: Add shadow `.ts4script` rewrites

Implement the ZIP shadow compiler before `.package` turbo rewrites because it is simpler and lower risk.

Modes:

- passthrough
- store-only rewrite
- sorted store-only rewrite

### Step 4: Add safe `.package` rewrites

Implement `safe-rewrite` first:

- parse DBPF
- rebuild file with header then index then original resource payloads
- verify resource keys and content hashes

### Step 5: Add hotness learning

Use metrics to learn:

- most-opened packages
- most-read resource ranges
- highest decompression-cost resources

Then feed that back into the shadow compiler.

### Step 6: Add decompressor interposition

Only now patch standard zlib path inside `Simulation_x64.dll`.

### Step 7: Add warmup

When the user launches the game through the accelerator, do all of the following before resume:

- map the hottest packfiles or shadow files
- call `PrefetchVirtualMemory` on the hottest mapped ranges
- optionally prewarm backing-store file handles using I/O rings

### Step 8: Evaluate DX11 present path

Only after Steps 1 through 7 are complete, inspect DX11 present behavior and load-screen pacing.

---

## Reverse engineering toolchain

Use this stack.

### Static analysis

- Ghidra
  https://github.com/NationalSecurityAgency/ghidra

### Dynamic analysis

- x64dbg
  https://x64dbg.com/
- Frida
  https://frida.re/docs/home/

### Hooking

- MinHook
  https://github.com/TsudaKageyu/minhook
- Detours
  https://github.com/microsoft/Detours

### Telemetry

- PresentMon
  https://github.com/GameTechDev/PresentMon
- WPA / WPR
  Windows Performance Toolkit
- Tracy
  https://github.com/wolfpld/tracy

### Compression

- zlib-ng
  https://github.com/zlib-ng/zlib-ng
- libdeflate
  https://github.com/ebiggers/libdeflate

### Filesystem virtualization

- ProjFS
  https://learn.microsoft.com/en-us/windows/win32/projfs/projfs-programming-guide
- WinFsp
  https://winfsp.dev/

---

## Exact repo layout

```text
/ts4-accelerator
  /controller-rs
  /ts4_accel_dll
  /ts4_accelfs
  /shadow_compiler
  /bench
  /docs
  /third_party
```

### `controller-rs`

Responsibilities:

- detect TS4 build and FPB build
- choose executable
- launch suspended
- inject DLL
- mount projected Mods view
- manage benchmark runs
- export result CSV and JSON

Suggested stack:

- Rust stable
- `windows` crate
- SQLite or LMDB
- NativeAOT sidecar is optional, not required

### `ts4_accel_dll`

Responsibilities:

- logging hooks
- internal decompressor hook later
- optional DXGI telemetry hooks
- shared-memory or ring-buffer log emission

Suggested stack:

- C++23
- MinHook or Detours
- Tracy optional compile flag

### `ts4_accelfs`

Responsibilities:

- projected Mods tree
- path mapping
- packfile-backed virtual files
- shadow artifact routing

Suggested stack:

- C# on .NET 8 with ProjFS Managed API if fast iteration matters
- or Rust if a single-language stack is preferred

### `shadow_compiler`

Responsibilities:

- parse DBPF
- parse ZIP / `.ts4script`
- emit shadow artifacts
- verify integrity
- compute content hashes
- produce hotness-aware rewrites

Suggested stack:

- Rust preferred for parser performance and safety
- use C/C++ sidecar only if a library integration makes sense

---

## Strict rules for the shadow compiler

### `.package`

- preserve original visible filename
- preserve resource keys exactly
- preserve byte-identical resource payloads in `safe-rewrite`
- verify every rebuilt package by re-reading and comparing index metadata
- do not co-mingle unrelated creators’ content into a destructive merged artifact
- do not touch STBL internal compression in v1

### `.ts4script`

- preserve archive structure and import-visible filenames
- prefer `STORE` for hot `.pyc` members where size growth is acceptable
- keep a passthrough mode for compatibility failures

### General

- original mods are immutable inputs
- shadow artifacts are disposable outputs
- every artifact is reproducible from manifest state
- everything is reversible by unmounting the projected view

---

## What not to do first

Do not spend day 1 on any of the following:

- DX9
- DX12 conversion
- Vulkan wrappers
- full-process allocator replacement
- anti-lag placebo tweaks
- destructive merging of the user’s mod library
- hand-patching unknown simulation internals before traces exist
- texture or shader folklore unrelated to measured hotspots

---

## Benchmark protocol

### Matrix

Run each scenario at least 5 times cold and 5 times warm:

- vanilla no mods
- heavy mods passthrough projected filesystem
- heavy mods plus shadow `.ts4script`
- heavy mods plus shadow `.package` safe-rewrite
- heavy mods plus hot-aware rewrite
- heavy mods plus zlib interposer
- heavy mods plus FPB executable

### Primary metrics

- time to main menu
- time from main menu to loaded save
- total file opens
- total file enumeration count
- total bytes read
- total decompressor calls
- time spent in decompressor
- present stats during loading
- stutter count and long-frame count in-world

### Success gates

Minimum bar for keeping a feature:

- startup improvement greater than 10 percent on the heavy-mod scenario, or
- measurable reduction in decompressor time greater than 20 percent, or
- measurable reduction in long frames after load greater than 15 percent

If a feature misses these bars or causes compatibility failures, disable it by default.

---

## First signatures and targets to reverse

### `Simulation_x64.dll`

Prioritize these areas:

- zlib 1.2.7 inflate path
- RefPack decode path
- Resource system initialization path
- packed stream index read path

Known local strings worth anchoring off:

- `inflate 1.2.7 Copyright 1995-2012 Mark Adler`
- `deflate 1.2.7 Copyright 1995-2012 Jean-loup Gailly and Mark Adler`
- `ResourceSystem/PackedStream/IndexCompressed`
- `EACore/ResourceMan/CompressionRefPack`
- `Time for InitResourceSystem`

### `python37_x64.dll`

Prioritize only if traces justify it:

- `zipimport`
- `zlib.decompress`
- script archive open and member read path

### DX11 path

Look for:

- swap-chain creation
- present frequency during load screens
- resize and fullscreen transitions

Do not assume DX11 is the dominant startup problem until traces prove it.

---

## Best-method conclusion

The best method is not a single patch.

The best method is a stack:

1. projected Mods filesystem
2. shadow `.package` optimizer with index-first layout and hot-resource ordering
3. shadow `.ts4script` optimizer with `STORE` for hot bytecode members
4. persistent decompressed resource cache
5. targeted zlib interposition inside `Simulation_x64.dll`
6. targeted DX11 telemetry and only then narrow DXGI behavior patches

This is the closest practical path to a severe and repeatable speedup because it attacks the startup path at every level that can be controlled without rewriting the whole engine.

---

## Immediate build checklist

### Build now

- [ ] Rust launcher/controller
- [ ] metrics-only DLL
- [ ] projected Mods filesystem passthrough mode
- [ ] `.ts4script` shadow rewriter in store-only mode
- [ ] `.package` safe-rewrite compiler with index-first layout
- [ ] benchmark harness and result exporter

### Build next

- [ ] hotness learner
- [ ] hotstore packfile format
- [ ] decompressed resource cache
- [ ] zlib interposer for `Simulation_x64.dll`
- [ ] prefetch warmup using mapped ranges and `PrefetchVirtualMemory`

### Build later

- [ ] RefPack acceleration if validated
- [ ] Python import cache redirection if traces justify it
- [ ] DX11 present-path tuning if traces justify it
- [ ] kernel-grade redirector if user-mode virtualization tops out

---

## Final instruction to the agent

Do not chase “engine upgrade” rhetoric directly.

Upgrade the game by surrounding it with a faster content path, a faster archive path, and a measured DX11 path.

That is the highest-probability route to a real speedup on the current TS4 architecture.

## Engine modernization layer

Use `TS4_ENGINE_MODERNIZATION_RUNTIME_BOOST_PLAN.md` as the runtime engine boost extension.

Keep package acceleration as the primary load-time win. Add the engine layer for FPB / DX11 launch enforcement, process power boost, thread scheduling, memory residency, shader prewarm, DXGI frame latency control, present pacing, and safe resource-manager hook research.

Authoritative extension file:

```text
TS4_ENGINE_MODERNIZATION_RUNTIME_BOOST_PLAN.md
```
