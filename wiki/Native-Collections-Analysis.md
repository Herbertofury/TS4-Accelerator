> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

# Native collections: avoid optimizing work the game already optimized

Static analysis, 2026-10-12. No vendor code executed. No timing or game-speed claim.

## Exact input and reproducibility

Simulation_x64.dll, SHA-256 `dd3dc6a36b026fe5b162502646ff0f7c4fe7b8d8074bc867e33bdf9bb3bd1f80`, supplied game 1.128.90.1030. Preferred image base 0x0f000000; addresses below are RVAs, not live pointers. ASLR and updates invalidate absolute addresses. Evidence directory contains bounded objdump extracts and a stdlib PE-record reader; it does not load the DLL.

Module registrations were followed from PyInit__CollectionUtils (0xac2040) and PyInit__Sims4Collections (0xac27f0). Both register dictionary_intersection_values_match at 0xac1ed0. The latter registers the frozendict type, whose hash and rich-comparison slots point to 0xac2060 and 0xac2100. CPython 3.7 type-layout interpretation is cross-checked with registration and imports: https://raw.githubusercontent.com/python/cpython/v3.7.0/Include/object.h . This is not a claim that a stock interpreter can load these modules.

## 1. Dictionary intersection already chooses the smaller dictionary

The native function parses two objects. Either argument being None short-circuits to True. Otherwise it checks dictionary types, gets both sizes, swaps its local references so it enumerates the smaller dictionary, walks PyDict_Next, and probes the other through PyDict_GetItem. Only overlapping keys have their values compared through PyObject_RichCompareBool with Py_EQ. Missing keys continue; unequal values return False; exhaustion returns True.

This is native keyed lookup, not a naive quadratic Python nested loop. An equivalent Rust loop retaining the same Python API calls would not eliminate hashing, value comparisons or crossings into Python object behavior. No call frequency has been established.

Potential improvement requires evidence of repeated identical queries and a valid ownership/mutation contract. Dictionary mutation, arbitrary key hashing, arbitrary value equality, subclasses, None behavior, exception state and comparison ordering must be preserved. The observed compare result branch tests zero rather than separately handling negative error returns; this is a compatibility investigation item, not a proven user-visible bug or permission to silently alter behavior.

## 2. frozendict already caches its hash

Hash function 0xac2060 first reads a signed 32-bit cached value at object offset 0x30. A value other than -1 returns immediately. The first-hash path creates PyDict_Items, builds a frozenset from it, calls PyObject_Hash, transforms the low 32 bits with XOR 0x604504fd, avoids the -1 sentinel, and stores the result. Temporary objects are decreferenced. Allocation occurs on this first-hash path, not on every subsequent hash.

Equality/inequality at 0xac2100 uses a same-concrete-type check and cached hashes as a rejection filter, then delegates to dictionary rich comparison for equal hashes. Hash equality is not treated as proof of dictionary equality. Other comparisons delegate to the dictionary type.

A replacement must retain signed-width and sentinel behavior, error propagation, type comparison semantics and actual equality verification. Replacing the hash with a faster unrelated hash would change observable behavior. An alternate first-hash implementation also needs to preserve object hashability and error semantics. Static evidence alone does not justify one.

## Decision

Do not prioritize blanket Rust replacement of these two helpers. First measure their call counts, first-hash allocation frequency, time and caller context on the exact build. If first-hash construction is material, investigate a contract-equivalent allocation-reduction experiment with adversarial object/exception tests. Otherwise spend effort on proven redundant enumeration, decoding or load-critical blocking work. Keep internal adapters disabled until build identity, ABI, lifetime, thread/GIL and fallback qualification are complete.

Evidence: module-methods.json; dictionary-intersection.txt; frozendict-hash.txt; frozendict-equality.txt; module initializer extracts; read_records.py. No runtime hooks installed and no source checkpoint modified.
