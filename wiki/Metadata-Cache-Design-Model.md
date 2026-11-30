> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

# Immutable resource-key snapshot cache: offline design model

**This is a standalone design/model experiment. It is not an engine adapter, monkey patch, production optimization or demonstration of TS4 speedup.** It uses Python standard library only and synthetic inputs. It neither imports nor executes vendor code. Its `MutableKey` is an ordinary Python dataclass, not TS4's host Key, allocator or ABI.

The static analysis motivating this model found that host `list` builds a tuple of mutable Key objects, `list_local` builds a tuple of two such tuples, and callbacks do not establish an authoritative content generation. This model explores what safe value reuse could look like **if that missing generation contract were supplied externally**.

## Run

Requires an existing Python 3.10+ interpreter. No installation is needed.

```sh
cd /path/to/ts4-metadata-cache-model
python3 -m unittest -v
python3 run_demo.py
```

`test-results.txt` and `demo-results.json` record the supplied run. These are model tests and synthetic operation counts, not game parity or performance tests.

## What the model guarantees within its assumptions

- Copies input key values into validated `FrozenKey(instance, type, group)` records: unsigned 64-, 32- and 32-bit fields.
- Keeps the exact supplied order and duplicate positions. It performs no sort, deduplication, mount resolution, special-type normalization or deleted-key reconciliation.
- `enumerate_keys` returns a tuple of fresh mutable value objects. Every position gets its own new object, including duplicate values.
- `enumerate_local` returns a tuple of two tuples, preserving both supplied groups independently. An item can remain in both groups: this model does not guess host present/deleted reconciliation.
- A caller's mutation of a returned Key cannot contaminate the private snapshot or a later result. Mutating the input objects after copying also cannot alter the snapshot. Neither property proves the snapshot still matches a changing external source.
- Stores positive and negative existence results separately from enumeration. `exists(domain, key, loader)` requires a type-sensitive immutable domain token naming the manager/source, lookup operation and normalization policy; different domains cannot share answers. An incomplete/filtered list is never treated as proof of nonexistence.
- Clears both stores when the authoritative generation changes. Checks generation on entry and again before publishing/returning, including hits and over-budget results. A generation-spanning build raises `GenerationChanged` and is not retained or returned.
- Invalid generation values, observed rollback and generation-reader failures fail closed and clear retained state. Generations must not wrap or be reused.
- Retention is limited by total saved key positions, snapshot-entry count and existence-entry count. Over-budget results bypass retention and are returned in full. There is no truncation, partial saved result or silent eviction of older entries.
- Query identities are immutable type-tagged primitive/tuple tokens. For example, True, 1, None and an explicit omission token remain distinct. Arbitrary custom hash/equality code and mutable query objects are rejected. Enumeration and local-result operations have separate cache namespaces.
- A model-local lock serializes cache operations. It does not establish an engine thread-safety or GIL contract.

The model's validation and error behavior are its own. They do not claim to duplicate the host's parser, special cases, conversion rules or allocation-failure behavior.

## Required authority and consistency assumptions

1. A cache instance belongs to one authoritative generation/lifecycle. Multiple existence domains are allowed only when their explicit domain tokens distinguish source/manager, operation and normalization policy, and the generation authority covers changes to all of them. The caller must supply complete query identity, including every relevant filter, option, omission-versus-explicit distinction, output policy and any source identity needed for the cache's scope. Reusing a query or domain token for different loader meanings violates the contract. Different loader functions may share an identity only when their authoritative source and semantics are identical.
2. `current_generation()` must report an authoritative monotonically increasing, non-reused nonnegative integer. It must cover all changes that affect either enumeration or existence, including negative answers. The model cannot detect a source change that fails to change this generation, or an unobserved ABA sequence.
3. Source visibility and generation reads must obey a consistency protocol. For example, load from an immutable versioned view, or hold an appropriate source read lock over the query. Merely incrementing a counter sometime after edits is insufficient: it can leave a window where a mixed/new result is labeled with an old generation. The cache's own lock does not lock an external source.
4. The caller owns retry policy after `GenerationChanged`. This model rejects the result rather than automatically retrying forever while the source is moving.
5. Input iterables must be finite. Limits bound **retained logical counts**, not Python heap bytes, query-token byte size, transient build memory, returned-output size or loader behavior. Preserving complete output can require substantial transient/result memory even when caching is bypassed.
6. `exists` keys remain exact raw copied values here, scoped to the required explicit domain token. If a particular source operation uses canonicalized aliases, the caller/qualified adapter must own that policy consistently. Other operations may have different rules. This model does not silently import the observed engine existence normalization into all APIs.

**No TS4 callback has been proven to provide these assumptions.** In particular, the traced change callback passes through an intermediate event path, and pack callbacks have active boolean return semantics. This model does not register callbacks, infer epochs, trigger reload/purge, or inspect live process state.

## Costs retained and possible benefit

On a stable-generation hit the synthetic source loader is skipped. The model still performs query/generation checks, traverses the saved values, creates tuples and allocates one fresh mutable Key value for every returned position. Duplicates retain both their positions and their per-position allocation cost. First builds also copy/validate the entire result and may temporarily hold source, immutable and output representations together.

A production host adapter that preserves mutable-Key independence would likewise retain host result-materialization cost. These Python dataclass timings would not predict the cost of TS4's native Key allocator. Real benefit would require evidence that avoidable repeated native discovery, sorting/reconciliation or scalar crossings dominate enough time to repay cache checks, copies and memory. This model makes no FPS, loading-time, memory-byte or speedup claim.

If Python/host object creation dominates, a cooperative primitive-batch consumer may be more useful than caching a full host-shaped result. That would be a separate API design and authorization decision, not a transparent implementation change here.

## Tests

The included tests cover:

- Duplicate-heavy unsorted inputs; exact order and both result shapes
- Fresh identity per output position and across calls; input/output mutation isolation
- Positive/negative existence invalidation, mutable input-key changes and independent manager/normalization domains
- Generation changes during generator iteration, blocked builds, scalar loads and cache hits
- Fail-closed authority exceptions, invalid generation values and rollback
- Zero/full/oversized retention budgets with complete results and no truncation
- Loader errors, malformed local-result shape, key widths and exact-bool results
- Type-sensitive immutable query identity and operation namespace separation
- No implicit existence inference or cross-operation key normalization
- Model-local concurrent same-query calls
- A seeded 200-case adversarial sequence (400 cache calls) across 20 generations, checking value preservation and retention bounds

No test imports `_resourceman`, reads vendor binary inputs, contacts an external service or exercises a live game.

## Files

- `snapshot_cache_model.py`: isolated implementation
- `test_snapshot_cache_model.py`: standard-library unittest suite
- `run_demo.py`: small synthetic operation-count/behavior example
- `test-results.txt`, `demo-results.json`: recorded run outputs
- `verification.json`: interpreter, result and artifact hashes

Unknowns still blocking any host integration include authoritative invalidation, callback ordering/completeness/threading, special-key semantics, native order/precedence, actual workloads, allocator/ABI ownership and end-to-end performance.


Verification: 34 host-model tests passed; independently rerun. These do not establish an engine invalidation contract or a game-speed result.
