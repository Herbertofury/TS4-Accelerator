> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

# Capacity-only control: peak recovered, timing remedy not supported

13 October 2026. Completed focused mechanism experiment. **No promotion or default integration.** All 864 timing processes, 288 separate allocator processes and 54 untimed parity/fault runs passed. All samples and adverse results are retained.

## Main result

The control removes observed decoded-vector slack and recovers the corresponding logical-live Rust peak. It does not demonstrate a speed remedy for the 65,000-entry downstream regression.

- At 65,000 entries, decoded capacity changes from 104,856 to 65,000. Median peak changes from 14,633,825 frozen-lazy bytes to 13,039,585 shrink bytes; frozen eager is 13,039,601. The reduction is exactly the 1,594,240 spare vector bytes established by the separate diagnostic.
- Despite that recovery, shrink/frozen-lazy primary time is +0.01% with exploratory paired 95% interval [−5.35,+4.25], slower in 9/18 triplets. Shrink still regresses +7.71% [2.91,17.38] versus frozen eager, slower in 14/18. This does not prove zero timing effect; it fails to support shrinking as a sufficient speed fix.
- Adverse shrink/frozen-lazy signals: +5.44% [0.70,7.69] at 100,000 and +7.54% [1.55,12.51] at already-tight 26,214. The latter has identical capacities and gross requests. Codegen, layout, schedule and sampling effects are not separately isolated; do not invent a capacity-based performance explanation.
- BOTH_VALID remains +13.46% [6.83,15.92] slower than eager. Its raw payload lifetime is untouched and its median shrink peak is about 21.05 MB versus 12.11 MB eager. The entries are already tight; the lower observed peak relative to frozen lazy is not evidence of a compaction mechanism for this negative control.
- No shape has an exploratory shrink/frozen-lazy primary interval wholly below zero. There is no basis for a workload cutoff, automatic fallback threshold or production shrink promotion from these results.

## Method, exact boundaries and uncertainty

Three actual Rust arms: frozen v2 eager, frozen mixed candidate lazy, and a fresh copied candidate with only successful unique-row hit entries.shrink_to_fit. Separate source trees/targets, six distinct executable hashes, embedded labels/source identities, wrong-arm rejection and actual per-record capacity controls establish effective arms. All encodings, aliases, raw proofs, source fences and default eager callers remain unchanged.

Sixteen diagnostic-selected shapes: binary lengths around 26,214/52,428/104,856 plus 65,000/100,000; two JSON sizes; dual-valid 16×4096; empty; cached None. These are selected mechanism controls, not unseen holdouts or a broad workload certification. Eighteen randomized balanced independent triplets per shape, six permutations three times, seed 2026101313. Six separate no-clock allocator triplets per shape.

Primary interval: cache load + scan + manifest update + snapshot with a fresh empty snapshot workspace and compile-only decision. Complete raw-cache destruction, compaction, repair completion and downstream work are inside. Returned report/proofs/stats/snapshot report remain live at endpoint. Secondary load+scan is the sum of in-interval phases, not a separately reset benchmark. Startup/config/schema/workspace/pool initialization and warm/reset copies are excluded, as are shadow construction/full CLI preparation, ordinary warm shortcuts and game work. Extra comparison/fences/serialization happen afterward.

Warm source/database pages, four pinned CPUs, four Rayon workers. Exact semantic report bytes, logical SQLite dump, snapshot bytes, update stats and fences match. Capacity diagnostics are separately checked after the interval and intentionally differ; no semantic field is normalized. All fixture databases and Mods directories are freshly owned by this study and do not depend on the previous study inputs.

Median paired percentages differ from ratios of marginal median times. Intervals use 10,000 paired bootstrap resamples, are exploratory and have no multiple-comparison correction. With only 18 samples, nearest-rank P95 equals the maximum; tail values are descriptive, not stable guarantees. The JSON 65,000 shrink maximum 71.649 ms is retained. Older studies are not pooled with this run.

Rust allocator accounting measures requested logical-live bytes with concurrent instrumentation, not physical memory/RSS. Native SQLite allocations, mappings/stacks and allocator-retained pages are excluded. Reallocation contributes the complete new requested size to gross accounting: at 65,000, gross requests increase from 29,268,091 lazy to 31,868,091 shrink despite the lower peak. This is not evidence of 2.6 MB of physical copying.

## Complete primary timing comparisons

Times are marginal medians in milliseconds. Percentage columns are paired medians with exploratory 95% interval; positive means slower.

| Shape | Eager ms | Lazy ms | Shrink ms | Lazy/eager % [95%] | Shrink/lazy % [95%] | Shrink/eager % [95%] | Shrink slower/18 vs lazy |
|---|---:|---:|---:|---|---|---|---:|
| BOTH_VALID | 22.501 | 25.717 | 24.058 | +19.14 [+10.17,+29.67] | -5.12 [-15.60,+1.67] | +13.46 [+6.83,+15.92] | 5 |
| binary_100000 | 33.847 | 31.087 | 32.515 | -7.75 [-12.52,-4.98] | +5.44 [+0.70,+7.69] | -3.81 [-9.60,-0.06] | 13 |
| binary_104855 | 35.298 | 37.306 | 36.490 | +4.38 [-1.04,+10.56] | -1.96 [-4.47,+1.22] | +3.61 [-1.18,+6.13] | 6 |
| binary_104856 | 35.480 | 36.769 | 36.449 | +1.61 [-1.38,+11.78] | -0.04 [-3.26,+2.13] | +1.72 [-1.12,+6.61] | 9 |
| binary_104857 | 33.895 | 36.339 | 35.860 | +9.48 [+1.68,+15.61] | -0.88 [-4.09,+2.11] | +7.69 [+1.99,+13.37] | 8 |
| binary_26213 | 9.412 | 9.223 | 9.566 | -1.92 [-5.62,+3.55] | +1.99 [-1.19,+7.37] | +2.20 [-4.52,+5.43] | 11 |
| binary_26214 | 9.481 | 9.308 | 9.965 | +0.49 [-7.17,+3.11] | +7.54 [+1.55,+12.51] | +5.87 [-2.16,+11.38] | 14 |
| binary_26215 | 8.652 | 9.490 | 9.704 | +10.26 [+9.41,+12.67] | +0.74 [-3.15,+3.58] | +11.82 [+9.85,+13.92] | 9 |
| binary_52427 | 18.150 | 18.531 | 18.966 | -0.24 [-2.15,+2.52] | +4.98 [-0.10,+7.96] | +2.41 [-2.01,+13.47] | 13 |
| binary_52428 | 18.316 | 18.003 | 18.050 | -0.31 [-4.97,+5.85] | -1.02 [-5.56,+4.50] | -0.95 [-3.35,+3.08] | 7 |
| binary_52429 | 16.745 | 18.347 | 18.259 | +10.42 [+2.42,+17.61] | +0.30 [-5.58,+3.10] | +9.47 [+2.99,+14.18] | 9 |
| binary_65000 | 20.866 | 21.948 | 21.741 | +9.43 [+1.73,+16.57] | +0.01 [-5.35,+4.25] | +7.71 [+2.91,+17.38] | 9 |
| cached_none | 2.713 | 2.730 | 2.744 | +3.67 [-8.88,+12.08] | -0.94 [-10.84,+11.81] | -0.41 [-5.17,+13.98] | 9 |
| empty | 0.742 | 0.704 | 0.728 | -6.08 [-12.98,+9.82] | +0.81 [-3.20,+10.73] | -0.10 [-10.18,+6.24] | 10 |
| json_100000 | 63.626 | 61.304 | 61.133 | -1.86 [-7.67,+3.39] | -0.91 [-5.01,+2.78] | -5.16 [-7.72,+1.52] | 8 |
| json_65000 | 42.074 | 40.410 | 40.348 | -6.20 [-12.93,-0.59] | +2.60 [-0.14,+5.78] | -3.35 [-7.36,+1.98] | 13 |

## All secondary phases, tails and memory

Each time cell is median load+scan / median snapshot / primary P90 / primary maximum milliseconds. Memory is median peak / median gross requested bytes. Raw phase and sample arrays remain in summary.json.

| Shape | Eager phases/tails | Lazy phases/tails | Shrink phases/tails | Eager peak/gross | Lazy peak/gross | Shrink peak/gross |
|---|---:|---:|---:|---:|---:|---:|
| BOTH_VALID | 7.342/14.822/24.200/26.874 | 9.862/15.624/35.010/47.593 | 9.433/14.983/31.716/37.613 | 12109348/62416075 | 22240840/59795835 | 21052428/59795935 |
| binary_100000 | 9.281/24.680/39.059/41.982 | 7.793/23.156/32.427/43.253 | 8.428/23.859/40.648/50.332 | 20233458/45720710 | 20427682/41722412 | 20233442/45722412 |
| binary_104855 | 9.355/25.894/42.007/50.222 | 8.282/28.602/41.091/42.310 | 8.466/27.543/39.299/44.856 | 21010608/47061450 | 21010632/42868192 | 21010592/47062392 |
| binary_104856 | 9.345/26.052/39.203/39.364 | 8.095/28.487/47.430/50.162 | 8.301/27.996/42.234/42.873 | 21010808/47059814 | 21010792/42867668 | 21010792/42868428 |
| binary_104857 | 9.518/23.881/39.548/40.705 | 8.348/27.775/39.489/71.468 | 8.287/27.656/39.495/39.567 | 21011008/55450482 | 25205192/51257144 | 21010992/55451424 |
| binary_26213 | 2.694/6.595/11.352/12.564 | 2.425/6.773/10.438/10.767 | 2.658/6.894/10.758/10.976 | 5282201/12773384 | 5282185/11725807 | 5282185/11721983 |
| binary_26214 | 2.795/6.785/10.794/11.816 | 2.427/6.904/10.123/10.276 | 2.710/7.143/10.997/12.015 | 5282401/12773700 | 5282385/11726083 | 5282385/11726083 |
| binary_26215 | 2.938/5.765/9.498/9.589 | 2.383/7.039/11.191/12.008 | 2.705/6.921/10.836/11.018 | 5282601/14870336 | 6331105/13821919 | 5282585/14872039 |
| binary_52427 | 4.914/13.126/21.554/22.796 | 4.205/13.852/20.851/20.960 | 4.616/14.058/23.043/23.057 | 10525001/24202760 | 10525025/22105103 | 10524985/24203703 |
| binary_52428 | 4.914/13.280/19.228/19.600 | 4.302/13.823/22.507/24.721 | 4.457/13.610/21.136/22.604 | 10525201/24203036 | 10525185/22106859 | 10525185/22106099 |
| binary_52429 | 4.852/11.710/19.803/20.207 | 4.350/13.902/20.405/21.668 | 4.307/13.714/20.561/22.986 | 10525401/28397552 | 12622465/26301335 | 10525385/28398495 |
| binary_65000 | 5.954/14.386/22.338/22.731 | 5.226/16.495/25.385/26.507 | 5.508/16.105/25.624/25.641 | 13039601/31867148 | 14633825/29268091 | 13039585/31868091 |
| cached_none | 2.096/0.420/3.468/4.337 | 2.178/0.456/3.841/7.167 | 2.104/0.448/3.386/3.539 | 7480924/134871665 | 6450356/134877377 | 7479972/134879289 |
| empty | 0.395/0.308/0.905/0.984 | 0.367/0.304/1.073/1.126 | 0.374/0.311/0.833/1.190 | 90485/258573 | 90405/258509 | 90405/259269 |
| json_100000 | 44.623/19.115/69.353/75.943 | 41.782/19.288/67.556/86.722 | 41.629/19.349/70.910/89.939 | 23159731/63143118 | 23162460/59145974 | 23160025/63145974 |
| json_65000 | 29.064/12.851/49.266/50.127 | 27.451/12.533/42.793/44.083 | 27.713/12.656/47.843/71.649 | 14273283/39042826 | 14276010/36441099 | 14273575/39043771 |

## Correctness and unchanged limitations

147 tests pass in Linux debug and release (143 inherited plus 4 focused actual-codec/path-exclusion tests), formatting, warnings-denied all-target Clippy and release build. Limited Windows-cfg check/Clippy pass using pure BLAKE3/pre-generated SQLite bindings, with no native link/run. Independent source/harness reviews found no blocker. Exact patch reconstruction proves only the intended success branch and appended tests differ in the 107-file candidate.

Observed shrink behavior belongs to the tested allocator. No speculative reservation from an untrusted encoded count, alternate codec, worker SQLite, raw-lifetime change or adaptive threshold was introduced. Current writes clear JSON during actual upserts; unchanged/metadata-only updates can preserve accepted legacy dual-encoding rows, whose real prevalence is unknown.

This control does not fix dual-raw retention, the existing candidate-eager/default-path signal, source-observation race windows or the missing commit-time source recheck. Native Windows/NTFS, real copied mod corpus, full preparation/shadow work, game load/FPS/save/content parity and deployment remain unrun. Current default callers remain eager.

## Evidence and frozen artifacts

- measurement/timings.jsonl: all 864 timings, SHA-256 58e6ab54811b04c051c07901b335693dc68cc174e06d16c09a88733062bd954b
- measurement/summary.json: all three comparisons, phases, tails, allocator metrics and all samples
- preflight/allocations.jsonl: 288 allocation records; preflight/parity.jsonl: 48 validations+6 fault probes
- preflight/effective-capacities.json: actual capacities checked on every preflight and timing result
- setup.json/build.json/SOURCE_PINS.json: complete source and per-arm artifact provenance
- audit/INDEPENDENT_FIXTURES.json: new-study input isolation
- Separate correctness ZIP SHA-256 09ef50a3c949c67f73b6048fb3e0ad99be4bfe3fa1d80dffd2652604ced76ed1
- Capacity diagnostic ZIP SHA-256 5d9217e614a51c843fa0c24f22d6677bbbeb78c6ceb397af28be0a12808029df
- Prior mixed-study ZIP SHA-256 2eceb8891272ad83849836803b5dc8b9de635bb8c5b5e031c71ddf68ba72626a

Source/evidence packaging excludes targets, executables, dependencies, bytecode, generated databases and bulky golden report/SQL/snapshot payloads. Those golden payloads remain local; delivered hashes, source generators, commands and raw outputs preserve verification/reproduction evidence. Original frozen artifacts are unchanged.
