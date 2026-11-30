# TS4 Accelerator v8.4 Architecture

## Safety boundary

The real Sims 4 Documents tree and game installation are immutable inputs. The accelerator writes only inside its separately validated workspace. The workspace is rejected if it contains, is contained by, or intersects a protected root.

Unknown or inconsistent state must either fall back to the full verified physical-shadow path or abort before launch. No internal TS4 address is guessed.

## Physical-shadow data path

```text
real Mods tree
  -> fail-closed Resource.cfg parser
  -> deterministic weakest-to-strongest package discovery
  -> header/index-only DBPF parser
  -> strong source identity
  -> SQLite incremental metadata cache
  -> exact ordered manifest identity
  -> fixed-width global TGI snapshot
  -> stable conflict-aware shard plan
  -> compact front-indexed generated DBPF packages
  -> exact source/output payload verification
  -> strong shadow seal
  -> transactional commit
```

TS4 still parses the generated DBPF indexes, but sees tens of accelerator packages instead of thousands of merge-safe source packages. Packages that cannot be proven safe remain passthrough.

Before a package can enter a merge shard, the parser also proves that every nonempty payload is outside the header and index, payload ranges do not overlap one another, and uncompressed entries have consistent stored/raw sizes. The load-order proof independently requires unique TGIs inside each generated shard, and shadow verification repeats that proof against the written DBPF.


## Compact generated-index layout

For each generated package, the writer proves whether type, group, and instance-high are constant across every resource. It emits the corresponding DBPF index flag bits and stores each proven constant once in the index prefix. Nonconstant fields remain in every entry.

This transformation is lossless:

```text
same resource count
same ordered TGI list
same offsets and size/compression metadata
same compressed payload bytes
smaller legal index when constants exist
```

The shard format version participates in the shadow seal. A format change invalidates old generated outputs and forces a verified transactional rebuild.

## Generated-package cache policy

The runtime classifies a redirected request as a generated package only when it is inside the reserved namespace and ends in `.package`.

`normalize` mode is allowed only when:

```text
accelerator-owned generated package
+ OPEN_EXISTING
+ no write/append/delete/owner/DACL/EA/attribute-write intent
```

Only `FILE_FLAG_NO_BUFFERING` and `FILE_FLAG_WRITE_THROUGH` are removed. A failed open is retried with the exact original flags. `observe` records usage without changing it; `off` bypasses the policy. No original package or arbitrary game asset is affected.

## Measurement and diagnostics

`state/last-launch-preparation.json` records the selected path and timing for each launch. The paired benchmark script alternates baseline/accelerated order, uses an interactive main-menu endpoint, exports CSV/JSON, and runs the source safety audit by default. This prevents internal preparation speed from being misrepresented as an end-to-end game speedup.

## Journal-certified unchanged path

A successful verified preparation may create `state/ntfs-change-journal-checkpoint.bin`.

The sealed checkpoint contains:

```text
format + accelerator contract
canonical Mods path
Resource.cfg semantic identity
volume serial + Mods-root file reference
journal identifier + next USN
sorted unique package-file references + sorted unique directory references
exact warm manifest summary
BLAKE3 envelope hash
```

Warm reuse proceeds as follows:

```text
read/verify checkpoint
  -> confirm Mods-root identity
  -> query current journal
  -> prove checkpoint still retained
  -> read bounded delta from checkpoint USN
  -> reject any tracked-package, tracked-directory, or child record
  -> load exact snapshot and sealed shadow
  -> query/read second preparation fence
  -> create TS4 suspended and confirm runtime hook readiness
  -> query/read final suspended-process fence
  -> ResumeThread immediately
  -> atomically commit the already-proven USN
```

Package file references cover content changes even when a package is hard-linked and a record names a parent outside Mods. Directory references cover additions, removals, moves, renames, replacements, and newly introduced subtrees. The sorted reference arrays are searched directly, avoiding per-launch hash-table construction. If any preparation or suspended-process fence cannot prove complete continuity, the shortcut is declined and TS4 is never resumed under that certificate.

The journal checkpoint is never used on non-NTFS filesystems, ReFS, mounted/non-drive-letter volumes, unknown record versions, malformed records, lost journal ranges, changed journal IDs, or deltas above the bounded probe limit.

## Strong fallback identity

On Windows NTFS, each source and generated output uses:

```text
volume serial + 128-bit file ID + current file USN
```

When unavailable, the complete file is hashed with BLAKE3. The fallback warm path still discovers the ordered package inventory and rechecks every strong identity before launch.

## Compiled snapshot

The immutable `resource-map-<manifest-hash>.bin` contains fixed-width source, resource, and conflict-chain tables plus a path string table. Resources are sorted by TGI and source precedence. The C++ runtime maps the snapshot read-only and can binary-search the exact conflict chain and strongest winner.

The snapshot is not installed into undocumented TS4 structures. It is a verified foundation for future exact-build adapters.

## DBPF allocation preflight

The scanner and prewarmer share one header/index-size validator. They read the DBPF header and four-byte index flags first, derive count/flag-dependent minimum and maximum index sizes, and only then allocate or map the declared range. This keeps malformed passthrough inputs from turning an index declaration into an uncontrolled allocation.

## Generated-index prefetch

Before launch, prewarming reads each DBPF header and validates the declared index range.

On Windows:

```text
align index offset to allocation granularity
  -> CreateFileMappingW read-only
  -> MapViewOfFile exact containing range
  -> PrefetchVirtualMemory exact index bytes
  -> touch one byte per page and final byte
  -> unmap and close mapping
```

Any failure returns to a bounded read-only index read. No payload decompression or resource parsing occurs during prewarm.

## Transaction and concurrency model

- `prepare.lock` allows one preparation operation per workspace.
- `game-running.lock` is held by the runtime for the accelerated TS4 lifetime.
- `shadow.next` is built and verified before the active shadow changes.
- `shadow.old` preserves rollback until state/seal finalization succeeds.
- runtime ready/failure status is unique per cryptographic launch session.
- state and checkpoint files use durable atomic replacement.

## Narrow runtime redirection

The runtime redirects only:

- the real Mods `Resource.cfg` request;
- paths inside the reserved generated `__TS4Accel` namespace.

`CreateFileW`, `CreateFileA`, attribute queries, and first-file enumeration are covered. Other real Mods paths remain visible for scripts, configuration, logs, and external tools.

## Future work order

1. Native Windows compile and exhaustive journal, cache-policy, and mapped-prefetch fallback tests.
2. Paired real-game launch benchmarks using the included harness, followed by conflict/save/Tray Importer parity.
3. Use ETW/WPA or ProcMon evidence to determine whether remaining time is discovery, DBPF registration, decompression, Python tuning construction, graphics, or services.
4. Profile changed-package scans before considering IOCP, I/O rings, DirectStorage, or BypassIO.
5. Trace and specify a versioned resource-manager adapter ABI.
6. Compare adapter winners, streams, allocation ownership, and failure rollback against physical-shadow mode.
7. Add decompression or learned hotset layers only after exact bottlenecks and invalidation rules are proven.
