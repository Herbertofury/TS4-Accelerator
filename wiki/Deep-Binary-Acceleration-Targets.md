> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

# Deep binary acceleration targets

Static investigation of the supplied 1.128.90.1030 game build, 12 October 2026. Simulation SHA-256: `dd3dc6a36b026fe5b162502646ff0f7c4fe7b8d8074bc867e33bdf9bb3bd1f80`. No vendor code was executed, no engine hooks were enabled, and no game-speed gain has been measured.

## What changed

This pass follows registrations and instructions beyond strings and exported names. It identifies concrete native paths for codec dispatch, package header/index loading, resource enumeration, binary tuning and already-optimized collections. It also corrects assumptions about what the game lacks.

## Ranked next investigations

1. **Codec-boundary qualification.** The registered compressed-resource codec offers a more concrete selective native/Rust experiment than blanket rewrites. First establish actual call counts, byte sizes, total decode time, caller threads and critical-path contribution. Prove exact input/output, stream-end, error, buffer, lifetime and allocator behavior before comparing alternative implementations. Language choice alone establishes no speedup.
2. **Repeated resource enumeration.** Native metadata gathering and fresh Python Key construction can still be expensive when repeated. Investigate same-query frequency and immutable native-key snapshots with authoritative invalidation. Preserve fresh mutable Key objects, result ordering, changed/deleted distinctions and callback return behavior. Cache reuse cannot rely on an incomplete notification contract.
3. **Package I/O and scheduling.** There are native cache, enqueue and wait paths, including priority and conditional offset-related ordering. Establish which branches run and where waits occur before proposing a second scheduler or prefetch layer. A synchronous ReadFile backend alone does not prove the main thread performs it.
4. **Binary tuning allocation and access.** Tuning includes packed tables with resource ownership and Python-object caches. Measure misses, allocations and repeated accesses; do not model every tuning load as text XML parsing or substitute raw bytes for managed Resource objects.
5. **Collections: lower priority.** Dictionary intersection already enumerates the smaller dictionary, and frozendict already caches hashes. Do not spend effort reimplementing these without timing evidence.

## No-loss acceptance gates

- Exact build identity, ABI, object lifetime and thread/GIL qualification.
- Baseline pass-through on unsupported resources or unqualified conditions.
- Differential behavior tests including malformed/truncated data, output boundaries, exceptions, mutation, ordering, reload and pack changes.
- Bounded memory and instrumentation overhead, without omitting content or simulation work.
- Repeated matched cold/warm/incremental loads and gameplay frame-time tests. Report preparation time separately from game time.
- Preserve originals, rollback and save/load compatibility. Any speed candidate that causes meaningful regression remains unpromoted.

## Detailed findings

- [[Native Loading Boundaries]]
- [[Resource Lookup Deep Analysis]]
- [[Native Collections Analysis]]

These are research qualification targets, not shipping patches. Repository source lineage and the separately recovered candidate checkpoint remain distinct; publishing this documentation does not merge or deploy code.


## Implementable next-step artifacts

- [[Decoder Contracts and Tests]] ranks zlib-ng, zlib-rs and libdeflate by exact contract risk and specifies 24 differential-test families. Candidate-only acceptance of malformed input is a parity failure; fallback-on-error does not solve it. Subsequent zlib-ng candidate host tests are now recorded below; vendor parity remains unrun.
- [[Metadata Cache Design Model]] documents an isolated value-cache model with 34 passing host tests, fresh mutable outputs, separate existence domains and generation-change rejection. No engine generation authority has been proved.

- [[Host Zlib Fixture Corpus]] supplies 221 deterministic owned inputs. Host zlib 1.3.2 passed 171 expected accepts and 31 expected rejects; 19 cases are observation-only. This is not bundled-vendor or candidate equivalence, and Python does not expose the exact one-call native contract.

- [[Native System Zlib Reference]] runs the exact one-call pattern on installed Linux zlib 1.3.1: 546 cases pass across three harness builds and an independent rerun, including native zero-capacity, guard controls and allocation failures. Failure writes beyond reported total_out were observed. Windows/vendor/candidate parity remains untested.


## Executed candidate follow-through, 13 October

- [[Zlib ng Qualification]]: official 2.3.3 generic and dispatched builds, 3,276 fresh checks plus 108 reset checks across three libraries/builds, independently reproduced. Logical outputs pass the corpus; generic success-slack differences and allocator/failure differences remain explicit.
- [[Decoder Synthetic Benchmarks]]: 1,296 measured batches, balanced randomized rounds, fresh and reused contexts separated. Medium/large cases improve selectively; fresh tiny calls regress and generic stored-block cohorts regress. No universal replacement or game-speed claim.
- [[Parse Cache Repair Rust Validation]]: 83 Linux workspace tests, including 16 repair tests, plus formatting, Clippy and release build now pass. These are actual Rust checks, not prior models; Windows/game gates remain open.

- [[Codec Caller Observability]] establishes a conditional DBPF consumer that retains the full declared output length after a nonzero-result test, including -1 or a positive short result. This invalidates blanket assumptions that slack/failure writes are invisible. Runtime selection/prevalence remain unproved; do not silently change that behavior as an optimization.


## Additional owned-work qualification, 13 October

- [[Rust Writer Cursor Qualification]]: actual Rust writer, 81 tests in both profiles and 720 byte-identical synthetic timing outputs; large/buffer-boundary tails retained as inconclusive.
- [[Combined Rust Preparation Candidate]]: cache repair plus writer, 97 debug/release tests, exact complete-source reconstruction; no Windows/game deployment.
- [[Journal Refresh Rust Validation]]: separate 84-test correctness candidate; final portable/config proof and native behavior remain open.
- [[Physical Shadow Snapshot Audit]]: source-backed staging/generation costs and absent physical lookup consumer; safety seal/source proofs are independent and must remain intact. This audit proposes work, not measured gains.
