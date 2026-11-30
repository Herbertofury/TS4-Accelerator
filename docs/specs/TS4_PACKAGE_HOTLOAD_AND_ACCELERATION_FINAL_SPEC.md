# TS4 Package Hotload + Acceleration Final Spec

## Mission

Make `.package` loading fast and make newly dropped `.package` files stage into the active accelerator session without restarting the game.

Focus only on `.package` files. Ignore `.ts4script`, DX9, general mod management, and generic graphics tweaks.

## Hard Research Result

After searching current public repos and Sims 4 modding references, there is no public project that already does true Sims 4 `.package` runtime hot-loading or a DBPF runtime accelerator.

Existing public work falls into these categories:

1. DBPF/package editors and libraries.
2. Static package merging tools.
3. Conflict scanners and mod managers.
4. Script reload helpers.
5. Runtime Python/XML mutation tools.
6. Universal native injection frameworks.
7. Documents-path override tricks.

None of them combines:

```text
live Mods folder watcher
incremental DBPF parser
virtual DBPF package bus
in-process TS4 file/read virtualization
runtime package resource registration
```

That combined system is the new tool.

## Final Architecture Name

`TS4 Live Package Bus`

This is not a normal merger. It is a live virtual package layer.

```text
real Mods folder
  thousands of normal .package files
        ↓
source watcher + USN journal
        ↓
incremental DBPF parser
        ↓
resource manifest + conflict graph
        ↓
virtual package bus
        ↓
TS4 sees 8-64 stable accelerator packages
        ↓
optional hot package activation bridge
```

## Non-Negotiable Design Rule

Do not hide mods. Hide the cost of file count.

The user's real `.package` files remain separate, editable, replaceable, and debuggable. The accelerator never makes merged files the source of truth.

## Strongest Acceleration Method

Use a two-layer virtual package backend:

```text
Layer A: Stub DBPF package files on NTFS
Layer B: In-process read virtualization inside TS4
```

This is stronger than pure WinFsp/ProjFS for the game process because WinFsp and ProjFS can add user-mode filesystem round-trips. WinFsp's own performance notes show NTFS can beat user-mode passthrough for repeated opens and directory lookups. Therefore, the fastest design is to keep the file namespace on NTFS and virtualize reads in-process.

### How It Works

At launch, generate real tiny stub files:

```text
Mods/Accel/_ts4accel_000.package
Mods/Accel/_ts4accel_001.package
...
Mods/Accel/_ts4accel_hot_000.package
Mods/Accel/_ts4accel_hot_001.package
...
```

Each stub package contains:

```text
valid DBPF header
front-loaded synthetic DBPF index
small placeholder payload region
```

The injected DLL hooks TS4 file APIs for these accelerator package handles:

```text
CreateFileW
ReadFile
SetFilePointer
SetFilePointerEx
GetFileSizeEx
GetFileInformationByHandle
CreateFileMappingW
MapViewOfFile
UnmapViewOfFile
CloseHandle
```

For header and index reads:

```text
return bytes from memory-resident synthetic DBPF header/index
```

For payload reads:

```text
map virtual offset -> source package path + source offset + length
read from source package mapping or chunk cache
return bytes to TS4
```

This gives TS4 the shape of a tiny merged package set without copying payloads into physical merged packages.

## Why This Beats Sims 4 Studio-Style Merging

Static merging:

```text
copies payload bytes
creates a new artifact to troubleshoot
requires full or partial rebuild after updates
can obscure which original file caused issues
```

Live Package Bus:

```text
keeps original files authoritative
reuses cached DBPF metadata
updates changed packages only
serves virtual merged package views on demand
can stage newly dropped packages while TS4 is open
```

## Launch-Time Acceleration Pipeline

### Step 1: Replace Recursive Scan With Stable Accelerator Entries

Write accelerator-owned `Resource.cfg`:

```text
Priority 500
PackedFile Accel/_ts4accel_000.package
PackedFile Accel/_ts4accel_001.package
PackedFile Accel/_ts4accel_002.package
...
PackedFile Accel/_ts4accel_hot_000.package
PackedFile Accel/_ts4accel_hot_001.package
...
```

Do not expose the real Mods folder to TS4 during accelerated launch.

Reason: TS4 community Resource.cfg patterns recurse through package files up to multiple nested folder levels. That means huge folders cost directory enumeration, wildcard expansion, file opens, header reads, and index seeks. Replacing the visible package set with fixed accelerator entries removes that whole class of startup work.

### Step 2: Parse DBPF Outside TS4 In Parallel

The launcher parses all source packages outside the game with a bounded CPU worker pool.

Required parser behavior:

```text
read DBPF header
find DBPF index
read index entries
record TGI key, compression, source offset, stored size, decompressed size, flags
avoid reading payload unless needed
```

Use Rust or C/C++ for the parser. Existing projects prove compact DBPF parsing and threaded merging are practical, but do not copy their static-merge architecture as the final design.

### Step 3: Build Conflict-Preserving Resource Graph

The manifest must preserve original load behavior.

For every resource:

```text
TGI key
source package path
source DBPF entry index
original Resource.cfg priority
original expanded path order
source package load sequence
winning/overridden status
```

Default policy:

```text
include all resources in virtual shards in the exact same effective load order
```

Optional aggressive policy:

```text
winner-only mode for duplicate TGI keys
```

Winner-only mode must be opt-in because some conflict chains are intentional and diagnostics may need overridden resources.

### Step 4: Materialize Synthetic DBPF Indexes In Memory

Virtual shards should have front-loaded indexes.

DBPF layout for each virtual shard:

```text
0x00000000  DBPF header
0x00000100  synthetic index block
0x????????  virtual payload region
```

Header/index bytes should be resident before TS4 starts.

Payload bytes stay in:

```text
original package memory maps
content-addressed compressed chunk cache
optional decompressed hot cache
```

### Step 5: Inject The Accelerator Before TS4 Runs

Preferred injection path:

```text
start TS4_x64_fpb.exe suspended
inject accelerator DLL
initialize hooks
resume process
```

Acceptable alternative:

```text
Reloaded-II synchronous launch
```

Fallback:

```text
Ultimate ASI Loader or proxy DLL loader
```

The DLL must be ready before TS4 starts scanning packages.

### Step 6: Prewarm Package Index Ranges

Before resuming TS4:

```text
map all synthetic shard header/index blobs
map source package index ranges
prefetch hot source payload ranges
raise startup thread priority only during boot window
clear power throttling for accelerator worker threads
```

The target is not general CPU priority abuse. The target is to make TS4's first package reads hit resident memory or already-open mappings.

## Hot Drop-In Goal

When a user drops a `.package` into the real Mods folder while TS4 is running:

```text
accelerator sees the file
accelerator parses it
accelerator adds it to manifest
accelerator assigns it to a hot virtual shard
accelerator refreshes synthetic DBPF index bytes
accelerator attempts safe in-game activation
```

This has two levels.

## Level 1: Guaranteed Hot Stage

`Hot stage` means the accelerator absorbs the new package immediately while the game is open.

This is achievable without deep TS4 resource-manager patches.

Implementation:

```text
1. Monitor real Mods with ReadDirectoryChangesW for low-latency events.
2. Backstop with NTFS USN journal so missed watcher events do not matter.
3. On create/rename/write-close, wait for file stability.
4. Parse only the changed package.
5. Update manifest.sqlite.
6. Recompute only affected TGI conflict chains.
7. Assign resources to a reserved hot shard.
8. Regenerate hot shard DBPF header/index in memory.
9. Mark session generation as dirty.
```

Use `ReadDirectoryChangesW` for immediate notification and USN journal for correctness across missed events, crashes, and launcher restarts.

## Level 2: Best-Effort Hot Activate

`Hot activate` means TS4 can use the new package without process restart.

This is resource-class dependent.

Some resources can plausibly activate at safe boundaries:

```text
main menu return
zone load
CAS entry/re-entry
Build/Buy catalog rebuild
travel/loading screen
```

Some resources may not safely replace live objects already instantiated in a loaded zone.

The tool must implement progressive hot activation in this order.

## Hot Activation Method A: Reserved Hot Shards

At startup, always expose empty hot package files:

```text
Accel/_ts4accel_hot_000.package
Accel/_ts4accel_hot_001.package
...
```

These are already listed in `Resource.cfg`, so a newly dropped package does not require editing Resource.cfg while TS4 is running.

When a new package arrives:

```text
update one existing hot shard index
bump hot shard generation
serve new header/index bytes through ReadFile hooks
```

This solves the file-list problem. It does not by itself guarantee TS4 will discard a cached old DBPF index.

## Hot Activation Method B: Index Cache Invalidation Hook

Hook file reads for accelerator shard handles.

If TS4 reopens or rereads a hot shard:

```text
serve the newest generation of the virtual DBPF index
```

If TS4 cached the index permanently:

```text
continue to Method C
```

## Hot Activation Method C: Python Reload Bridge

Ship a tiny `.ts4script` bridge that starts with the game and talks to the native accelerator via localhost named pipe or localhost socket.

Bridge responsibilities:

```text
listen for accelerator generation updates
expose cheat commands: ts4accel.reload_packages, ts4accel.reload_tuning, ts4accel.reload_catalogs
call available Sims 4 reload/file-change services if present
trigger safe boundary refresh prompts when full live mutation is unsafe
```

Research anchor: decompiled/public TS4 script references show `core_services.py` defines `SUPPORT_RELOADING_RESOURCES`, `_file_change_manager`, `SUPPORT_RELOADING_SCRIPTS`, and `_directory_watcher_manager` in debug-dependent paths. Public tools also show script reload and runtime XML/tuning object mutation are possible. Use this bridge to exploit available reload services first.

## Hot Activation Method D: Resource Manager Hook

This is the aggressive native path.

Reverse engineer the TS4 resource manager that owns the package resource index.

Find the function family responsible for:

```text
building package resource index
TGI lookup
resource miss handling
resource stream open/read
resource decompression dispatch
manager cache invalidation
```

Patch points:

```text
on TGI lookup miss:
  check Live Package Bus manifest generation
  if TGI exists in hot shard, return a virtual resource handle

on resource stream open:
  map TGI -> source package offset or chunk cache

on manager reload/invalidate:
  inject hot shard resource entries into manager table
```

This is the only route to true arbitrary in-session package activation.

## Hot Activation Method E: Safe Boundary Forced Refresh

If full resource-manager injection is not ready, force the next best no-restart path.

When a new package is staged:

```text
show in-game notification: new packages staged
user presses reload command
accelerator marks session refresh pending
on next main menu / CAS entry / BuildBuy entry / zone load, bridge triggers relevant refresh
```

This still avoids full game restart for many workflows.

## Compatibility Rules For Hot Activation

Classify resources by hot activation risk.

### Safe-To-Stage Always

```text
all valid DBPF resources
```

### Candidate For Safe Boundary Activation

```text
tuning/XML resources
string tables
CAS catalog resources
Build/Buy catalog resources
thumbnails/icons
textures/meshes not already bound to live objects
```

### High-Risk Live Mutation

```text
resources backing objects already instantiated in the active zone
animation state data currently referenced by live Sims
resources that alter loaded services/managers
resources that alter save-affecting gameplay systems mid-zone
```

High-risk resources should activate at a safe boundary unless native resource-manager injection proves them safe.

## Failsafe Modes

The accelerator must never corrupt the live session.

Required modes:

```text
Mode 0: Disabled, real Mods folder only
Mode 1: Accelerated startup only, no hot activate
Mode 2: Hot stage only, activates next launch
Mode 3: Hot stage + safe boundary activation
Mode 4: Aggressive resource-manager hot activation
```

Default should be Mode 3 once stable. Development starts with Mode 1 and Mode 2.

## Alternate Acceleration Paths Checked

### Pure Static Merging

Rejected as the primary method.

Reason:

```text
already exists conceptually
can be done by Sims 4 Studio-style workflows
copies payloads
slower to update after individual mod fixes
worse debuggability
```

### Pure WinFsp/ProjFS Virtual Packages

Keep as fallback, but not fastest main path.

Reason:

```text
very good for functional virtualization
may add user-mode filesystem overhead on hot open/list operations
less direct than in-process read virtualization for TS4 only
```

### Exact Resource.cfg List Without Virtual Shards

Keep as a safe early mode.

Reason:

```text
removes recursive wildcard expansion
does not reduce package file count enough
still causes many opens and index reads
```

### DirectStorage

Not first priority.

Reason:

```text
TS4's bottleneck is package enumeration, DBPF indexes, many small opens, and CPU decompression
DirectStorage does not automatically fix a game that was not built around it
```

### Zlib Replacement Only

Not first priority.

Reason:

```text
faster decompression helps after the file-count/index problem is solved
by itself it cannot remove thousands of opens and seeks
```

## Day-1 Agent Implementation Order

1. Build `manifest.sqlite` schema.
2. Implement recursive Resource.cfg expansion outside TS4.
3. Implement parallel DBPF header/index parser.
4. Implement stable load-order model.
5. Generate 8-64 virtual shard index blobs in memory.
6. Generate NTFS stub package files with valid DBPF headers/indexes.
7. Write accelerator-owned shadow `Resource.cfg`.
8. Implement suspended launch and Documents-path redirect.
9. Implement DLL hooks for `CreateFileW`, `ReadFile`, `SetFilePointerEx`, `GetFileSizeEx`, `CloseHandle` for accelerator shard handles.
10. Serve synthetic header/index bytes from memory.
11. Serve payload bytes from source package mappings.
12. Add `ReadDirectoryChangesW` watcher.
13. Add USN journal reconciliation.
14. Add reserved hot shards.
15. Add hot-stage pipeline.
16. Add Python reload bridge.
17. Research native resource-manager hook for aggressive hot activation.

## Success Criteria

The tool succeeds when all of these are true:

```text
TS4 sees <= 64 normal-looking accelerator .package files
real user .package files remain separate and editable
one changed package reparses without rebuilding the world
newly dropped packages are staged while TS4 is running
safe-boundary activation works without full restart
startup package loader work is structurally reduced
```

## Source Appendix

- TS4 Resource.cfg controls recursive package loading and commonly recurses up to five nested folders: https://thesimsresource.zendesk.com/hc/en-us/articles/31361444145683-The-Sims-4-resource-cfg-File
- s4pi-reforged is a fast threaded Rust static package merge/unmerge tool, proving DBPF merge speed but not solving live virtualization: https://github.com/HrBingR/s4pi-reforged
- dbpf_reader is a compact C DBPF reader originally created for Sims 4 package files and supports DBPF 2.1 index version 0.3: https://github.com/ytaa/dbpf_reader
- Sims4Tools/s4pe is an established open-source package editor/library family: https://github.com/s4ptacle/Sims4Tools
- Documents Override proves TS4 Documents path spoofing via `SHGetFolderPathW` and ASI loading is viable: https://modthesims.info/d/659294/documents-override-windows-only.html
- Reloaded-II is a universal DLL injection/mod loader framework with synchronous suspended launch support: https://github.com/Reloaded-Project/Reloaded-II and https://reloaded-project.github.io/Reloaded-II/InjectionMethods/
- Windows directory notifications: https://learn.microsoft.com/en-us/windows/win32/fileio/obtaining-directory-change-notifications
- NTFS USN journal provides persistent change records: https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/fsutil-usn
- WinFsp performance notes show user-mode filesystem overhead matters for repeated opens/listing: https://winfsp.dev/doc/WinFsp-Performance-Testing/
- Public TS4 core_services references expose debug reload/file watcher service names: https://github.com/johndpope/sims4-ai-engine/blob/master/core/sims4/core_services.py
- TS4 script reloader shows script reload command workflow exists: https://github.com/Oops19/TS4-ScriptReloader
- Live XML shows runtime mutation of Python objects derived from XML tuning is possible: https://www.nexusmods.com/thesims4/mods/2291
