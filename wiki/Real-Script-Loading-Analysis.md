> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

# Real-script loading analysis: narrower targets, stronger correctness requirements

13 October 2026. Static evidence only. No game process, packaged script, DLL, executable, native extension, pickle, or tuning resource was executed or imported. No deployment or engine modification. No measured or predicted game speedup.

## Decision

The supplied scripts reveal two concrete opportunities beyond the earlier binary research: redundant XML parsing in the local instance-tuning path, and repeated linear membership checks in an already-cached resource list. Both deserve measurement, not immediate activation. They do not remove the substantial native asset, object creation, callback, service, and zone-loading work that remains after package discovery.

For this supplied Magic-Bot sample, package/asset I/O and registration should stay ahead of an XML rewrite: its separately audited 369 packages contain 31,121 resources, including 15,988 CAS-part records, with a large mesh/image population. This is not evidence of a tuning-heavy workload. A future 100,000-file collection can have a different mix; first count its actual resource classes.

Keep the owned accelerator's lossless physical-shadow approach as the baseline. Do not claim its warm manifest cache is a warmed game simulation. A lower-risk next deliverable is a phase-specific measurement contract and targeted owned prototypes; a complete persisted Python object graph or generic bypass of tuning callbacks is not justified.

## Scope and reproducibility

The corpus has 3,265 `.pyc` members: base 420, core 121, simulation 2,724. All carry magic `420d0d0a`, integer 3394, recognized by xdis as CPython 3.7.0-compatible bytecode. This identifies a bytecode format, not the exact embedded runtime patch version. The host was Python 3.12.14; its own `dis`/`marshal` was not used to decode this foreign bytecode.

Official [xdis 6.3.0](https://pypi.org/project/xdis/6.3.0/) was downloaded as a wheel, its package entry point and cross-version loader/unmarshaller were inspected, and it was installed only in a separate analysis-tool directory. The loader was invoked on in-memory ZIP member bytes with portable code objects and file-offset capture. Target ZIPs never entered `sys.path`. Tool wheel SHA-256: `5eca081e4d33d077068d3da28330965ad4cc1f11da32f11773950aa492bad223`.

3,260 modules and 70,944 portable code objects were parsed. xdis rejected five nonfocus modules: base `lib/plistlib.pyc`, `lib/uuid.pyc`, `lib/_pydecimal.pyc`; core `google/protobuf/internal/type_checkers.pyc`, `google/protobuf/internal/wire_format.pyc`. They are recorded as parser limitations, not proof of corrupt game files. All focused loading/cache/tuning modules parsed successfully. The separate corpus audit reports clean ZIP CRCs.

Archive SHA-256 identities:

- base.zip: `5e53e2a5622fa8806f92d8b75a5639ad4b83d49dbaad4add602a411421d02594`
- core.zip: `641e9233c44763b0103517ed40da37186fcd10df76143896d6bf3c497a38690b`
- simulation.zip: `b97d71bb8c92116b4320ed640f5d3f06c3e4f1e3fb2f7dfd5fea5f924d0324ec`

`EVIDENCE.json` provides each selected member's SHA-256, function name, original line metadata, exact `.pyc` code-byte offset, and sparse symbol assertions. The reproducible checker passed 27 function anchors / 84 assertions and checked each selected code-byte slice against the original member. References below use decimal bytecode offsets relative to the named function, not native RVAs. The report is authored analysis; it does not redistribute vendor source or whole disassemblies.

## 1. Proven startup phases and existing optimization

`core:paths.pyc:init`, offsets 738–772, creates and loads the merged-tuning manager. Its loader enumerates combined-tuning resources and populates dictionaries/indexes.

`simulation:services/__init__.pyc:start_global_services`, offsets 202–248, instantiates managers for the registered tuning definitions and adds a `TuningInstanceManager`. Offsets 252–278 place `FinalizeTuningService` after it, along with interning-stop and other services. `areaserver.c_api_server_init` calls this global startup; its separate init-tick calls the core service-start tick. This is distinct from the later zone initialization and spin-up paths.

`core:sims4/tuning/instance_manager.pyc:TuningInstanceManager._execute_gen` has explicit global phases:

1. Create instances across managers, offsets 44–84.
2. Populate class tuning across managers, 150–188.
3. Invoke registered callbacks, 198–298.
4. Run pack-loaded callbacks or initial on-start work, 300–402.
5. Release native preload buffers, 424–458.

The create/populate phase separation is a real dependency barrier: other classes can exist before their fields/references are filled. The callbacks build further derived state. Moving work across these barriers requires an equivalence proof; merely serializing the final fields or parallelizing every class does not provide one.

The incremental entry point advances the generator until completion or an elapsed-time limit (`update_incremental_start`, 10–38). The module initializes that interval to 0.25 seconds. Changing the interval changes responsiveness/scheduling; it is not evidence of reduced work. There is already an opt-in `calculate_stats` flag and per-manager timing/callback instrumentation. Their runtime availability and overhead still need testing, and they do not alone cover native asset I/O.

## 2. Strongest new redundant-work target: local instance XML

`serialization.create_class_instance`, 14–26, first rejects locally deleted keys. For a locally overriding resource, offsets 28–76 use `ResourceLoader.load` and `ETreeClassCreator.feed`. That `feed` calls `ElementTree.parse` before reading the root's module/class/name and generating a tuned type. For a combined resource, the function instead uses an already-loaded node, 80–106.

In the later population phase, `serialization.load_from_xml`, 58–106, again uses `ResourceLoader.load` and `ETreeTuningLoader.feed` for the local resource or explicit reload. The latter again invokes `ElementTree.parse`. Thus, for a local instance that successfully survives creation and reaches population, the unmodified visible path performs two independent parse calls. These are conditional paths, not proof that every package or resource parses twice or that both calls reach storage/decompression.

`resources.ResourceLoader.load` chains raw load and cooking. `load_raw`, 6–22, calls the native resource loader. `cook`, 8–20, explicitly requests `bytes(resource)` and wraps it in `BytesIO`. At least the conversion/wrapping operations are explicit; their exact underlying copy count and native cache hits were not measured.

Candidate experiments:

- A bounded, startup-scoped parsed representation that avoids the second parse only for a proven unchanged winning resource and an equivalent consumer contract.
- A validated metadata-only first pass that avoids building the full tree used only to recover class-root attributes. It must still preserve full-document error acceptance/timing where observable.
- An immutable parsed representation with fresh compatible node views, if consumer mutation/identity behavior can be proved.

Do not simply retain and hand back the same mutable ElementTree. Script mods can replace loader/parser/template behavior, and tuned callbacks may alter process state between the phases. The original path has two separately created trees and two native resource loads. Preserving data bytes is insufficient to preserve arbitrary hooks, identity, mutation, exception, and reload behavior. Without a qualified contract, the candidate must decline and use the baseline. A small sample of conventional CC cannot establish universal mod compatibility.

## 3. Combined tuning is already packed and deduplicated

`MergedTuningManager._load_combined_file_by_key`, 34–76, checks `is_binary_merged_tuning` and constructs `_tuning.BinaryTuning`, retaining it in `binxml_list` and taking its root. Only its alternate branch, 78–100, cooks the Resource and parses XML. This closes the earlier binary-only uncertainty: the native packed-tuning implementation is actually selected by a visible Python loading branch.

The prior native evidence established that BinaryTuning retains a native Resource, uses packed tables, and caches string objects. The script additionally holds merged/indexed nodes and, by default, constructed tunable values. `get_tunable`, 6–38 and 156–170, keys that constructed cache by `(index, tunable_template.cache_key)`. Adding a second global cache here would overlap existing behavior and could break intentional sharing.

`serialization.finalize_tuning`, 0–4, first completes deferred loads. If resource reloading is disabled, 36–54 clears the merged manager; 70–120 cleans transient tuning attributes. Retaining every parsed node across sessions or indefinitely in-process would oppose a deliberate lifetime boundary and inflate memory. Any new cache needs byte and entry budgets, phase-scoped release, and a separate proof before extending lifetime.

## 4. Narrow algorithmic opportunity: cached list membership

`resources._get_resource_list` calls native resource enumeration by group/type. The module decorates it with `cached` at 452–462; enumeration is therefore already reused through that decorator. `does_key_exist`, 0–30, normalizes the queried key, obtains the cached result, then performs membership with `in`. Prior native evidence identifies the result as a Python list, making successful late-position and absent-key checks linear in that list's length.

The actual tuning consumers are visible: `TunableResourceKeyReferenceBase._does_resource_key_exist` and `TunableResourceKey.load_etree_node`. The latter, offsets 28–64, can record a tuning dependency and raise `UnavailablePackSafeResourceError` when absence is established. Negative answers are consequential for pack-safe tuning; falsely returning present or absent changes behavior.

A separate immutable-value membership index per exact native query/generation could remove repeated list scans without changing public list ordering or ownership. Preserve normalization, type/group scope, native equality semantics, key mutability, and existing invalidation. Do not substitute the accelerator's Mods-only TGI table for the complete engine query: base-game/DLC/other resource domains also participate. Static callers prove relevance, not invocation frequency or critical-path cost.

The existing `caches` decorator uses a process-global generation: `clear_all_caches` increments it; `cached.wrapper`, 20–42, clears stale entries on next use. That is observable script-cache invalidation, not an authoritative native resource-mount generation. It does not prove every native mutation is covered or that persisting results between launches is safe.

## 5. No-loss invalidation is broader than file timestamps

Concrete lifecycle events and distinctions to preserve:

- Combined keys versus local override keys versus locally deleted keys. The loader calls `list_local(key=..., packed_types=...)` on supported API versions and keeps present/deleted sets separately. `get_all_res_ids` starts with combined records, unions local keys, and subtracts local deletions (offsets 18–114). Deletion is not an ordinary missing-file condition.
- Full type/group/instance identity and manager remapping. `_create_class_instance` registers a key constructed from type/instance (56–82), retaining an original nonzero-group key in `_remapped_keys` (86–100). Population consults that mapping. A single collapsed group-free key cannot replace every domain.
- Pack availability, skip-pack choices, load and unload. `InstanceTuningManagers._hot_load_unload_packs` clears general caches (0–6), resets a posture-name cache, prepares merged data, disables constructed-value caching during retuning (126–130), and finalizes again. Its `finally` restores the flag. Existing dependency data is used to reload referrers. Merely checking whether a particular package file changed misses these events.
- Tuning-code reload and resource notifications. Reload commands invoke `TUNING_CODE_RELOAD`, reload changed keys and dependent keys, refresh definition tags, and refresh local-work classification. The file-change service/handler routes native notifications, but neither those scripts nor the earlier native investigation establish exhaustive native generation coverage.
- Parser/template/script identity and semantics. Persistent derived tuning depends on the scripts, template cache keys, patches, script mods, parser behavior and available resources, not only XML payload hashes.
- Resource and view lifetime. Packed tuning retains native Resource ownership. Node reuse cannot outlive the owner or survive clear/finalize/reload without a valid replacement lifetime contract.
- Error behavior, deferred loads, callback order and manager readiness. Missing/invalid resources and unavailable packs are explicit branches. A faster path must reproduce them rather than return a plausible default.
- Budget and freshness races. Build derived data against one generation, recheck before use, and discard rather than publish mixed generations. Eviction must not expose partial derived state.

An exact no-loss persistent cache therefore requires authoritative complete input/generation identity, a compatible parser/consumer contract, atomic publication, and baseline fallback. The current script evidence does not supply that complete authority.

## 6. Existing animation caches contain useful locality safeguards

The animation constraint and boundary-condition caches already exist and are versioned resources. Scripts read their headers and then use pickle loading; this investigation inspected only bytecode and never loaded those pickles.

`InteractionInstanceManager._use_animation_constraint_cache`, 94–116, selects rebuilt constraints for dirty classes; it filters unavailable postures and clears its transient cache afterward. `Asm.__init__`, 84–96, sets a dirty flag based on `resources.localwork_no_groupid`. `Asm._make_boundary_conditions_list`, 140–200, controls reuse using cache policy, dirtiness and keys already rebuilt for local work; otherwise it rebuilds.

Important limit: `cache_localwork` requests `list_local(..., include_packed=False)`. Do not equate this set with every Mod package or with the merged manager's separate local override set. These are distinct query domains. The visible safeguards require baseline parity of native locality classification; their presence does not establish how every packaged CC resource is classified. A rewrite that erases locality to force baked-cache hits can return stale animation behavior.

## Ranked options and promotion gates

1. **Measure the actual remaining phases.** Separate preparation, native registration/indexing, tuning raw-load/parse, type generation/population, callbacks/finalization, main-menu readiness, zone spin-up and live simulation. Count query sizes/membership positions, repeated resource keys, packed/text branch frequency, cache misses, native bytes/decode time and peak memory. Prefer bounded aggregate counters; do not log every resource by default at 100k files.
2. **Qualify repeated membership and local XML work.** These now have exact script call sites. Prototype on owned inputs first; qualify error, mutation, key, hook and lifetime semantics before integration. Rank by real measured contribution and corpus composition, not code elegance.
3. **Optimize actual startup asset reads.** A measured bounded hotset, placed/read efficiently in accelerator-owned outputs while preserving index/TGI and compressed payload semantics, could complement index prewarm. Do not prewarm a terabyte of unused textures. Native preload buffers already exist and are explicitly released after tuning; any new preloader must first establish overlap and residency effects.
4. **Consider immutable lower-level resource-query snapshots.** Keep changed/deleted/local/pack domains distinct and prove native generation authority. Existing metadata models remain a design aid, not a live engine adapter.
5. **Defer broad tuning-object persistence, blanket parallel callbacks, or forced baked-animation-cache reuse.** Their dependency/lifetime/mod contracts are not proved. Skipping work is not an acceptable speed strategy when all CC and gameplay must remain correct.

## Correlation to the owned accelerator and scale ambition

Reviewed source lineage: `combined-v2/source`; it was not edited. References are relative to that tree:

- `crates/ts4accel-core/src/scanner.rs:275–312` rechecks strong source identity before reusing package parse metadata; this does not cache tuning objects.
- `crates/ts4accel-core/src/prewarm.rs:27–114` warms DBPF headers and index ranges, explicitly not XML trees, meshes or texture payloads.
- `crates/ts4accel-cli/src/main.rs:273–292` distinguishes warm manifest reuse and skips full generated-index prewarm on the ordinary warm fast path unless requested.
- `runtime/src/dllmain.cpp:14–27` installs the compiled snapshot and physical path redirection; its status describes a staged snapshot for a verified adapter. No script tuning consumer was found wired to it.
- `crates/ts4accel-core/src/shard.rs:423` builds the physical shadow; verification begins at 938. Package packing preserves payloads and reduces package-open/index work. It does not inherently reduce per-resource tuning population or callback count.

The prior preparation-controls results (prepared deletion, capacity control, portable proof) are narrower owned preparation evidence. They must remain separate from actual game loading claims.

At 100,000 files / eventual terabyte scale, distinguish three axes: filesystem/package count, indexed-resource count, and bytes actually demanded. First preparation may copy/verify substantial payload bytes; unchanged metadata reuse avoids repeating only qualified work. A cold game still needs its demanded bytes and object construction. A warm OS page cache, warm accelerator manifest, and in-process tuning cache are different states. Report them separately; do not extrapolate a small synthetic metadata speedup into an instant terabyte cold load.

## Acceptance matrix for a future live candidate

Required cohorts: baseline/accelerated; cold/warm/incremental; no mods, supplied CAS-heavy sample, tuning-heavy mods, script mods, missing packs and pack transitions, different load orders, duplicate/deleted keys, resource notifications and tuning reload, malformed tuning, memory-pressure eviction, create/populate interruption, and save/load/zone transition parity. Compare resource-query domains and errors, class/tunable output, callback trace/order where contractual, readiness endpoints, and bounded memory. Any incompatible or unqualified path falls back unchanged. An engine build or script change invalidates qualification until checked again.
