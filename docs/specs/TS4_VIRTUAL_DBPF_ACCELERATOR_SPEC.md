# TS4 Virtual DBPF Package Accelerator - Failure-Resistant Implementation Spec

## One-Sentence Answer

Yes. The virtual DBPF plan is correct: keep every real `.package` file separate and editable, compile a cached resource manifest, then expose a tiny synthetic package set to TS4 so the game loads fast while fixes still apply to the original files.

## Non-Negotiable Goal

Make TS4 stop paying the startup cost of thousands of loose packages without destroying the user's real Mods folder and without requiring full remerge after every mod update.

The accelerator must preserve this property:

```text
User edits, replaces, deletes, or fixes original .package files.
Accelerator detects only changed files.
Accelerator updates manifest and virtual shard indexes.
TS4 sees optimized synthetic .package files.
Original files remain the source of truth.
```

## What This Is Not

Do not build a normal merge tool.
Do not force users to replace their real Mods folder.
Do not make TS4 Studio-style merged output the core mode.
Do not copy every payload byte on every launch.
Do not assume duplicate resource handling is safe.
Do not optimize `.ts4script` in this track.
Do not focus on DX9 or generic graphics tweaks.

## Core Strategy

Build four layers:

```text
Layer 1: Source watcher and manifest compiler
Layer 2: Compatibility compiler and load-order model
Layer 3: Virtual DBPF shard filesystem
Layer 4: TS4 launch redirect and runtime prewarm
```

The first full run parses every package. Later runs only parse changed packages and rebuild affected virtual indexes.

## Strongest Backend Choice

Use WinFsp as the primary virtual filesystem backend.
Use ProjFS as a fallback backend.
Use physical compacted shards as an optional max-speed backend, not as the default.

Reason:

```text
WinFsp primary:
  best for a true byte-range virtual filesystem where reads can be served from source offsets or memory buffers

ProjFS fallback:
  good for projected directory/file views and placeholder hydration, but can materialize file data into the virtualization root

Physical shards fallback:
  fastest once built, but closest to normal merging and costs more rebuild work
```

## Research Anchors

- TS4 packages are DBPF containers: header, resource data, and a resource index; the index can be stored anywhere after the header.
- DBPF resources are identified by resource keys and may be compressed.
- TS4 `Resource.cfg` controls which `.package` files are loaded from Mods.
- Common TS4 `Resource.cfg` patterns recurse into subfolders and can produce thousands of candidate package files.
- WinFsp exists specifically to implement custom Windows file systems in user mode.
- ProjFS can project hierarchical backing data into the normal Windows filesystem.
- NTFS USN journals can be used to detect changed files without full rescans.
- `PrefetchVirtualMemory` can issue larger concurrent I/O for ranges that will soon be accessed.

## Required Guarantee

The project must guarantee less package-loader work, not a universal percentage speedup.

Guaranteed work reduction means:

```text
Before:
  TS4 enumerates thousands of .package paths
  TS4 opens thousands of package files
  TS4 reads thousands of DBPF headers
  TS4 seeks to thousands of DBPF indexes

After:
  TS4 sees 8 to 64 synthetic package files
  TS4 opens 8 to 64 package files
  TS4 reads 8 to 64 front-loaded DBPF indexes
  accelerator serves those bytes from memory, mapped files, or source offsets
```

Do not promise a universal load time number. Do enforce the structural reduction above.

## Architecture

```text
real Mods folder
  package_a.package
  package_b.package
  package_c.package
  ...

accel state folder
  manifest.sqlite
  resource_graph.bin
  virtual_shards/
    shard_table.bin
    shard_000.index.bin
    shard_001.index.bin
  cache/
    chunk_store/
    decompressed_hot/

shadow TS4 profile
  Electronic Arts/The Sims 4/
    Options.ini
    Saves -> junction to real Saves
    Tray -> junction to real Tray
    Mods/
      Resource.cfg
      Accel/
        _ts4accel_000.package
        _ts4accel_001.package
        ...
      Passthrough/
        unsafe_000001.package
        unsafe_000002.package
```

## Launch Flow

```text
1. launcher starts
2. launcher reads accelerator config
3. launcher checks USN journal and fallback file fingerprints
4. launcher reparses changed packages only
5. launcher updates manifest.sqlite
6. launcher runs compatibility compiler
7. launcher materializes virtual shard headers and indexes in RAM
8. launcher starts WinFsp provider
9. launcher creates shadow TS4 profile
10. launcher writes accelerator-owned Resource.cfg
11. launcher starts TS4_x64_fpb.exe suspended
12. launcher injects tiny redirect/prewarm DLL
13. DLL redirects Documents path to shadow profile
14. DLL prewarms virtual shard header and index ranges
15. launcher resumes TS4
16. TS4 loads a tiny virtual package set
```

## Source Of Truth Rule

The real Mods folder is always authoritative.

The accelerator may cache metadata, resource graphs, indexes, chunks, and optional decompressed payloads. It must never treat a generated shard as authoritative.

If a source package changes, the derived manifest records for that package are invalid.

## Data Model

### packages

```sql
CREATE TABLE packages (
  package_id INTEGER PRIMARY KEY,
  canonical_path TEXT NOT NULL UNIQUE,
  display_path TEXT NOT NULL,
  file_reference_number INTEGER,
  volume_serial INTEGER,
  size_bytes INTEGER NOT NULL,
  mtime_ns INTEGER NOT NULL,
  creation_time_ns INTEGER,
  usn INTEGER,
  fast_hash64 TEXT NOT NULL,
  strong_hash256 TEXT,
  resource_cfg_priority INTEGER NOT NULL,
  resource_cfg_rule TEXT NOT NULL,
  original_load_seq INTEGER NOT NULL,
  parse_status TEXT NOT NULL,
  safety_class TEXT NOT NULL,
  last_error TEXT
);
```

### resources

```sql
CREATE TABLE resources (
  resource_id INTEGER PRIMARY KEY,
  package_id INTEGER NOT NULL,
  source_entry_index INTEGER NOT NULL,
  type_id TEXT NOT NULL,
  group_id TEXT NOT NULL,
  instance_id TEXT NOT NULL,
  tgi TEXT NOT NULL,
  source_offset INTEGER NOT NULL,
  stored_size INTEGER NOT NULL,
  decompressed_size INTEGER,
  compression_type INTEGER,
  flags INTEGER,
  original_load_seq INTEGER NOT NULL,
  tgi_rank INTEGER NOT NULL,
  is_effective_winner INTEGER NOT NULL,
  virtual_policy TEXT NOT NULL,
  FOREIGN KEY(package_id) REFERENCES packages(package_id)
);
```

### virtual_shards

```sql
CREATE TABLE virtual_shards (
  shard_id INTEGER PRIMARY KEY,
  shard_name TEXT NOT NULL UNIQUE,
  virtual_size INTEGER NOT NULL,
  mode TEXT NOT NULL,
  resource_count INTEGER NOT NULL,
  conflict_policy TEXT NOT NULL,
  index_hash TEXT NOT NULL
);
```

### virtual_ranges

```sql
CREATE TABLE virtual_ranges (
  shard_id INTEGER NOT NULL,
  virtual_offset INTEGER NOT NULL,
  virtual_length INTEGER NOT NULL,
  range_kind TEXT NOT NULL,
  source_package_id INTEGER,
  source_offset INTEGER,
  source_length INTEGER,
  memory_blob_id TEXT,
  resource_id INTEGER,
  PRIMARY KEY(shard_id, virtual_offset)
);
```

Range kinds:

```text
header
index
source_payload
cache_payload
decompressed_payload
zero_pad
```

## Compatibility Compiler

### Primary Risk

The biggest risk is not whether the virtual filesystem can serve bytes. The biggest risk is changing TS4 override behavior.

The compiler must model load order before it collapses anything.

### Load Order Model

For every package, compute:

```text
resource_cfg_priority
resource_cfg_rule_index
folder_depth
case-insensitive path sort key
file name sort key
original_load_seq
```

Use the exact real Mods folder expansion as the truth source. Do not guess from UI order.

### Resource Conflict Model

For every TGI key:

```text
conflict_chain = resources sorted by original_load_seq
winner = first resource in conflict_chain according to modeled TS4 Windows load order
```

### Safety Classes

```text
SAFE_UNIQUE
  Package has no TGI conflict with any other package.
  Can be placed into large virtual shards freely.

SAFE_EFFECTIVE_ONLY
  Package contains resources whose later entries are skipped because an earlier entry already won.
  Can use fastest mode only if user accepts winner-only behavior.

CONFLICT_CHAIN
  Package participates in a TGI conflict.
  Preserve sequence across ordered virtual conflict shards or passthrough.

UNKNOWN_STRUCTURE
  DBPF parse works but uncommon flags, bad sizes, odd compression, duplicate same-package TGI, or malformed index exists.
  Passthrough.

BROKEN
  Cannot parse safely.
  Passthrough or block with report, depending on user config.
```

### Default Policy

Default policy must be compatibility-first:

```text
SAFE_UNIQUE -> virtual large shards
CONFLICT_CHAIN -> ordered micro-shards or passthrough
UNKNOWN_STRUCTURE -> passthrough
BROKEN -> passthrough with warning
```

Fast policy can be enabled later:

```text
SAFE_UNIQUE -> virtual large shards
CONFLICT_CHAIN -> winner-only virtual shards
UNKNOWN_STRUCTURE -> passthrough
BROKEN -> passthrough
```

Do not make winner-only mode the default.

## Virtual DBPF Shard Format

Each virtual shard must look like a valid `.package` file to TS4.

Logical layout:

```text
0x00000000  DBPF header
0x00000100  accelerator front-loaded DBPF index
0x00??????  payload windows
```

The actual bytes do not need to exist contiguously on disk. The filesystem provider maps each virtual byte range to one of:

```text
memory-resident header bytes
memory-resident index bytes
source package payload byte range
content-addressed cached byte range
optional decompressed payload byte range
zero padding
```

## Critical Offset Rule

The DBPF index offsets inside the virtual shard must point to virtual offsets, not source offsets.

For every resource entry:

```text
virtual_index_entry.offset = virtual_payload_offset
virtual_index_entry.size = exact stored payload size or rewritten stored size
virtual_index_entry.compression = preserved unless explicitly converted
```

Then the filesystem provider resolves:

```text
virtual_payload_offset -> source_package_path + source_offset
```

## Payload Serving Modes

### Mode 1: Pure read-through

```text
virtual payload range -> original source package offset
```

Use this as the default. It copies no payload bytes and updates quickly.

### Mode 2: Hot chunk cache

```text
virtual payload range -> content-addressed cache chunk
```

Use for frequently accessed resources, tiny resources that cause read amplification, or resources from slow disks.

### Mode 3: Decompressed hot cache

```text
virtual payload range -> decompressed bytes rewritten into virtual DBPF entry
```

Use only after proving TS4 accepts the rewritten compression state for that resource type. Do not default to this.

### Mode 4: Physical compacted shard

```text
virtual shard -> actual compacted .package file
```

Use for maximum speed mode. This is closest to merging and must remain optional.

## Why This Beats Normal Merging

Normal merging:

```text
one changed source package -> rebuild merged package or accept stale merge
payloads copied into merged output
harder to patch original files directly
manual troubleshooting often targets merged files instead of source files
```

Virtual DBPF acceleration:

```text
one changed source package -> reparse one source package
recompute affected virtual index records
payloads stay in source packages unless cached
original mods remain editable and removable
troubleshooting still targets original files
```

## Near-Instant Update Design

### Change Detection

Primary:

```text
NTFS USN journal
```

Fallback:

```text
size + mtime + file ID + fast xxHash64 of header/index windows
```

Escalation:

```text
full package hash only when cheap fingerprint changed or file was moved/replaced
```

### Update Algorithm

```text
load previous manifest
query USN journal since last_usn
classify changes by file_reference_number and path
for each changed .package:
  remove old package resources from resource graph
  parse DBPF header/index
  compute resource entries
  update package row
  update resources rows
recompute only affected TGI conflict chains
rebuild only affected shard indexes
keep unaffected virtual payload maps unchanged
```

### Move Detection

If file ID and volume serial match but path changed:

```text
update path
preserve package_id
preserve resource metadata if size/hash unchanged
```

### Delete Detection

If source file disappeared:

```text
remove package rows
remove resource rows
recompute affected conflict chains
invalidate affected virtual shards
```

## Virtual Filesystem Requirements

### Required file operations

The provider must correctly implement:

```text
open/create for existing virtual files
read by byte range
get file info
directory enumeration
case-insensitive lookup
timestamps
file size
close
```

### Directory shape

Expose only this to TS4:

```text
Mods/Resource.cfg
Mods/Accel/_ts4accel_000.package
Mods/Accel/_ts4accel_001.package
...
Mods/Passthrough/<unsafe original packages or projected links>
```

### Resource.cfg generated by accelerator

```text
Priority 500
PackedFile Accel/_ts4accel_000.package
PackedFile Accel/_ts4accel_001.package
PackedFile Accel/_ts4accel_002.package
PackedFile Passthrough/*.package
```

If conflict micro-shards are used:

```text
Priority 500
PackedFile Accel/base_*.package
Priority 900
PackedFile Accel/conflict_*.package
PackedFile Passthrough/*.package
```

Do not leave recursive `PackedFile */*/*/*/*/*.package` in the shadow profile unless passthrough requires it.

## Runtime Read Path

### Open

When TS4 opens a virtual shard:

```text
return file handle from WinFsp/ProjFS provider
associate handle with shard_id
```

### Read

For each read request:

```text
split requested byte range across virtual_ranges
for header/index ranges:
  memcpy from memory blob
for source_payload ranges:
  issue pread/read_at from source file handle pool
for cache_payload ranges:
  memcpy or pread from chunk cache
for zero_pad ranges:
  fill zeros
return exact requested byte count
```

### Source Handle Pool

Maintain a bounded source handle pool:

```text
max_handles = min(512, OS_SAFE_LIMIT)
open handles lazily
use FILE_FLAG_RANDOM_ACCESS for random payload reads
use FILE_FLAG_SEQUENTIAL_SCAN for physical shard mode
use overlapped reads only in provider worker threads where supported
```

### Read Coalescing

If a TS4 read crosses many tiny virtual ranges:

```text
coalesce adjacent ranges from same source file
align to 64 KiB or 1 MiB read windows
serve requested slice from coalesced buffer
cache coalesced buffer for short time
```

### Tiny Resource Slab Cache

Many package resources are small. Avoid thousands of tiny source reads.

Build per-shard hot slabs:

```text
collect resources smaller than 64 KiB
pack their original stored bytes into content-addressed slab chunks
map virtual ranges to slab offsets
```

This is not a merge because source files remain authoritative and slabs are cache artifacts. Rebuild only slabs affected by changed packages.

## Package Sharding Policy

### Default shard count

```text
8 shards minimum
64 shards maximum
128 MiB to 512 MiB logical target size per shard
```

### Shard by category

Use resource type and source package classification:

```text
CAS and CAS-adjacent resources
build/buy objects
textures/thumbnails
 tuning/XML-like resources
miscellaneous
conflict micro-shards
passthrough
```

### Shard by load-order region

Never mix resources in a way that changes override behavior.

Safer strategy:

```text
partition original_load_seq into ordered windows
within each window, pack SAFE_UNIQUE resources into large shards
conflict chains become ordered micro-shards or passthrough
```

### Shard filename order

Use explicit alphabetical ordering that matches intended load order:

```text
000_base.package
010_cas.package
020_objects.package
900_conflict_000.package
901_conflict_001.package
```

## Passthrough Policy

Passthrough is a strength, not a failure.

Pass through any package that has:

```text
unparseable DBPF
unknown compression mode
bad index bounds
same-package duplicate TGI where behavior is unclear
cross-package conflict chain that cannot be modeled confidently
package size or structure triggering provider stress
creator-specific known fragile package marker
```

Expose passthrough files in a shallow folder with exact `PackedFile` entries or a non-recursive wildcard.

## Correctness Validation

### Structural validation

For every virtual shard:

```text
DBPF magic valid
header valid
index offset valid
index size valid
all index entries point within virtual file size
no virtual range missing
all source payload offsets within source file bounds
```

### Resource graph validation

```text
count source resources
count virtual resources by safety policy
compare all SAFE_UNIQUE TGI keys
compare all effective winner TGI keys
verify conflict chain policy was applied
```

### Byte validation

Sample validation on every launch:

```text
randomly choose N virtual resources
read virtual byte range through provider
read original source payload byte range
compare bytes
```

Full validation command:

```text
ts4accel validate --full
```

### Load-order validation

Emit a report:

```text
TGI
original winner package
virtual winner shard
policy
status
```

Every status must be `same`, `passthrough`, or `user-approved winner-only`.

## Failure Handling

### Provider crash

If the provider crashes before TS4 launch:

```text
fall back to passthrough shadow profile
```

If provider crashes during TS4:

```text
runtime DLL should detect provider health if possible
launcher should display failure and disable accelerator next launch
```

### Manifest corruption

```text
move manifest.sqlite to manifest.corrupt.timestamp
full reparse
```

### USN journal reset

```text
detect journal ID mismatch
full rescan
store new journal ID
```

### DBPF parse error

```text
mark package UNKNOWN_STRUCTURE or BROKEN
passthrough
continue build
```

### Source package deleted while game runs

During game session, pin source file handles when virtual ranges map to them.

If pinning fails:

```text
copy affected payloads into emergency session cache
```

### Source package changed while game runs

Do not live-update a running TS4 session.

```text
record dirty flag
keep current session snapshot stable
apply changes next launch
```

## Session Snapshot Rule

At launch, freeze a session snapshot:

```text
manifest version
package list
resource graph
virtual shard maps
source file handles or emergency cached ranges
```

TS4 must see a stable world for the whole process lifetime.

## Performance Aggression Without Breaking Mods

### Guaranteed low-risk speedups

```text
eliminate recursive wildcard scanning in shadow Resource.cfg
reduce visible package count to 8 to 64 virtual packages
front-load DBPF indexes
serve headers and indexes from RAM
read source payloads by offset through handle pool
cache tiny resources in slabs
prewarm virtual header and index ranges
use USN journal for incremental updates
```

### Medium-risk speedups

```text
winner-only conflict collapse
stored/uncompressed rewrite for selected resources
physical compacted shards
zlib interposer
```

### High-risk research paths

```text
patch TS4 resource manager to consume manifest directly
patch TS4 packed-file index image creation
replace static zlib code in-place
inject direct resource map after simulation DLL init
```

Do not ship high-risk paths as default.

## Day 1 Build Plan

### Phase 0: Ground truth parser

Deliverables:

```text
Resource.cfg parser
package discovery that reproduces TS4 visible .package list
DBPF header/index parser
manifest.sqlite writer
```

Acceptance:

```text
ts4accel scan --mods <real Mods> --out manifest.sqlite
prints package count, resource count, conflict count
no payload copying
```

### Phase 1: No-merge shallow shadow profile

Deliverables:

```text
shadow profile builder
Documents redirect DLL
generated Resource.cfg with exact shallow package entries
passthrough package projection via hardlink/junction/copy fallback
```

Acceptance:

```text
TS4 launches from shadow profile
mods appear in game
real Mods folder untouched
```

### Phase 2: Virtual DBPF proof

Deliverables:

```text
one virtual shard
memory-resident DBPF header and index
one resource payload mapped from original source package
provider read returns correct bytes
```

Acceptance:

```text
external DBPF reader can open _ts4accel_000.package through provider
resource payload bytes match original source bytes
```

### Phase 3: SAFE_UNIQUE packer

Deliverables:

```text
classification engine
SAFE_UNIQUE resources packed into 8 to 64 virtual shards
conflicts and unknowns passthrough
```

Acceptance:

```text
large reduction in visible package count
virtual winner report all same/passthrough
TS4 launches and CC appears
```

### Phase 4: Incremental updates

Deliverables:

```text
USN journal tracker
changed package reparse
affected shard index rebuild
session snapshot freeze
```

Acceptance:

```text
modify one source package
next launch reparses one package only
virtual shards update without full rebuild
```

### Phase 5: Aggressive caches

Deliverables:

```text
tiny resource slab cache
hot chunk cache
mapped source handle pool
prewarm of header/index/slab ranges
```

Acceptance:

```text
provider serves most startup reads from RAM, slab cache, or coalesced source reads
```

### Phase 6: Optional physical max-speed backend

Deliverables:

```text
physical compacted shard writer
background compaction worker
instant fallback to virtual shards when physical cache stale
```

Acceptance:

```text
physical mode never blocks launch waiting on full rebuild
```

## Implementation Rules For The Agent

1. Build compatibility-first, not speed-only.
2. Make virtual shards the default, not physical merge.
3. Treat physical shards as an optional cache artifact.
4. Keep session snapshots stable while TS4 is running.
5. Never modify real source packages.
6. Never delete user files.
7. Never collapse conflict chains unless policy explicitly allows it.
8. Always passthrough unknown packages.
9. Always generate a human-readable load-order report.
10. Always provide one-click disable.

## CLI Contract

```text
ts4accel scan --mods <path>
ts4accel build-manifest --mods <path> --state <path>
ts4accel build-shadow-profile --state <path> --profile <path>
ts4accel mount --state <path> --mount <path>
ts4accel launch --game <TS4_x64_fpb.exe> --real-profile <path> --shadow-profile <path>
ts4accel validate --state <path> --full
ts4accel report --state <path> --conflicts
```

## Required Reports

### package_report.md

```text
package count
virtualized package count
passthrough package count
resource count
conflict TGI count
unknown package count
```

### load_order_report.md

```text
original package order
shadow Resource.cfg order
conflict chain preservation
winner comparison
```

### update_report.md

```text
USN changes consumed
packages reparsed
shards reindexed
slabs rebuilt
physical cache reused or skipped
```

## Why It Should Not Fail Like Static Merging

Static merging fails operationally because the merged file becomes the thing users troubleshoot and because updates require rebuilds.

This design avoids that:

```text
real files remain separate
manifest maps every virtual resource back to original package
changed package invalidates only its own records
conflict packages can pass through untouched
physical compaction is optional
virtual shards can be regenerated instantly from metadata
```

## Final Implementation Priority

Implement in this order and do not skip:

```text
1. Manifest compiler
2. Load-order and conflict model
3. Shadow profile redirect
4. WinFsp virtual shard provider
5. SAFE_UNIQUE virtual sharding
6. Passthrough conflict handling
7. USN incremental updates
8. Tiny resource slab cache
9. Hot chunk cache
10. Optional physical compacted shard cache
11. Optional decompression rewrite/interposer
12. Research-only TS4 resource manager patching
```

## Final Hard Rule

Do not hide mods from TS4. Hide the cost of their file count.


---

## Superseding Package Hotload Spec

For the final package-only direction, use `TS4_PACKAGE_HOTLOAD_AND_ACCELERATION_FINAL_SPEC.md`.

This newer spec keeps the virtual DBPF idea but upgrades the fastest backend from pure WinFsp/ProjFS to:

```text
NTFS stub DBPF package files + in-process TS4 ReadFile/CreateFileMapping virtualization
```

WinFsp and ProjFS remain fallback providers. The main path avoids user-mode filesystem round-trips for TS4's hot package reads.
