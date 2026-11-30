> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

# Bounded synthetic decoder microbenchmark

These are isolated host-library measurements, not Sims 4 measurements or a transparent-replacement qualification.
All timings are per logical successful target decode; units are nanoseconds per call. Smaller is faster.

## Method

- Twelve rounds per case/mode, with each of the six three-variant orderings used twice; order and case/mode traversal are deterministically shuffled.
- Every timed batch targets 40 ms after calibration, with 32 unmeasured warmup calls. Each batch runs in a new subprocess pinned to CPU 8.
- Fresh: zero stream + per-call owned opaque context + callback calloc/free + init(15) + one inflate(Z_FINISH) + end, all timed.
- Reuse clean: one context primed by a complete decode; reset + one complete decode timed. Init/end are excluded.
- Reuse dirty window: one context primed once by an undersized decode before warmup; retained allocation survives subsequent resets. Reset + one complete decode timed. This is persistent allocation-history cost, not a claim that every target directly follows a failure.
- Full bytes, status/totals, canaries and immutable input are checked outside timing before/after; allocator calls/bytes are probed separately. A lightweight output/status checksum is consumed in each timed call and published.
- Supplied callbacks consistently use calloc/free, matching the zero-initialized owned reference harness. This is not the game allocator. No callback accounting in timed loops.
- Repeat cases use the unchanged manifest-verified owned corpus when its exact size exists. The 4 KiB repeat and all seeded literal/stored cases are explicitly generated owned synthetic inputs. Fixed-literal streams are hand-encoded to avoid a compressor silently choosing a stored block.
- No game code, game data, installation, production edits, or Windows ABI is exercised. CPU affinity does not remove VM scheduling, thermal/frequency, shared-cache or allocator effects.

## Median ns/call and paired speed ratios

Ratio is system-zlib time / candidate time, paired within each randomized round. Values below 1 are regressions. No workload-weighted aggregate is justified.

| Case | Mode | system | ng generic | ng dispatched | paired generic ratio | paired dispatched ratio |
|---|---|---:|---:|---:|---:|---:|
| 32768_repeat | fresh | 72600.2 | 13581.1 | 3348.3 | 5.453x | 21.309x |
| 32768_repeat | reuse_clean | 69168.0 | 12343.5 | 2802.4 | 5.592x | 24.713x |
| 32768_repeat | reuse_dirty_window | 69753.3 | 12208.1 | 2825.1 | 5.725x | 24.666x |
| 32768_seeded_literal_fixed | fresh | 100198.3 | 95442.9 | 83513.1 | 1.045x | 1.201x |
| 32768_seeded_literal_fixed | reuse_clean | 101556.5 | 94174.1 | 80504.0 | 1.099x | 1.277x |
| 32768_seeded_literal_fixed | reuse_dirty_window | 104707.2 | 92724.2 | 81994.4 | 1.130x | 1.290x |
| 32768_seeded_stored | fresh | 10500.5 | 10986.2 | 1542.4 | 0.935x | 6.616x |
| 32768_seeded_stored | reuse_clean | 10092.8 | 10550.6 | 1029.7 | 0.958x | 9.730x |
| 32768_seeded_stored | reuse_dirty_window | 10059.0 | 10489.0 | 1067.6 | 0.965x | 9.478x |
| 32_repeat | fresh | 213.8 | 484.8 | 473.9 | 0.431x | 0.438x |
| 32_repeat | reuse_clean | 97.2 | 46.6 | 42.5 | 2.099x | 2.295x |
| 32_repeat | reuse_dirty_window | 97.7 | 47.9 | 43.0 | 2.026x | 2.262x |
| 32_seeded_literal_fixed | fresh | 227.5 | 596.3 | 596.8 | 0.383x | 0.381x |
| 32_seeded_literal_fixed | reuse_clean | 129.4 | 127.4 | 123.3 | 1.017x | 1.066x |
| 32_seeded_literal_fixed | reuse_dirty_window | 131.1 | 126.9 | 125.6 | 1.037x | 1.068x |
| 32_seeded_stored | fresh | 141.2 | 459.3 | 456.1 | 0.309x | 0.310x |
| 32_seeded_stored | reuse_clean | 42.5 | 36.8 | 31.5 | 1.111x | 1.323x |
| 32_seeded_stored | reuse_dirty_window | 39.7 | 36.8 | 30.8 | 1.098x | 1.293x |
| 4096_repeat | fresh | 9663.8 | 2749.0 | 1529.0 | 3.520x | 6.354x |
| 4096_repeat | reuse_clean | 9315.7 | 2263.5 | 1077.0 | 4.120x | 8.646x |
| 4096_repeat | reuse_dirty_window | 9618.9 | 2315.7 | 1114.3 | 4.096x | 8.756x |
| 4096_seeded_literal_fixed | fresh | 12509.9 | 12674.2 | 11033.4 | 0.981x | 1.137x |
| 4096_seeded_literal_fixed | reuse_clean | 12170.8 | 11771.2 | 10215.7 | 1.036x | 1.194x |
| 4096_seeded_literal_fixed | reuse_dirty_window | 12233.5 | 11691.3 | 10130.9 | 1.047x | 1.195x |
| 4096_seeded_stored | fresh | 1400.0 | 1850.8 | 618.5 | 0.760x | 2.265x |
| 4096_seeded_stored | reuse_clean | 1277.4 | 1336.3 | 137.1 | 0.944x | 9.443x |
| 4096_seeded_stored | reuse_dirty_window | 1287.0 | 1361.3 | 131.6 | 0.943x | 9.745x |
| 65536_repeat | fresh | 139542.4 | 24276.5 | 5033.3 | 5.751x | 27.485x |
| 65536_repeat | reuse_clean | 139903.8 | 24207.5 | 4622.8 | 5.854x | 30.146x |
| 65536_repeat | reuse_dirty_window | 140827.2 | 24068.5 | 4734.1 | 5.821x | 29.527x |
| 65536_seeded_literal_fixed | fresh | 212802.4 | 185032.2 | 164098.5 | 1.148x | 1.290x |
| 65536_seeded_literal_fixed | reuse_clean | 213037.8 | 187350.0 | 159053.1 | 1.131x | 1.348x |
| 65536_seeded_literal_fixed | reuse_dirty_window | 214617.0 | 185254.7 | 162370.4 | 1.140x | 1.343x |
| 65536_seeded_stored | fresh | 20626.7 | 22162.3 | 2659.1 | 0.938x | 7.701x |
| 65536_seeded_stored | reuse_clean | 20557.0 | 21414.1 | 2210.8 | 0.948x | 9.386x |
| 65536_seeded_stored | reuse_dirty_window | 20242.0 | 21679.5 | 2159.8 | 0.940x | 9.361x |

## Raw observations and limitations

- results.json includes every calibration and measured batch, order, iteration counts, elapsed nanoseconds, raw ns/call, checksum, separate allocation counters, and min/max/quartiles/MAD for every case/mode/variant.
- Whole output correctness here is only for these valid, exact-capacity cases and reset histories. Separate qualification found generic success-slack differences; this benchmark neither hides nor closes that replacement blocker.
- The installed system baseline is dynamically linked; candidates are statically linked. Tiny timings include linkage/call overhead as well as different allocator and decoder implementations; the regressions cannot be attributed exclusively to allocation.
- Repeated hot synthetic buffers favor warm instruction/data caches and omit real file I/O, engine allocation, game synchronization and real resource distributions. Timed status checks and checksum overhead especially affect tiny cases.
- Context ownership, lifecycle/thread affinity and caller-visible behavior still need real-host evidence. None of the ratios is a game-speed or end-to-end loading-speed claim.
