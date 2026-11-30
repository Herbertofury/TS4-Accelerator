# TS4 Package Loading Accelerator - Hard Execution Plan

## Mission

Build a Windows-only Sims 4 package accelerator that attacks the real bottleneck: thousands of loose `.package` files causing recursive directory walks, per-file opens, per-package DBPF header/index reads, and repeated small random I/O.

Do not spend effort on `.ts4script`. Do not spend effort on DX9. Do not make a generic mod manager. Build a package-load compiler and runtime accelerator.

## Prime Conclusion

The highest-confidence speedup is not to make TS4's existing package loader magically multithreaded. The highest-confidence speedup is to prevent TS4 from seeing the raw Mods tree.

Force this shape:

```text
real user Mods tree:        5,000 to 50,000 loose .package files
TS4 visible Mods tree:      8 to 64 optimized shadow .package shards
runtime package I/O:        memory-mapped, prefetched, optionally memcpy-served
real source Mods library:   untouched
```

This eliminates work rather than merely moving it around.

## Non-Negotiables

1. Package-only focus.
2. DX11/FPB path only.
3. No destructive merge of the user's real Mods folder.
4. No reliance on manual debugger attach.
5. No kernel driver for v1.
6. No TS4 script-mod optimization work unless package loading is already solved.
7. No benchmark matrix as a prerequisite. Implement speed paths first. Keep only sanity counters to prove the accelerator is active.
8. Every optimization must have a hard kill switch.

## Why This Will Actually Move The Needle

### Work removed

Raw TS4 startup with a large Mods folder does roughly this:

```text
for each Resource.cfg pattern:
  enumerate matching directories
  for each package file:
    open package
    read DBPF header
    seek/read DBPF index
    parse resource entries
    add resources to global resource map
```

The accelerator must convert this to:

```text
open 8 to 64 shadow packages
read contiguous front-loaded DBPF indexes
use warm OS page cache or in-process memory maps
load only effective resources where safe
```

This is guaranteed lower work for the package loader because O(number_of_user_packages) file opens and index seeks become O(number_of_shadow_shards).

## Confirmed Inputs

### Public facts

- TS4 `.package` files are DBPF containers.
- DBPF files have a header, resource data, and a resource index; the index can be stored anywhere after the header.
- DBPF resources may be uncompressed or compressed, with zlib listed as the most common compression type.
- Resource.cfg controls which `.package` files TS4 loads from the Mods directory.
- Resource.cfg can contain multiple `PackedFile` patterns and priorities.
- Merged packages are known in the community to reduce the number of opened files, but destructive user-facing merges are a maintenance and compatibility problem.
- A public TS4 utility already demonstrates the viability of redirecting the game's Documents folder by hooking `SHGetFolderPathW`.
- Recent Bethesda performance mods prove a useful pattern: replace old zlib paths with libdeflate/zlib-ng, memory-map cached archive data, and persist decompressed cache entries.

### Local facts from uploaded Bin.zip

The uploaded binaries support the package-only attack path:

- `Simulation_x64.dll` and `Simulation_x64_fpb.dll` import `CreateFileW`, `ReadFile`, `FindFirstFileW`, `FindNextFileW`, `GetFileAttributesExW`, `SetFilePointer`, and `SetFilePointerEx`.
- `Simulation_x64.dll` and `Simulation_x64_fpb.dll` contain `DBPF`, `PackedFile`, `EACore/ResourceMan/PackedFile/IndexPair`, and `ResourceLoad/PackedFile/IndexImage` strings.
- `Simulation_x64.dll` and `Simulation_x64_fpb.dll` contain embedded `inflate 1.2.7` and `deflate 1.2.7` strings.
- The FPB executable and FPB simulation DLL exist, so the launcher must target the DX11/FPB path.

## Architecture

```text
launcher.exe
  -> builds/updates shadow package store
  -> builds shadow user data folder
  -> starts TS4_x64_fpb.exe suspended
  -> injects ts4accel_runtime.dll
  -> resumes TS4

shadow user data folder
  Electronic Arts/The Sims 4/
    Options.ini               copied from real profile with FPB/DX11 package-safe settings
    Saves/                    junction to real Saves
    Tray/                     junction to real Tray
    Mods/
      Resource.cfg            accelerator-owned
      Accel/
        _ts4accel_000.package
        _ts4accel_001.package
        ...

ts4accel_runtime.dll
  -> redirects Documents path requests to the shadow user data root
  -> prewarms shadow package indexes/data
  -> memory-maps shadow package shards
  -> optionally serves shadow package ReadFile calls from memory
  -> optionally interposes zlib inflate paths after the package path is solved
```

## Required Tech Stack

### Launcher / compiler

Use Rust.

Required crates:

```text
clap
serde
serde_json
tracing
tracing-subscriber
rayon
jwalk
memmap2
rusqlite
xxhash-rust
windows
anyhow
thiserror
```

Optional crates:

```text
binrw
zerocopy
camino
notify
```

### Runtime DLL

Use C++23.

Required libraries:

```text
MinHook or PolyHook2
Detours only if preferred for process injection
mimalloc optional
libdeflate
zlib-ng
```

### Package writer

Preferred day-1 options:

1. Implement a minimal DBPF 2.1 reader/writer in Rust.
2. Use LlamaLogic.Packages from a .NET helper if a fast DBPF writer is needed immediately.
3. Use existing TS4 DBPF readers only as format references, not as the final hot path if they are too slow.

## Core Speed Path A - Shadow User Data Redirect

### Goal

Make TS4 load a synthetic fast profile whose Mods folder contains only accelerator output.

### Why this matters

If TS4 is allowed to see the user's real Mods tree, it will still spend time enumerating and opening thousands of files. Do not optimize that path first. Hide it.

### Implementation

1. Locate real user folder:

```text
%USERPROFILE%\Documents\Electronic Arts\The Sims 4
```

2. Create accelerator profile:

```text
%LOCALAPPDATA%\TS4Accelerator\Profiles\<profile_hash>\Documents\Electronic Arts\The Sims 4
```

3. Inside the accelerator profile:

```text
Saves     -> junction to real Saves
Tray      -> junction to real Tray
Screenshots -> junction or normal folder
Mods      -> accelerator-owned physical folder
Options.ini -> copied from real profile, then accelerator-safe edits applied
```

4. Inject runtime DLL before TS4 reads the Documents path.

5. Hook all of these in the game process:

```text
SHGetFolderPathW
SHGetKnownFolderPath
SHGetSpecialFolderPathW
```

6. Return the accelerator profile's `Documents` path only for TS4. Do not globally alter Windows known folders.

7. Fallback if path hooks miss a call:

```text
CreateFileW
FindFirstFileW
FindFirstFileExW
GetFileAttributesExW
```

For any path under the real `Documents\Electronic Arts\The Sims 4`, rewrite it to the accelerator profile path.

### Hard acceptance checks

- TS4 loads the accelerator profile.
- The real Mods folder is not enumerated by TS4.
- The game sees only `Mods\Resource.cfg` and `Mods\Accel\_ts4accel_*.package` for package loading.
- Saves and Tray still resolve to the user's real content.

## Core Speed Path B - Accelerator Resource.cfg

### Goal

Remove recursive wildcard scans.

### Output Resource.cfg

Use the smallest possible Resource.cfg:

```text
Priority 500
PackedFile Accel/*.package
```

If exact package lines work reliably in the current TS4 build, prefer exact lines:

```text
Priority 500
PackedFile Accel/_ts4accel_000.package
PackedFile Accel/_ts4accel_001.package
PackedFile Accel/_ts4accel_002.package
```

Exact lines are preferred because they may avoid wildcard directory enumeration entirely. If TS4 still internally calls FindFirstFile on exact patterns, the count is still only the shard count.

### Forbidden

Do not leave these recursive patterns in the accelerator profile:

```text
PackedFile *.package
PackedFile */*.package
PackedFile */*/*.package
PackedFile */*/*/*.package
PackedFile */*/*/*/*.package
PackedFile */*/*/*/*/*.package
```

Those patterns are the file-count trap.

## Core Speed Path C - Shadow DBPF Shard Compiler

### Goal

Compile thousands of source packages into a small number of DBPF packages that TS4 can load normally.

### Input

- Real `Mods` directory.
- Real `Resource.cfg`.
- All `.package` files matched by the real Resource.cfg.

### Output

```text
%LOCALAPPDATA%\TS4Accelerator\Cache\<mods_hash>\Accel\_ts4accel_000.package
%LOCALAPPDATA%\TS4Accelerator\Cache\<mods_hash>\Accel\_ts4accel_001.package
...
manifest.sqlite
load_order.csv
conflicts.json
compile_report.json
```

### Scanner rules

1. Parse Resource.cfg.
2. Expand `PackedFile` patterns.
3. Preserve priority blocks.
4. Within a priority block, sort matched files case-insensitively by normalized relative path unless reverse engineering proves TS4 uses a different ordering.
5. Record exact source order in `load_order.csv`.
6. Use parallel directory scan outside TS4:

```text
jwalk/rayon for recursive scan
FindFirstFileExW with FindExInfoBasic and FIND_FIRST_EX_LARGE_FETCH for Windows-native fallback
```

### DBPF parse rules

For every source package, in parallel:

1. Memory-map the file read-only.
2. Validate `DBPF` magic.
3. Read header.
4. Read index offset and index size.
5. Parse all index entries.
6. Record each resource:

```text
source_package_id
source_relative_path
source_load_index
resource_type
resource_group
resource_instance_hi
resource_instance_lo
source_offset
compressed_size
uncompressed_size
compression_type
committed
source_crc_or_xxh3
```

Do not decompress resource payloads during the default compile path.

### Conflict and override handling

Build a resource key graph:

```text
key = (type, group, instance_hi, instance_lo)
contributors = [source entries in load order]
winning_entry = first contributor by TS4 Windows load precedence
```

Modes:

#### Aggressive mode

Include only `winning_entry` for duplicate keys.

This removes resources that cannot win at runtime and reduces bytes, index entries, parse cost, and future decompression work.

#### Strict mode

Keep duplicate chains in separate ordered override shards.

Use this if aggressive mode breaks a specific mod set.

#### Hybrid default

- Use aggressive mode for exact duplicate resource payloads.
- Use strict mode for duplicate keys with different payload bytes until enough compatibility data exists.

### Shard layout

For every output shard:

```text
DBPF header
DBPF index immediately after header
hot resource data
cold resource data
padding/alignment as needed
```

The DBPF index can be placed anywhere after the header, so put it at the front to make TS4's startup index read contiguous.

### Shard grouping

Do not create one giant package by default. Create 8 to 64 shards.

Default shard policy:

```text
00_override_strict.package    duplicate/override-sensitive resources
10_tuning.package             XML/tuning/data resources
20_cas.package                CAS part and CAS-adjacent resources
30_buildbuy.package           objects/catalog/build-buy resources
40_text_stbl.package          STBL/string resources
50_images.package             thumbnails/icons/textures if safe
60_meshes.package             geometry/mesh resources
90_misc.package               unknown or mixed resources
```

If resource type classification is unknown, use size-based shards:

```text
small_hot_000.package
small_hot_001.package
large_cold_000.package
large_cold_001.package
```

### Index minimization

Exploit DBPF index constants.

If a shard mostly contains the same resource type or group, emit an index header with constant type/group/instance-extension fields where legal. This shrinks the index and reduces startup parse bytes.

### Compression policy

Day 1:

- Preserve each source resource's compressed bytes and compression metadata exactly.
- Do not recompress.
- Do not change Maxis internal compression.

Day 2 aggressive:

- For zlib resources proven hot, store decompressed bytes as DBPF uncompressed resources if TS4 accepts that resource type uncompressed.
- For resources that must remain zlib, recompress with zlib-ng/libdeflate only if byte compatibility is irrelevant and TS4 accepts the output.
- Never transform internal compression unless a dedicated decoder/encoder exists and round-trip tests pass.

## Core Speed Path D - Startup Prewarm And Parallel Read Forcing

### Goal

Force parallel reads without requiring TS4's loader to become thread-safe.

### Implementation

Before resuming TS4 or immediately after DLL injection:

1. Open all `_ts4accel_*.package` shards.
2. Create file mappings for all shards.
3. Map header + index ranges for every shard.
4. Call `PrefetchVirtualMemory` on:

```text
all DBPF headers
all DBPF indexes
first N MiB of hot shards
historically hot resource ranges if prior run data exists
```

5. On Windows 11 21H2+ use I/O rings for fallback raw reads if memory mapping cannot be used.
6. Keep mapped views alive through startup.

### Why this is the right parallelization

The game may still call synchronous `ReadFile`, but the data is already in the OS page cache and/or mapped in the accelerator process. The expensive disk work happens in parallel before TS4 blocks on it.

### Runtime hooks

Track shadow package handles by hooking:

```text
CreateFileW
CloseHandle
SetFilePointer
SetFilePointerEx
GetFileSize
GetFileSizeEx
ReadFile
```

For handles that belong to `_ts4accel_*.package`:

1. If the read is synchronous and within a mapped range, satisfy it by `memcpy` from the mapped view.
2. Advance the per-handle virtual file pointer exactly as Windows would.
3. If the read is overlapped, fallback to the original `ReadFile` until overlapped emulation is implemented.
4. If anything is uncertain, fallback to the original API.

This is the TS4 version of the memory-mapped archive-read pattern used by recent Bethesda loading accelerators.

## Core Speed Path E - Static zlib Interposer

### Goal

Replace old embedded zlib inflate paths only after the package shard path is working.

### Evidence

Uploaded TS4 FPB binaries contain embedded zlib 1.2.7 inflate/deflate strings.

### Implementation

1. Use Ghidra to find xrefs to:

```text
inflate 1.2.7 Copyright 1995-2012 Mark Adler
deflate 1.2.7 Copyright 1995-2012 Jean-loup Gailly and Mark Adler
```

2. Identify call sites that decompress DBPF resources.
3. Split by mode:

```text
one-shot zlib payload -> libdeflate
streaming inflate -> zlib-ng compatibility path
```

4. Install detours by versioned signature scan.
5. Add passthrough mode.
6. Add stats counters only; do not block shipping on benchmark suites.

### Rule

Do not begin here. If TS4 still opens 20,000 packages, faster zlib will not fix the primary problem.

## Core Speed Path F - Engine Index Bypass

### Goal

Skip TS4's DBPF index parsing path for shadow packages.

### Evidence

`Simulation_x64.dll` contains strings that strongly suggest a packed-file index image path:

```text
EACore/ResourceMan/PackedFile/IndexPair
ResourceLoad/PackedFile/IndexImage
```

### Implementation path

1. In Ghidra, locate xrefs to both strings.
2. Identify the function that turns package file index bytes into the engine's index image.
3. Dump the in-memory structure for one small package using x64dbg/WinDbg.
4. Generate a versioned structure description.
5. In the compiler, emit a sidecar binary:

```text
_ts4accel.indeximage
```

6. Runtime DLL intercepts the index-image creation function for shadow packages and returns the prebuilt index image.

### Status

This is high-upside but brittle. It is not day-1 required if the shadow shard compiler is implemented correctly.

## Core Speed Path G - Defender / Antivirus Work Reduction

Do not start by asking users to disable security software.

Instead, reduce scan surface:

```text
thousands of changing .package files -> 8 to 64 stable signed/cache files
```

Optional launcher feature:

- Detect Microsoft Defender with PowerShell/Windows Security APIs.
- Offer to open the Windows Security exclusions UI for the accelerator cache only.
- Never silently add exclusions.

The real win is that the game process no longer opens thousands of third-party package files.

## Day 1 Build Order

### 1. Compiler MVP

Implement:

```text
scan real Mods folder
parse real Resource.cfg
parse package headers and indexes in parallel
build resource key graph
write 8 to 64 shadow DBPF packages
write manifest.sqlite
write accelerator Resource.cfg
```

Must preserve source resource bytes and compression metadata.

### 2. Shadow profile MVP

Implement:

```text
create accelerator Documents profile
junction Saves and Tray
create physical Mods/Accel folder
copy shadow DBPF packages into Mods/Accel
write accelerator Resource.cfg
copy Options.ini from real profile
force DX11/FPB-safe options only if keys are known
```

### 3. Runtime DLL MVP

Implement:

```text
hook SHGetFolderPathW
hook SHGetKnownFolderPath
hook CreateFileW only for fallback path rewrite and logging
prewarm Accel/*.package with CreateFileMappingW + MapViewOfFile + PrefetchVirtualMemory
```

### 4. Launcher MVP

Implement:

```text
find TS4_x64_fpb.exe
build/update shadow profile
CreateProcess suspended
inject runtime DLL
resume process
write launch log
```

### 5. ReadFile mmap serve

Implement only for shadow package handles:

```text
CreateFileW handle tracking
SetFilePointerEx cursor tracking
ReadFile memcpy serve for synchronous reads
fallback on any mismatch
```

### 6. zlib interposer

Implement after the shadow path exists.

## No-Fluff Agent Checklist

The agent must produce these files first:

```text
launcher/src/main.rs
compiler/src/main.rs
compiler/src/dbpf.rs
compiler/src/resource_cfg.rs
compiler/src/shard_writer.rs
runtime/src/dllmain.cpp
runtime/src/path_redirect.cpp
runtime/src/prewarm.cpp
runtime/src/mmap_readfile.cpp
```

The agent must not produce UI first.

The agent must not build a generic mod organizer first.

The agent must not start with DXGI hooks.

The agent must not start with `.ts4script`.

The agent must not wait for profiling before implementing the shadow package compiler.

## Minimal Validation Counters

These are sanity counters, not a benchmark gate:

```text
real_mods_find_calls_by_TS4
real_mods_createfile_calls_by_TS4
shadow_package_count
shadow_package_open_count
shadow_package_readfile_count
mmap_served_read_count
mmap_served_bytes
prefetched_bytes
source_package_count
source_resource_count
shadow_resource_count
collapsed_duplicate_resource_count
```

Required success state for the acceleration path to be considered active:

```text
real_mods_find_calls_by_TS4 == 0
real_mods_createfile_calls_by_TS4 == 0
shadow_package_open_count <= 64
shadow_package_count <= 64
```

## Risk Register

### Risk: load order mismatch

Mitigation:

- Save real load order to CSV.
- Implement strict mode.
- Keep duplicate-key chains split when uncertain.

### Risk: package writer emits invalid DBPF

Mitigation:

- Validate every output package with the compiler's own reader.
- Validate with an independent DBPF library where possible.
- Open the game with a one-resource test package before large compiles.

### Risk: uncompressed resources break a resource type

Mitigation:

- Day 1 preserves compressed bytes exactly.
- Uncompression is opt-in by resource type after smoke tests.

### Risk: Documents path redirect misses a code path

Mitigation:

- Hook known-folder APIs first.
- Hook file APIs as fallback for paths under the real TS4 Documents folder.
- Log every real Mods path access.

### Risk: memory-mapped ReadFile emulation is wrong

Mitigation:

- Only enable for shadow package handles.
- Only enable for synchronous reads.
- Fall back on overlapped I/O, invalid offsets, unknown file pointer state, or handle duplication.

## Strongest Undocumented Move

Collapse the resource graph before TS4 ever starts.

The game ultimately needs the effective resource for each key after load-order resolution. For duplicate resource keys, earlier losers waste index entries, parse time, I/O, and sometimes decompression. The compiler can compute the final winning resource per key and omit dead resources from aggressive-mode shadow shards.

This is more powerful than simple merging because it reduces the work the engine thinks it has to do.

Keep strict mode for compatibility, but default future optimization should move toward effective-resource compilation.

## Source Appendix

- DBPF format and compression types: https://thesims4moddersreference.org/reference/dbpf-format/
- DBPF internal compression: https://thesims4moddersreference.org/reference/internal-compression-dbpf/
- TS4 Resource.cfg behavior: https://direct.modthesims.info/wiki.php?title=Game_Help%3ATS4_CC_Basics
- Documents Override path-hook proof: https://modthesims.info/d/659294/documents-override-windows-only.html
- Fallout 4 Faster Decompression pattern: https://www.nexusmods.com/fallout4/mods/102435
- Skyrim Faster File Copy pattern: https://www.nexusmods.com/skyrimspecialedition/mods/175531
- FindFirstFileEx / large fetch: https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-findfirstfileexa
- PrefetchVirtualMemory: https://learn.microsoft.com/en-us/windows/win32/api/memoryapi/nf-memoryapi-prefetchvirtualmemory
- Windows I/O rings: https://learn.microsoft.com/en-us/windows/win32/api/ioringapi/
- Windows process/thread priority guidance: https://learn.microsoft.com/en-us/windows/win32/procthread/scheduling-priorities
- Process power throttling state: https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/ns-processthreadsapi-process_power_throttling_state
- LlamaLogic.Packages DBPF package library: https://llama-logic.github.io/LlamaLogic/packages/LlamaLogic.Packages.html

---

## Final Hardening Direction

Continue with `TS4_PACKAGE_HOTLOAD_AND_ACCELERATION_FINAL_SPEC.md` as the strict implementation source. The hard plan is now package-only, built around stub DBPF shards, in-process read virtualization, and live hot-stage support.
