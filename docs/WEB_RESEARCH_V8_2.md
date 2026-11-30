# v8.2 Web Research and Implementation Decisions

Research date: 2026-07-10

## Implemented: NTFS USN no-change certificate

Microsoft documents `FSCTL_QUERY_USN_JOURNAL` for querying the current journal and `FSCTL_READ_USN_JOURNAL` for retrieving records between USN positions. The journal identifier must be treated as part of integrity because deletion/recreation or other invalidating events can make old USNs unusable. Returned buffers start with the continuation USN and may contain V2 or V3 records.

Implementation consequences:

- persist the journal identifier and checkpoint USN;
- require the checkpoint to remain inside both `FirstUsn` and `LowestValidUsn`;
- reject a journal-identifier change;
- accept only NTFS V2 records in this implementation;
- reject ReFS, mounted/non-drive-letter volumes, malformed records, unknown versions, and oversized deltas;
- start the journal fence before a fresh exact package inventory comparison, so additions/deletions in the gap after an earlier scan cannot be omitted;
- track every verified package-file reference and directory reference so hard-link writes, directory records, and child records invalidate reuse;
- perform a second delta read after snapshot/shadow validation;
- perform a final delta read after TS4 is created suspended and the runtime confirms hook readiness, immediately before resume;
- resume before persisting the advanced checkpoint so state-file I/O cannot widen the final proof-to-resume window;
- terminate the suspended process instead of resuming when the final proof fails;
- keep the existing strong per-package path as the universal fallback.

Primary references:

- https://learn.microsoft.com/windows/win32/api/winioctl/ni-winioctl-fsctl_query_usn_journal
- https://learn.microsoft.com/windows/win32/api/winioctl/ni-winioctl-fsctl_read_usn_journal
- https://learn.microsoft.com/windows/win32/fileio/using-the-change-journal-identifier
- https://learn.microsoft.com/windows/win32/fileio/walking-a-buffer-of-change-journal-records
- https://learn.microsoft.com/windows/win32/api/winioctl/ns-winioctl-usn_record_v2
- https://learn.microsoft.com/windows/win32/api/winioctl/ns-winioctl-read_usn_journal_data_v0

## Implemented: allocation-safe DBPF index preflight

Current public Sims 4 DBPF readers and format references agree on DBPF 2.1 / index 0.3 and flag-dependent index entry layouts. v8.2 now reads only the four-byte index flags first, derives the minimum and maximum possible index size from the declared entry count and constant-field flags, and rejects impossible declarations before allocating or mapping the full index.

Implementation consequences:

- malformed giant index declarations cannot force a giant parser allocation;
- mapped prewarm uses the same shared header and size-bound validator;
- valid extended and non-extended entries remain supported for every constant-flag combination;
- rejected packages retain the existing safe passthrough behavior.

References:

- https://github.com/ytaa/dbpf_reader
- https://anonhostpi.github.io/DBPF.js/docs/other/spec/DBPF/
- https://thesims4moddersreference.org/reference/dbpf-format/

## Implemented: mapped index prefetch

Microsoft documents file mappings as a way to access file data through virtual memory and `PrefetchVirtualMemory` as an optimization that can bring mapped ranges into physical memory more efficiently than demand-faulting each page independently.

Implementation consequences:

- validate DBPF header/index bounds before mapping;
- align mappings to the system allocation granularity;
- prefetch only the exact DBPF index range;
- touch mapped pages only after a successful advisory prefetch;
- unmap immediately;
- fall back to bounded reads on every failure or unsupported API.

Primary references:

- https://learn.microsoft.com/windows/win32/api/memoryapi/nf-memoryapi-prefetchvirtualmemory
- https://learn.microsoft.com/windows/win32/memory/file-mapping
- https://learn.microsoft.com/windows/win32/api/memoryapi/nf-memoryapi-mapviewoffile

## Evaluated but not implemented

### Windows I/O rings

I/O rings can batch asynchronous reads through submission/completion queues. They remain a possible cold/changed-scan optimization, but v8.2 does not add them because the journal-certified warm path avoids the large read set entirely, generated shadows usually contain relatively few packages, and adding another Windows-only I/O backend before profiling would increase correctness and maintenance risk.

References:

- https://learn.microsoft.com/windows/win32/api/ioringapi/nf-ioringapi-buildioringreadfile
- https://learn.microsoft.com/windows/win32/api/ioringapi/nf-ioringapi-submitioring

### Direct resource-manager installation

No public, current Sims 4 implementation was found that safely installs a persistent external TGI table into TS4's private resource manager across updates. This remains disabled until exact executable/module hashes, signatures, structure layouts, stream ABI, byte-for-byte parity, rollback, save safety, and tool compatibility are proven on Windows.

### Virtual DBPF payload service

Broad hooks for `ReadFile`, mappings, and `NtReadFile` could synthesize index-only superpackages backed by original source offsets. This has a larger theoretical ceiling but also a much larger compatibility surface. It remains staged research rather than being inserted into the production path without real-game tracing and fault-injection tests.

### Persistent decompressed-resource cache

`libdeflate` and `zlib-ng` are high-performance DEFLATE implementations, but TS4 resource compression is not universally standard DEFLATE and the engine may attach semantics beyond raw decompression. No cache is enabled until exact callsites, algorithms, ownership, invalidation keys, and returned-buffer lifetimes are proven.

References:

- https://github.com/ebiggers/libdeflate
- https://github.com/zlib-ng/zlib-ng

## Decision rule

v8.2 implements optimizations only when they can fail closed and preserve the verified physical-shadow result. An optimization that cannot prove equivalence is disabled or falls back; it never guesses.
