> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

# TS4 1.128.90.1030: resource lookup, enumeration and invalidation

## Findings and decision

This static pass found concrete work that a measured Accelerator might avoid, but **no qualified private native replacement boundary**:

1. `list` already batches native enumeration. On the branches without a type filter it also sorts and deduplicates the returned 16-byte keys. It then constructs a new Python tuple and a new native-backed Python Key object for every result.
2. `list_local` does substantially more than enumerate a directory: database/interface discovery, optional packed-type conversion and sorting, native key collection, hash-set construction, change-marker checks and reconciliation of present/deleted keys. Its actual result is a tuple of two tuples, each containing newly allocated Key objects.
3. Key objects are mutable. Reusing a cached tuple of existing Keys is not a transparent optimization: a caller can change a returned Key and contaminate subsequent results. Caching an owned metadata snapshot and rebuilding fresh Keys could avoid some native traversal, but would retain the Python object cost.
4. The change-notification path creates an intermediate native event and later calls Python with one Key. This is not proof of synchronous, exhaustive invalidation. Pack callbacks have active return semantics and disagree with their embedded documentation: the traced current callbacks receive a boolean and a list of integers, and exact `False` results affect their native boolean return.
5. There are useful boundaries for future observation, and potentially for operating on copied primitive-key batches. A language change alone does not remove existing native work, Python allocation, ownership or invalidation requirements. There is no measured speedup or hotness finding in this report; no implementation was performed in this pass.

The best next decision is whether runtime evidence shows **repeated identical enumeration or repeated scalar existence queries within a stable content generation**. That would support reducing repeated work. A blind Rust rewrite of these wrappers is not justified.

## Scope, provenance and evidence

Only the supplied `Simulation_x64.dll` was inspected as bytes, using existing `objdump` and newly written Python-standard-library inspection code. No vendor DLL, EXE, Python module or bytecode was executed, imported, loaded or patched. No packages were installed. Activation/protection paths were outside scope. The prior `ts4-current-engine-analysis.md` and its resource registration, load and buffer findings were read first.

- DLL length: **17,420,656 bytes**
- DLL SHA-256: `dd3dc6a36b026fe5b162502646ff0f7c4fe7b8d8074bc867e33bdf9bb3bd1f80`
- Preferred image base: `0x0f000000`
- User-supplied build label: TS4 `1.128.90.1030`
- Evidence directory: ``ts4-resource-lookup-evidence`` (research evidence bundle)
- Reproduction: ``inspect_lookup.py`` (research evidence bundle)
- PE, method, Key-getset, keyword and bounded-function metadata: ``pe-and-methods.json`` (research evidence bundle)
- Direct and indirect call sites: ``call-sites.tsv`` (research evidence bundle)

The inspector verifies the exact input hash before applying build-specific addresses. It parses PE imports itself, follows chained `.pdata` unwind ranges to avoid stopping halfway through a split function, and disassembles only the selected wrappers/helpers. The final selection covers **12,783 instruction-region bytes**, about **0.073%** of this DLL, represented as bounded text excerpts. Seven small leaf routines are explicitly bounded by observed return/tail-jump instructions instead of claiming a nonexistent `.pdata` entry. No vendor binary is part of this deliverable.

Addresses are static evidence locators, not validated live hook addresses. Every inspected function has its entry RVA, file offset, byte range and region hash in the metadata. All `.text` locators here map by **file offset = RVA − `0xc00`**; the metadata includes the full section map for non-code records. Live addresses, exact private C++ declarations and calling-thread contracts were not observed.

## 1. Verified registration and opaque native boundary

The existing chain is independently retained in this pass:

`PyInit__resourceman` RVA `0xabe5e0` → `PyModule_Create2` at `0xabe61c`, module definition RVA `0xf82790` / file `0xf81190` → method-list pointer RVA `0xf81510` / file `0xf7ff10` → the function pointers below.

| Registered method | Callback RVA | Callback file offset | Actual observed work/result |
|---|---:|---:|---|
| `purge_cache` | `0xabbd30` | `0xabb130` | Manager A slot `+0xc8`; returns None |
| `databases` | `0xabbd90` | `0xabb190` | Manager A slot `+0x90`; tuple of copied Python Unicode paths |
| `make_resource_hot_swappable` | `0xabbee0` | `0xabb2e0` | Change-manager slot `+0x28` registers native callback; returns None |
| `does_key_exist` | `0xabc180` | `0xabb580` | Normalize local key copy; Manager A slot `+0x88`; Python True/False |
| `get_name_from_key` | `0xabc250` | `0xabb650` | Manager A slot `+0x110`; new Python Unicode value |
| `get_normalized_key` | `0xabc410` | `0xabb810` | Checks manager availability, then returns a newly allocated Key |
| `list` | `0xabc4d0` | `0xabb8d0` | Native enumeration; fresh tuple of fresh Keys |
| `list_local` | `0xabc790` | `0xabbb90` | Native reconciliation; fresh tuple of two fresh Key tuples |
| `register_change_notification` | `0xabd560` | `0xabc960` | Registers callback/filter, keeps callback reference, returns the callback object |
| `unregister_change_notification` | `0xabd790` | `0xabcb90` | Removes matching registration; releases held reference; returns True |
| `release_preload_buffers` | `0xabc370` | `0xabb770` | Manager B slot `+0x120`, then another native helper; returns None |
| `register_pack_hotload_request_callback` | `0xabaeb0` | `0xaba2b0` | Updates module-state callback collection; registration returns callback, removal True |
| `register_pack_hotload_callback` | `0xabb0b0` | `0xaba4b0` | Same structure, separate callback collection |

`load` and `python_telemetry_event` remain registered but were not reanalyzed here. Method flags describe the Python wrapper, not the private callee ABI.

### What “Manager A/B” means

These are neutral labels for distinct observed getter/global pairs, not recovered class declarations:

- A: getter RVA `0xae6a60` / file `0xae5e60` reads global RVA `0xff2888`.
- B: getter RVA `0x8a2570` / file `0x8a1970` reads global RVA `0xfee078`.
- Change manager: getter RVA `0x8af860` / file `0x8aec60` reads global RVA `0xfee0e0`.

All three globals fall in the **unbacked virtual tail of `.data`**: raw backing ends at RVA `0xfbd000`; the section virtual extent ends at `0xffe2e8`. There is no object or live vtable pointer at those locations in the file. This pass stops at their indirect slots. It does not infer a class, database implementation, locking strategy, lookup complexity or supported adapter ABI from a slot number. In particular, slot `+0xb0` on one interface must not be confused with slot `+0xb0` on another.

## 2. Key representation, mutation and normalization

### Confirmed code

The registered Key type is at RVA `0xf82070` / file `0xf80a70`; its basic-size field is 32 bytes. Its getset record at RVA `0xf81870` / file `0xf80270` binds these fields:

| Field | Getter RVA | Setter RVA | Object payload location |
|---|---:|---:|---|
| instance | `0xd9140` | `0xabba20` | 64 bits at object `+0x10` |
| type | `0xabb8c0` | `0xabb8d0` | 32 bits at object `+0x18` |
| group | `0xabb970` | `0xabb980` | 32 bits at object `+0x1c` |

These are not merely non-null setter pointers: the setter code actually stores converted values into those locations (`0xabb937`, `0xabb9e7`, `0xabba72`). This establishes a copied primitive native key as `(instance:64, type:32, group:32)` over 16 bytes, for these wrappers. It does not establish a public cross-build struct ABI.

`does_key_exist` and `get_normalized_key` copy those 16 bytes, and for type `0xc0db5ae7` or `0x319e4f1d`, when instance bit 63 is set, set group bit 31 on the copy. The source Key is not modified on those paths. `get_normalized_key` always creates a new Key on its successful path, including when no bit changes. It also checks Manager A availability first, even though the observed normalization itself is local code.

`does_key_exist` passes the normalized stack copy to Manager A slot `+0x88` at RVA `0xabc215`, tests the returned value for null, and increments/returns the appropriate Python boolean singleton. It neither allocates a Resource nor requests its byte buffer in this wrapper.

`get_name_from_key` parses a Key but passes its existing payload address directly to Manager A slot `+0x110` at `0xabc2ee`, then copies a temporary native string into a Python Unicode object and cleans up the native string representation. It has **no corresponding normalization branch in its observed wrapper**. Do not universally canonicalize every API's inputs based on `load`/`does_key_exist` alone.

### Implication

A cache must snapshot values when called, not use a mutable Key object's identity as its stable semantic key. For existence caching, normalized aliases and negative entries both need correct invalidation. Returning a saved tuple of saved Keys changes cross-call mutation and object identity behavior. A value cache that reconstructs fresh host Keys avoids that aliasing problem, but does not eliminate the per-Key host allocation.

The setters include error paths and conversions; the report does not claim to reproduce every overflow/mutation-on-error detail. Transparent substitution requires those semantics to be tested or the original host constructors/setters to remain in control.

## 3. `list`: native batching, conditional sort/unique, Python materialization

Evidence: ``list.asm`` (research evidence bundle), ``helper_aee020.asm`` (research evidence bundle), ``helper_aedc30.asm`` (research evidence bundle).

### Confirmed call chain

1. Get Manager A and reject missing manager with RuntimeError.
2. Parse keyword/positional filters using `PyArg_ParseTupleAndKeywords`, format `|II:list` at `0xabc54f`. The keyword array is `group`, `type`; both initial local values are `0xffffffff`.
3. Initialize a temporary native vector-like container of 16-byte keys.
4. Obtain Manager B, then branch by the sentinel values:
   - Type omitted and group omitted: Manager A slot `+0x48` at `0xabc5ab`, no filter; then helper `0xaee020`.
   - Type omitted, group supplied: Manager A slot `+0x48` at `0xabc5d1`, stack filter object; then `0xaee020`.
   - Type supplied, group omitted: Manager B slot `+0xb8` at `0xabc605`.
   - Type and group supplied: Manager B slot `+0xb0` at `0xabc622`.
5. Compute `(end − begin) / 16`; allocate `PyTuple_New` at `0xabc636`.
6. For every vector element, call `_PyObject_New` with the host Key type (`0xabc667`), copy the fields, and put the new object directly into the tuple slot (`0xabc688`).
7. Release the temporary vector backing through native helper `0x7f280` at `0xabc6b8`; return the tuple.

### Sort/unique detail

Helper `0xaee020` calls sorting helpers, includes an insertion-sort pass, compares all four 32-bit words for equality and compacts adjacent duplicates, updating the vector end pointer. The directly observed unsigned comparison order in its insertion pass and helper `0xaedc30` is **instance low 32 bits, instance high 32 bits, group, type**. That is not interchangeable with ordinary unsigned-64 instance ordering or `(type, group, instance)` ordering.

The type-filtered branches do not call this helper in the wrapper. Their private native callees may perform equivalent work, different ordering or no sorting; this remains unknown. A cache or new implementation must not homogenize the four branches without evidence.

### Cost opportunity and limit

For a successful result with N keys, the visible materialization path requests one tuple allocation and N Key allocations, in addition to any native collection/sort work. This is an operation-count fact, not an allocation-timing measurement. The API already asks native code for the whole collection once; Rust cannot newly “batch” an already-batched enumeration without changing where consumption happens.

Promising hypotheses are avoiding repeated identical enumeration, requesting an appropriately narrow filter at the caller, or doing subsequent bulk filtering/matching on an owned primitive snapshot before materializing only the needed Keys. Any changed order, deduplication, filter semantics or missing-manager behavior needs caller-level qualification.

The docstring's `group=None, type=None` and “list” wording are not exact executable contracts. The wrapper uses unsigned-integer parse codes and returns a tuple. Omitted values, explicit None and sentinel integers must be tested separately rather than treating documentation as proof of interchangeability.

## 4. `list_local`: native metadata reconciliation and allocation

Evidence: ``list_local.asm`` (research evidence bundle), ``helper_abde90.asm`` (research evidence bundle).

### Confirmed stages

- Parse `key`, `include_packed`, `packed_types` using `|OpO:list_local` (`0xabc81f`). `include_packed` starts true. The observed key check accepts Python None or an object whose exact type pointer matches the host Key type (`0xabc851–0xabc85e`). It does not use a general instance/subclass check there.
- If a `packed_types` object was supplied, get its iterator, call `PyIter_Next`, convert each element with `PyLong_AsUnsignedLong`, check errors/range, and append 32-bit values to a growing native vector (`0xabc903–0xabca61`). The accepted range-check branch admits values 1 through `0xfffffffe`. Then sort that vector (`0xabca70–0xabcbc2`). The code does not justify assuming a generic immutable tuple/list input or inferring equivalence of omitted/None/empty iterables.
- Get Manager A. Call helper `0xabde90` at `0xabcc18`. That helper obtains the database list via A slot `+0x90`, traverses linked nodes, queries each database's interface with identifier `0xee653edb`, and collects successful results into a pointer vector. It frees temporary linked-list nodes before returning.
- If `include_packed` is true, obtain the database list again through A slot `+0x90` at `0xabccee`. Skip entries that return the `0xee653edb` interface. For others, a supplied type filter may use interface identifier `0x1a19e8a6` and invoke its slot `+0x10` once per type (`0xabcdaa`); otherwise/fallback use database slot `+0x60` (`0xabcdcf`). These query interfaces remain private and opaque.
- Collect packed key vectors into a native hash-set structure. The visible insertion loop requests a **24-byte node for each candidate**, copies its 16-byte key, searches the bucket chain for a duplicate, then either links the node or releases it (`0xabce20–0xabcf18`). A capacity-adjustment helper is used before and during insertion.
- The observed bucket selection uses `instance_low32 XOR group` modulo bucket count. Equality compares all 16 key bytes as four 32-bit fields. Thus type and instance high bits affect equality but not this observed bucket selection. This can matter only if real distributions create costly chains; no collision distribution or time was measured.
- Traverse the previously collected local/change interfaces. When `key` is not None, obtain a per-interface marker via slot `+0xa0` at `0xabcfbd`. Query the interface at its `+0x18` subobject, collecting a key vector and a native set (`0xabd04e`). Sort/deduplicate the vector with `0xaee020`. For a nonzero marker, compare each candidate's returned slot-`+0xa0` value against the marker and skip values that are not greater (`0xabd070–0xabd087`).
- Reconcile two result sets: current key insertion/removal of matching deleted entries, and deleted-key insertion/removal of matching current entries, with host helpers and explicit bucket walks (`0xabd08d–0xabd306`). This supports the documented present/deleted split, but does not recover every private database's version-marker or mount-priority semantics.
- Allocate a two-element outer tuple and two inner tuples (`0xabd345`, `0xabd357`, `0xabd37e`). Traverse native hash-set buckets/chains and allocate/copy a new Key for each emitted member (`0xabd477`, `0xabd507`). Clean up native sets and vectors before returning.

### Consequences

The actual return is **`(tuple_of_keys, tuple_of_deleted_keys)`**, not two lists. Output follows native hash-container traversal after reconciliation; it is not simply the sort order of the earlier temporary vectors. Replacing the containers can change observable sequence order even with an equal set of keys.

Calling `list_local` repeatedly can repeat database discovery, input conversion/sorting, vector/set work and host Key allocation. Those are concrete candidate costs. They do not establish how often the game calls this function, whether it is a developer workflow, or whether it dominates any user-visible delay.

A useful Rust candidate, if measured, is pure set/filter/reconciliation work on **owned copies** with all required metadata and ordering rules specified. A transparent replacement is not currently qualified because the database semantics, marker meaning, precedence, thread/allocator requirements and exact ordering are incomplete. Stronger hashing is a hypothesis only if captured key distributions and measured chain costs support it.

The wrapper's initial key local is zero while its later check distinguishes None from a Key. This report does not establish safe behavior for a direct zero-argument native call, and does not recommend probing it. A higher-level Python wrapper may supply explicit None. Exact call forms should be established from authorized caller/source evidence before runtime diagnostics.

## 5. `databases` and name lookup

`databases` uses A slot `+0x90` to build a temporary linked list, allocates a Python tuple with the returned count, then for every database calls its slot `+0x50`, measures a native Unicode string through helper `0xad1970`, and creates a Python Unicode object (`0xabbe17`, `0xabbe47`, `0xabbe5b`). It finally frees the temporary list nodes. Database object ownership and the lifetime of the intermediate string pointer remain opaque; the returned strings are copied Python values.

This is an independent metadata-copy path. If repeatedly invoked unchanged, caching values could avoid work, but database paths alone do not prove precedence, identical contents, stable database handles or a content-generation identifier. No path-only cache should be used as proof that resource lookup has not changed.

`get_name_from_key` likewise creates Python Unicode from a temporary native representation. Its returned Python value is not a borrowed string pointer. A Rust bridge may copy owned primitive data; it must not retain either wrapper's transient native string backing.

## 6. Invalidation and hotload: real interfaces with incomplete guarantees

### Change registration and callback lifetime

`register_change_notification` uses the actual keyword array **`callback`, `group_filter`, `type_filter`**, not the shortened names in its docstring. It checks callable status, increments the callback reference, constructs a native filter, and calls A slot `+0x50` with true, native callback `0xabe120`, Python callback pointer and filter pointer (`0xabd669–0xabd6ec`). Registration failure has a callback decref path. Success stores the callback/filter relationship in module state and returns another reference to the **same callback object** (`0xabd77a–0xabd782`). Its “handle” is not an independently allocated integer ID here.

Unregistration looks up that callback by pointer identity in the module-state collection, errors if missing/uninitialized, calls the same A slot with false, removes stored entries, decrements the retained Python reference and returns True. This is a specific reference/lifecycle contract; it is not interchangeable with an arbitrary Rust callback token.

### Two-stage delivery

The native registered callback `0xabe120` does not directly invoke Python. It allocates a 40-byte native event, copies the 16-byte key and callback pointer, invokes an event-object reference operation, and submits that event to another opaque native interface using identifier `0xc5f3fbb9` (`0xabe151–0xabe1b3`). It subsequently performs the event object's release-like slot call.

Module initialization installs an event-handler table at RVA `0xd83aa8` / file `0xd828a8`, containing handler `0xabe060`, and registers it with that opaque interface (`0xabeb44`). The handler checks the identifier, allocates a one-element Python tuple plus a new Key, copies the event key and calls the saved Python callback (`0xabe08b–0xabe0df`). A helper subsequently prints or clears a pending Python error; on this path its flag is zero, selecting `PyErr_Print` if an error remains.

**Confirmed:** an intermediate event object and a separate registered Python-delivery handler. **Unknown:** whether dispatch is synchronous or queued in any particular context, when content changes become visible relative to callbacks, delivery completeness, ordering/coalescing, safe unregister-versus-pending-event behavior and callback thread identity. No complete cache-coherency epoch follows merely from this registration API.

The inspected callback bodies do not explicitly call Python GIL acquire/release APIs. Their shared pre/post helpers are a byte flag and error handling, not a demonstrated GIL guard. The surrounding host dispatcher may provide the required thread context; arbitrary worker-thread invocation is not qualified.

### Pack callbacks: documentation must not define the adapter

At module initialization, Manager B slot `+0x198` receives callback `0xabe3e0` and module state; slot `+0x1a0` receives `0xabe1e0` and the same state (`0xabeb01`, `0xabeb18`). These callbacks walk the module state's request and ready callback collections respectively.

Both traced routines:

1. Create a fresh Python list for each registered callable.
2. Walk an input vector with **24-byte stride**, read each element's first signed 32-bit word, convert it through `PyLong_FromLongLong`, and append it to that list.
3. Build a **two-element argument tuple** with format `(OO)`: a Python boolean and the integer list.
4. Invoke the Python callable.
5. If the result's exact type is Python bool and it is False, accumulate a false native return. A non-bool falsey value is not tested with generic truthiness on this path. The walk continues through the remaining callbacks.

The request docstring describes a pack ID plus types; the ready docstring describes tuples of type and keys. Neither matches these observed argument-building routines. The integer field's precise semantic identity is not recovered here. No code in these routines copies the purported nested key lists. Static registrations connect the routines to the exposed callback collections, so this is stronger than a string-only discrepancy.

This also means registering a new “observer” is a stateful host interaction with active return semantics. It must not silently veto or alter a pack transition. One cannot assume these are passive, complete notifications suitable for a cache generation counter. The module teardown path clears native callback hooks and handles held references, another reason not to retain module-state or callback pointers independently.

### Mutating resource controls

- `purge_cache` calls A slot `+0xc8` with zero additional arguments and returns None. Whether that purges only loaded objects, all metadata or other state is unknown. It is not a read-only benchmark primitive or established full invalidation barrier.
- `release_preload_buffers` conditionally calls B slot `+0x120`, then unconditionally calls native helper `0x891b20` before returning None. Its docstring describes freeing an optimization buffer; it is not permission to assume resource exporters survive it or to use it during passive profiling.
- `make_resource_hot_swappable` calls a separate change-manager slot `+0x28`, registering helper `0xabdd00` for a type. The helper contains the familiar normalization plus additional type-dependent key transformation, obtains opaque resource data via native interface slots, supplies it to A slot `+0x30` and performs release-like operations. One branch transforms the type with XOR `0x4a2a4645` for two tested type values. Exact paired-resource/reload semantics remain unqualified. It is not a pure invalidation notification or safe switch to enable casually.

## 7. Feasibility matrix

| Candidate | What could be saved | Gate before attempting it |
|---|---|---|
| Caller-scoped primitive metadata reuse | Repeated database traversal, enumeration, sort/unique and set reconciliation | Real repeated queries; provably stable lifetime/generation; exact order/precedence; bounded memory |
| Scalar existence-query batching | Repeated Python argument parsing/crossings; possibly duplicated native lookups | New cooperative batch consumer; copied values; normalized aliases; boolean/error parity; proven invalidation |
| Cached native enumeration values, fresh host Keys | Repeated metadata discovery/collection while retaining host result shape | Complete invalidation and fresh-object behavior; measure whether saved work exceeds cache/copy overhead |
| Rust bulk filtering/set operations after one host snapshot | Python orchestration or repeated postprocessing | Owned primitive input; exact semantics/order; enough batch size to repay crossings/copies |
| Alternative native set/hash implementation for `list_local` | Node allocations, collisions, rehash work | Measured node/chain cost; full merge/delete ordering contract; qualified host boundary; no borrowed native pointers |
| Return a previously cached tuple of Key objects | Host allocations | **Not transparent:** Keys are mutable; requires explicit cooperative API/caller contract |
| Replace host enumeration with compiled-package index | Potentially large traversal work | Full mount order, duplicate/delete precedence, local overlays, special normalization, pack lifecycle and behavioral parity, none established here |
| Rust rewrite of existing native sort/lookup alone | Unknown | Native self-time must dominate, and replacement must demonstrably improve it after all conversion costs |
| Use callbacks as a global generation counter | Possibly make value caching viable | Coverage, timing, ordering, reentrancy, dispatch thread, errors, teardown and pack return effects must be qualified first |

No raw manager, database, event, vector or Key pointer should be retained or freed by an independent Rust allocator. Python objects must remain managed by the exact host interpreter/allocator and its required thread context. The earlier Resource-buffer lifetime limitations continue to apply; metadata observations do not certify raw resource-buffer lifetime.

## 8. Runtime evidence that would justify continuing

These are future qualification requirements, **not actions run or authorized by this static pass**. Preserve unknown-build fallback until an adapter is independently qualified.

1. **Real workload attribution:** call counts and inclusive/exclusive timing by operation, filter combination, result cardinality and call site during representative loading, ordinary play, pack changes and local-resource workflows. Distinguish startup-only or development paths from frequent play-time work.
2. **Repetition and change rate:** fraction of identical queries/keys between content changes, negative existence-query frequency, query/result size distributions, memory budget and candidate cache hit rate. Avoid collecting resource bytes or unnecessary user content for timing.
3. **Cost split:** host enumeration/private native time versus sort/unique, set allocation/rehash and Python object materialization. The static N-allocation loop only helps prioritize measurements. For hashing, capture aggregate chain-length/collision statistics on authorized metadata rather than assuming key distribution.
4. **Read-only parity corpus:** obtain valid call forms from caller source or verified wrappers first. Compare exact return types, order, duplicates, normalization, empty results, errors, mutable-Key independence and missing-manager behavior across filters. Do not directly probe the suspicious omitted-key path merely to test a docstring.
5. **Lifecycle tests in an explicitly authorized controlled setup:** establish visibility-before/after callbacks, pack event arguments/return behavior, local changes/deletes, callback teardown, pending delivery and exporter lifetime. Do not trigger cache purge, hot-swappability or pack mutation under a read-only benchmark request.
6. **Batch break-even:** compare end-to-end time, including input copying, bridge entry, host materialization and memory, for the actual observed batch sizes. A fast standalone Rust set or sort benchmark is insufficient.
7. **Success and stopping conditions:** continue only if a nontrivial measured share is removable without semantic changes. Stop if callbacks cannot establish a coherent snapshot, a native ABI/lifetime remains unqualified, allocation dominates and a cooperative API is unavailable, or gains disappear in end-to-end measurements.

**Bottom line:** this pass advances from method names to actual metadata work and compatibility constraints. It supports investigating reduced repetition and cooperative primitive-data batching. It does not support enabling a private resource-manager hook, returning shared cached Keys or claiming a performance improvement for this build.
