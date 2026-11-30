# TS4 Package Acceleration - Alternate Methods Beyond Static Merging

## Mission

Keep the shadow package strategy, but add stronger alternatives that are not just Sims 4 Studio merging with automation.

The target is `.package` loading only. Ignore `.ts4script`, DX9, UI, mod management, and general cleanup.

## Core Answer

A physical merged shadow package is only one backend. The stronger design is a three-backend accelerator:

```text
Backend 1: No-merge manifest accelerator
Backend 2: Virtual DBPF shard accelerator
Backend 3: Physical compacted DBPF shard accelerator
```

The agent must implement them in that order.

Why: static merging copies payload bytes and can require expensive rebuilds. Virtual DBPF shards can make TS4 see a tiny package set while the accelerator serves DBPF bytes from a manifest and content-addressed cache. This gives the speed shape of merging without requiring a full physical merge on every mod change.

## Hard Distinction From Sims 4 Studio Merging

Sims 4 Studio and tools like s4pi-reforged merge `.package` files into merged packages. That reduces file count, but it is still a static output artifact.

The accelerator must be different:

```text
S4S-style merge:
  input packages -> copy payloads into one merged DBPF -> user manually replaces files

TS4Accel virtual compile:
  input packages -> cached DBPF index graph -> virtual shards -> TS4 reads synthesized files
```

The accelerator must avoid full payload copying unless the physical compacted backend is explicitly selected.

## Backend 1 - No-Merge Manifest Accelerator

### Goal

Speed up package loading without merging any packages.

### Use case

This is the safest mode and should be day-1 functional.

### Method

1. Parse the real `Resource.cfg`.
2. Expand all `PackedFile` rules once outside TS4.
3. Build `manifest.sqlite` containing exact package paths, sizes, timestamps, file IDs, DBPF header info, and DBPF index info.
4. Launch TS4 into a shadow profile.
5. Replace recursive `Resource.cfg` with exact file entries, or intercept directory enumeration and answer from the manifest.

### Resource.cfg Exact-List Mode

Generate:

```text
Priority 500
PackedFile Exact/pkg_000001.package
PackedFile Exact/pkg_000002.package
PackedFile Exact/pkg_000003.package
```

Then expose the original packages under `Mods/Exact/` through junctions, hardlinks, or projected placeholders.

This removes recursive wildcard scanning.

### Directory Enumeration Hook Mode

Hook these APIs only for `Mods` package paths:

```text
FindFirstFileW
FindFirstFileExW
FindNextFileW
NtQueryDirectoryFile
NtQueryDirectoryFileEx
GetFileAttributesExW
```

Return manifest entries from memory.

### DBPF Index Cache Mode

Hook these APIs only for package handles:

```text
CreateFileW
ReadFile
SetFilePointer
SetFilePointerEx
CloseHandle
```

For each package handle:

1. Detect reads of the DBPF header and index region.
2. Serve those bytes from `manifest.sqlite` or a mapped sidecar cache.
3. Fall back to the original file for resource payload reads.

### Why This Beats Simple Merging For Day 1

No package payloads are copied.
No compatibility risk from repacking.
No destructive file replacement.
The game still sees ordinary packages.
The biggest immediate costs reduced are recursive enumeration and repeated DBPF index reads.

### Limitation

TS4 may still open many package paths. This is safer but weaker than virtual DBPF shards.

## Backend 2 - Virtual DBPF Shards

### Goal

Give TS4 the loading shape of merged packages without physically merging payload bytes.

### Prime Concept

TS4 sees:

```text
Mods/Accel/_ts4accel_000.package
Mods/Accel/_ts4accel_001.package
...
```

But those files are virtual. Their DBPF header and index bytes are synthesized from the accelerator manifest. Their resource payload byte ranges are served on demand from source packages or a content-addressed chunk store.

This is the strongest alternate to Sims 4 Studio merging.

### Implementation Options

Preferred:

```text
ProjFS provider rooted at shadow Mods/Accel
```

Fallback:

```text
WinFsp filesystem provider
```

Last resort:

```text
physical sparse files plus ReadFile hook for missing ranges
```

### Virtual DBPF File Layout

Each virtual shard is a logical byte-addressable DBPF file:

```text
0x00000000  DBPF header
0x00000100  front-loaded synthetic DBPF index
0x00??????  virtual resource payload ranges
```

The provider must return correct bytes for every range TS4 reads.

### Offset Map

The compiler emits:

```text
virtual_shard_id
virtual_file_size
virtual_range_start
virtual_range_length
source_package_path
source_offset
source_length
compression_type
resource_key
```

Header/index ranges are memory-resident. Payload ranges map to source package byte ranges or content-addressed cache chunks.

### Instant Runtime Merge Behavior

The first full scan builds the DBPF resource graph.
After that, runtime startup does not rebuild from all packages.
On launch:

```text
read manifest.sqlite
materialize virtual DBPF headers and indexes in memory
start ProjFS/WinFsp provider
launch TS4
```

Only changed source packages require DBPF re-parse.
Payload bytes are not copied into a merged package unless the physical backend is selected.

### Why This Can Be Near-Instant After First Run

Use the NTFS USN journal to detect changed files.
For unchanged packages, reuse cached DBPF entry metadata and resource chunk mappings.
For changed packages, parse only that package and update only affected virtual shard indexes.

### Payload Policy

Default:

```text
payload stays in original source package
virtual shard maps reads to source package offset
```

Faster mode:

```text
payload copied once into content-addressed chunk store
virtual shard maps reads to packed chunk offset
```

Max speed mode:

```text
physical compacted DBPF shards generated from chunk store
```

### Critical Compatibility Rule

Virtual shard order must preserve TS4 resource resolution.
If conflict behavior is first-resource-wins, the virtual index must emit the winning entry first and either omit losers in aggressive mode or keep losers in strict ordered shards.

### Read Path

When TS4 reads a virtual shard:

```text
if range is header or index:
  memcpy from memory-resident generated bytes
elif range maps to chunk store:
  read from mapped chunk store
elif range maps to source package:
  read source package range
else:
  return failure and hard-disable accelerator for this run
```

### Why This Is Better Than Static Merge

No full merge write required on every launch.
No manual user replacement.
No destructive Mods folder changes.
Only changed packages are re-indexed.
Resource payload copy is optional.
TS4 still sees a tiny package set.

## Backend 3 - Physical Compacted DBPF Shards

### Goal

Produce maximum runtime speed when the user wants the fastest possible path and accepts an initial compile.

### Method

Use the same manifest and virtual shard plan, but materialize physical DBPF shards:

```text
DBPF header
front-loaded index
hot payloads
cold payloads
```

### Incremental Compaction

Do not rewrite all shards after every mod change.
Use this layout:

```text
base_epoch_000.package
base_epoch_001.package
delta_epoch_042.package
delta_epoch_043.package
```

New or changed resources go into small delta shards.
Old dead resources are ignored by load order/resource graph.
Only compact base shards during explicit maintenance.

### Append-Only Chunk Store

Maintain:

```text
chunks.dat
chunks.idx
manifest.sqlite
```

Each resource payload has:

```text
xxh3_128
source_package_file_id
source_package_usn
source_offset
source_size
chunk_offset
chunk_size
```

If a package is unchanged by USN/file ID/size/hash, never recopy its payload.

### Why This Beats Sims 4 Studio Merge

Static S4S-style merge usually creates a new merged output.
This backend is content-addressed, incremental, and split into base plus delta epochs.
One changed mod should create or update a small delta shard, not rewrite a multi-gigabyte merged package.

## Backend 4 - Engine Index Injection

### Goal

Skip TS4's DBPF index parser for accelerator-controlled packages.

### Status

High-upside research path. Not day-1 required.

### Evidence To Use

Uploaded TS4 binaries contain strings suggesting packed-file index image internals:

```text
EACore/ResourceMan/PackedFile/IndexPair
ResourceLoad/PackedFile/IndexImage
```

### Method

1. Locate xrefs to `PackedFile/IndexPair` and `ResourceLoad/PackedFile/IndexImage` in `Simulation_x64_fpb.dll`.
2. Identify the function that converts DBPF index bytes into the engine's internal index image.
3. Reverse the structure by loading a tiny known package.
4. Emit a prebuilt `_ts4accel.indeximage` sidecar.
5. Hook the index-image builder for `_ts4accel_*.package` only.
6. Return the prebuilt structure without parsing DBPF index bytes.

### Why This Matters

This is the real engine-speed route. It does not just make files faster. It removes work inside the resource manager.

### Risk

Version brittle. Must be guarded by exact binary signature and instant fallback.

## Backend 5 - Original Package Handle Accelerator

### Goal

When the user refuses merging or virtual shards, still reduce load time.

### Method

1. Keep original packages visible.
2. Use manifest-backed enumeration.
3. Pre-open and memory-map likely package index regions inside the runtime DLL.
4. Hook `ReadFile` for DBPF header/index ranges and serve from memory.
5. Use `PrefetchVirtualMemory` for mapped index ranges before TS4 reads them.

### Limitation

Cannot remove the cost of many file opens unless CreateFile is bypassed or the visible package count is reduced.

## Required Incremental Build System

The accelerator must not rescan and remerge everything every launch.

### Change Detection

Use, in order:

```text
NTFS USN journal
file ID
size
timestamp
xxh3_128 hash fallback
```

### Package Cache Key

```text
volume_serial
file_id
last_usn
file_size
mtime_ns
fast_hash
```

### DBPF Entry Cache

For each source package, cache:

```text
package_cache_key
resource_count
index_offset
index_size
resource_entries_blob
source_order_fingerprint
parse_version
```

### Rebuild Rules

```text
unchanged package -> reuse cached DBPF entries
changed package -> reparse only this package
deleted package -> remove entries from resource graph
new package -> parse only this package
Resource.cfg changed -> recompute order, reuse package parses
```

### Shard Update Rules

```text
virtual backend -> regenerate only in-memory virtual indexes
physical backend -> append new/changed resources to delta shard
periodic compaction -> optional, never required for launch
```

## Day-1 Agent Order

### Step 1 - No-Merge Accelerator

Build first:

```text
resource_cfg parser
parallel package discovery
manifest.sqlite
DBPF header/index cache
shadow profile
exact-list Resource.cfg
```

### Step 2 - Runtime Manifest Hooks

Build next:

```text
SHGetFolderPathW redirect
SHGetKnownFolderPath redirect
FindFirstFileExW manifest answer
FindNextFileW manifest answer
CreateFileW package handle tracking
ReadFile header/index cache serve
```

### Step 3 - Virtual DBPF Prototype

Build a single virtual shard containing 3 known packages.
Use ProjFS or WinFsp.
Make TS4 load it as a normal package.
Do not copy payloads. Map payload ranges to source packages.

### Step 4 - Virtual DBPF Production

Scale to 8 to 64 virtual shards.
Add strict load-order preservation.
Add duplicate-resource policy.
Add content-addressed chunk store.

### Step 5 - Physical Compacted Backend

Materialize shards only after virtual mode works.
Use base plus delta epochs.

### Step 6 - Engine Index Injection

Reverse and bypass internal index image creation only after virtual/physical shard modes are working.

## Strict Technical Priorities

1. Remove recursive wildcard enumeration.
2. Remove per-launch package index reads.
3. Reduce visible package count without requiring physical payload copy.
4. Keep unchanged package metadata cached forever until USN/file ID says changed.
5. Make payload copy optional.
6. Use physical DBPF shards only as max-speed backend.
7. Hook engine index parser only as high-risk upside path.

## Stop Doing

Do not sell physical merging as the only innovation.
Do not copy every payload every launch.
Do not rebuild one huge merged package after a single mod changes.
Do not rely on timestamp-only cache invalidation.
Do not leave recursive Resource.cfg patterns in the accelerator profile.
Do not optimize scripts.
Do not start with DXGI.

## Source Appendix

- s4pi-reforged fast threaded Sims 4 package merging reference: https://github.com/HrBingR/s4pi-reforged
- DBPF format reference: https://thesims4moddersreference.org/reference/dbpf-format/
- TS4 Resource.cfg nested-folder behavior reference: https://thesimsresource.zendesk.com/hc/en-us/articles/31361444145683-The-Sims-4-resource-cfg-File
- TS4 resource load-order experiment: https://modthesims.info/t/604303
- Windows USN journal reference: https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/fsutil-usn
- Windows ProjFS provider reference: https://learn.microsoft.com/en-us/windows/win32/projfs/projfs-programming-guide
- Windows PrefetchVirtualMemory reference: https://learn.microsoft.com/en-us/windows/win32/api/memoryapi/nf-memoryapi-prefetchvirtualmemory
- Windows I/O rings read reference: https://learn.microsoft.com/en-us/windows/win32/api/ioringapi/nf-ioringapi-buildioringreadfile

---

## Final Alternate Selected

The chosen alternate is the `TS4 Live Package Bus` in `TS4_PACKAGE_HOTLOAD_AND_ACCELERATION_FINAL_SPEC.md`.

It differs from static merging and pure virtual filesystems by using:

```text
real package files as source of truth
cached DBPF resource graph
small stable accelerator package list
NTFS stub package files
in-process read virtualization
reserved hot shards for newly dropped packages
safe-boundary reload bridge
```
