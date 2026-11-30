> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

# Supplied TS4: concrete native loading boundaries

Static investigation, 12 October 2026. No game process, executable, DLL, extension or packaged Python was executed or imported; no patch, installation, activation inspection or protection bypass occurred. Only ordinary Simulation_x64.dll code/data was examined. Main EXEs and activation components were excluded.

## Result

This build contains identifiable native DBPF header validation, cached reads, a queued file-I/O layer with an installed synchronous Windows backend, registered zlib and RefPack codec implementations, and a native packed-tuning reader. These are real code/data relationships, beyond component-name strings. They do **not** establish which path a live resource request chooses, what is enabled, or which work limits loading or simulation.

Three important corrections to optimization assumptions:

1. Native I/O already has priority ordering and an optional offset-ordering branch. Adding similar scheduling is not automatically new capability.
2. Binary tuning already uses packed native tables, lazy Python string caching and retained native Resource objects. Replacing an assumed all-text XML parser would miss this path.
3. Decompression is behind codec objects and host allocation callbacks. There is a plausible narrow measurement boundary, but no validated current-build replacement adapter.

No FPS, load-time or simulation speedup was measured or predicted.

## Identity and coordinates

Simulation_x64.dll: SHA-256 `dd3dc6a36b026fe5b162502646ff0f7c4fe7b8d8074bc867e33bdf9bb3bd1f80`, 17,420,656 bytes. Preferred image base `0x0f000000`; all addresses below are RVAs, not live ASLR addresses. Its .text file offset is RVA minus `0xc00`; .rdata is RVA minus `0x1200`; backed .data is RVA minus `0x1600`. Capture metadata supplies exact file offsets for every range and table.

Evidence directory: `ts4-native-loading-evidence/`. Reproduce with `python collect_boundaries.py`; `inspect_native.py` follows contiguous chained unwind records rather than mistaking split .pdata entries for complete functions. This matters for the queue and tuning cleanup routines. `scan_refs.py` scans ordinary objdump instructions and aligned pointer references. Its hits are candidate references; the report's edges were checked in bounded disassembly.

## 1. DBPF reads reach a request/wait abstraction

High-confidence static facts:

- `0x8aa2e0` (file `0x8a96e0`) asks direct helper `0x8a9360` for a `0x60`-byte header at call `0x8aa369`. It tests DBPF and DBPP magic (`0x46504244`/`0x50504244`), version/size-related fields and index ranges against available length. This is an actual package-header path, not ASCII metadata.
- `0x8a9360` (file `0x8a8760`) has buffer-hit paths copying from established ranges before scheduling I/O. The slow path builds request data and directly calls `0xb7be60`, followed by `0xb7bbc0` to obtain completion status. The caller interprets status and returned byte counts. Its small-read path also uses helper `0x8c4030` for requests below `0x800`; that helper's full policy was not qualified.
- `0xb7be60` stores native callback `0xb7b870` into request offset `+0x68`, sets the request's buffer, offset and length fields, then directly calls enqueue helper `0xb7c5d0` when allowed by its state.
- `0xb7bbc0` directly calls `0xb7cd30`, which loops while request status `[request+0x10]` is zero and a supplied time limit is not reached, invoking synchronization helper `0xaf1c00`. This is completion-wait logic; the complete OS primitive chain was not needed to identify it.
- The request callback `0xb7b870` invokes the selected backend through virtual slot `+0x38` at `0xb7b9b6`. It updates remaining length, offset, total bytes and buffer position using the returned count. It has partial-progress/rescheduling and a separate `-1` branch with additional backend callbacks.

A concrete Windows backend exists:

- Initialization `0xb7cdb0` installs vtable RVA `0xda7d90` in drive-related objects and registers them. Table slot `+0x38`, at RVA `0xda7dc8` / file `0xda6bc8`, points to `0xb7de30`.
- `0xb7de30` (file `0xb7d230`) calls imported ReadFile at `0xb7debd`; IAT RVA is `0xbf50b8`. It supplies a returned-byte-count pointer and explicitly sets the fifth argument, lpOverlapped, to NULL. It also has error callbacks, retry/reopen-related work and a returned byte-count path.

**Precisely bounded conclusion:** the code supports a queued resource-read path whose selected Windows backend can issue synchronous ReadFile calls. The callback-to-backend edge is virtual; selection is runtime state. This is not proof that all DBPF reads use that backend, that ReadFile runs on the main/simulation thread, or that the observed wait is a load bottleneck. Submission through a queue can coexist with synchronous I/O on workers. Memory hits already bypass that backend.

Short-read/error handling is distributed across callback, queue and caller. A proposed replacement must not silently replace count-bearing results with a success boolean, lose retries/cancellation behavior, or assume callback/thread affinity. Live ownership, deadlines, alternate backends and mapping behavior remain unqualified. No concrete MapViewOfFile path was established in this pass.

## 2. Existing priority and offset ordering

In `0xb7c5d0–0xb7c75f` (file `0xb7b9d0–0xb7bb5f`), ordinary queue insertion:

- Compares new and queued request fields at `+0x18` before choosing insertion position (`0xb7c6c8–0xb7c6d5`).
- On equality, checks a manager flag at `+0x4b0` against 1 (`0xb7c6de`).
- When enabled and both requests have the relevant flag, compares `backend.virtual(+0x68) + request.offset(+0x40)` for the requests (`0xb7c692–0xb7c709`).
- Inserts into a doubly linked request list at `0xb7c71b–0xb7c72e` and signals it afterward.

Code existence is **high confidence**. Calling these fields priority and an offset/locality key is a **strong structural interpretation**, not recovered type declarations. The flag's live value, scheduling fairness, disk/SSD policy and benefit are **unknown**. The proper experiment is to measure existing queue behavior and misses before proposing an overlapping scheduler.

## 3. Concrete codec objects and decode contracts

### zlib

There is a directly traceable registration chain:

`0x8a2be4` → factory `0x8c0f70` → installs vtable `0xd73650`; then `0x8a2be9` loads codec code `0x5a42` and `0x8a2bff` directly calls registry helper `0xae7730` with this object. Its name accessor `0x8c10b0` returns the string `zlib` at RVA `0xd73680` / file `0xd72480`.

Vtable `+0x10` points to decode wrapper `0x8c0fd0` (file `0x8c03d0`). It:

- Rejects a null destination with signed result `-1`.
- Zeros a `0x58`-byte stream, installs allocator callbacks `0x8c1100` / `0x8c1120`, and retains the codec object as allocator context.
- Supplies source pointer and 32-bit input length; destination capacity is also supplied as 32 bits.
- Passes version string `1.2.7` and stream size `0x58` to initializer `0xb28cc0`. That thunk supplies window-bits argument 15 to `0xb28bd0`.
- Calls state machine `0xb274b0` with mode 4, accepts only return 1, then runs cleanup `0xb28b70`. Success returns the stream's total-output field; other decode results become `-1`.

The decoder identification is supported by this entire stream contract, the version check, and direct code references to header/block/length diagnostics, not the unrelated polygon method named “inflate.” The conventional interpretations of mode 4 and result 1 are Z_FINISH and Z_STREAM_END; numeric behavior is verified directly.

Allocator callbacks dispatch through the codec's `[this+8]` host allocator, virtual allocation/free slots `+0x10` / `+0x18`. Consequently, even a stateless-looking byte decoder has engine allocator obligations. Registration proves a codec is provided to a registry, not that any particular package or live load selects it.

Static edge cases to preserve/measure: null destination is not a size query here; lengths are reduced to 32-bit fields; success returns actual output length, not merely the supplied capacity; the visible wrapper does not separately require all input to be consumed or actual output to equal capacity. Caller constraints on these cases are still unknown. Equivalence fixtures should explicitly cover trailing bytes or concatenated streams after the first stream end, a dictionary-required stream, checksum/truncation failures, empty input/output, too-small destination capacity and actual-output-versus-capacity differences. The visible wrapper collapses every decoder result other than 1, including a dictionary-needed result if produced, to -1; whether callers ever submit those inputs is unknown. Do not substitute stricter or looser behavior based on assumptions.

### RefPack

Factory `0xaeab40` installs vtable `0xd88738`; its `+0x10` slot is `0xaeac00` (file `0xaea000`), and its name accessor returns `Refpack`. This slot shares the decompression position with zlib, rather than the neighboring compressor slot.

`0xaeac00` checks the byte-swapped two-byte header with mask `0x1fff` against `0x10fb`, derives a declared output size, returns that size when the destination is null, checks it against destination capacity otherwise, and directly calls `0xaeae60`. That inner routine has literal-copy and backward-copy token loops. This is concrete decoding evidence. Its full malformed-input/truncation contract and caller-enforced source bounds were not proved. The null-destination behavior already differs materially from zlib.

## 4. Binary tuning is already packed and cached

Exported `PyInit__Tuning` at `0xac8480` readies three Python types and adds them to module `_tuning`. Type record `0xf85a20` / file `0xf84420` identifies `_tuning.BinaryTuning`, basic size `0x50`, init `0xac7d50`, and deallocation `0xac7cf0`.

The constructor `0xac7d50` (file `0xac7150`) performs an exact type-pointer check against the existing `_resourceman.Resource` record `0xf82200`; generic bytes or any buffer-exporting object are not accepted by this visible path. It obtains the resource's native data pointer, directly calls table initializer `0x0f9f80` and validator `0x0fb270`, and looks for a table named `documents`. The initializer tests actual `DATA` magic (`0x41544144`) plus header fields. Failures distinguish initialization, validation and absence of the packed XML table.

On success, it increments and retains the Resource's Python reference, retains parsed table state and allocates two zero-initialized pointer arrays via PyMem_Malloc. This establishes lifetime and cache obligations, not an owned independent copy of resource data.

- The `root` getter `0xac7f50` retrieves or constructs a native BinaryTuningElement.
- `tag` and `text` use helper `0xac8420`, which checks the indexed string cache, calls PyUnicode_FromString only on a miss, stores the result, and returns the cached object.
- Cleanup `0xac8260–0xac837e` invalidates weakly linked elements/iterators, decrements cached Python strings and the retained Resource, and frees the arrays with PyMem_Free. The type's documentation explicitly describes orphaning child views when the base is destroyed; the code corroborates this.

Thus text-XML parsing, packed-table validation, Python wrapper construction, string conversion and downstream tuning interpretation must be measured separately. Import presence for pyexpat would not establish that this packed path uses it. Replacing it with a Rust XML parser could increase work or break exact type/lifetime behavior.

## Safe next decision

The new evidence makes the most useful future diagnostic more specific: distinguish DBPF cache hits, queued waits, backend read bytes, codec calls/bytes/results, packed-table validation and Python object materialization. Also record the actual selected objects and call threads. These measurements require separately authorized runtime work and careful low-overhead observation; none was done here.

For code the user owns, possible experiments are bounded byte-to-byte decoding against an oracle, predecoded-file/shadow-format experiments that preserve package behavior, or batching repeated higher-level transformations after obtaining stable owned inputs. These can test real algorithmic or redundant-work savings. They cannot yet replace the engine's codec registry, Resource class, queue or BinaryTuning objects.

The unresolved engine owner remains important: native methods and registry storage are visible, but complete manager selection, mount precedence, invalidation, resource lifetime, threading and fallback have not been recovered. This report is evidence for a qualification plan, not a build-specific hook address list approved for patching.
