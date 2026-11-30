> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

# Lazy encoded-cache qualification: mixed result, not promoted

13 October 2026. Frozen v2 versus candidate eager versus candidate lazy; 23 synthetic shapes, 24 balanced randomized triplets per shape and boundary. All 3,312 timing processes, 828 separate allocator processes and 192 untimed parity/fault trials passed. Every sample is retained. No default switch or integration.

## Decision and useful findings

- Lazy load+scan improves several large, JSON, stale, excluded and deleted-cache cases. Sparse/unused/JSON reductions are around 30–34% median paired versus frozen v2. These savings often disappear in the larger update+snapshot boundary, where manifest changes dominate.
- BOTH_VALID materially regresses: load+scan +27.82% (exploratory 95% interval +19.15 to +36.15), update+snapshot boundary +14.21% (+9.14 to +16.05). Lazy is slower than candidate eager in every one of 24 triplets for both boundaries.
- The 65,000-entry hit regresses +6.06% (+2.85 to +11.18) in the larger boundary, although its load+scan median paired result improves. Retaining decode results can change heap layout/capacity and later work; the current experiment does not isolate that cause.
- BOTH_VALID median peak logical-live Rust requested bytes rises from 11,064,905 frozen to 22,183,209 lazy during load+scan. Median gross requests fall from 52,938,032 to 50,317,132 bytes. This is a real measured lifetime tradeoff, not a universal memory improvement.
- Candidate eager has a +3.55% (+1.23 to +7.99) full-hash load+scan signal versus frozen v2. Shared scanner refactoring has not established default-path nonregression.

## Boundaries and methodology

`load_scan` includes SQL loading/materialization, discovery, identities, all cache work, parsing, wrapper repair fences/bookkeeping, and consumed-cache destruction. Returned report/proofs stay live at the endpoint.

`load_scan_update_snapshot` adds manifest update and the CLI-equivalent snapshot decision with a fresh empty workspace, including snapshot encoding/validation/publication. It excludes shadow construction, process/setup/schema/config/pool work, ordinary warm preparation shortcuts and game work. No full-preparation claim is made.

Independent processes, four pinned logical CPUs, four Rayon workers, warmed source/database pages, fresh database/workspace reset outside timing. Uninstrumented binaries measure time; allocator binaries never read wall time. Source hashes, different per-source targets, embedded labels/hashes, wrong-arm rejection and large-hit/skipped-decode allocation controls verify effective arms. Timed outcomes are compared byte-for-byte against untimed golden report, SQL logical dump and snapshot outside the timer. No relevant fields are normalized.

Peak is concurrent instrumented logical-live Rust-request accounting. It is not physical memory/RSS; SQLite/native allocations, mappings and stacks are excluded. Baseline live bytes and incremental peaks are also in summary.json. Six allocator samples per arm/shape/boundary retain scheduler variation.

Intervals are exploratory paired median bootstraps, 10,000 resamples, no multiple-comparison correction. Medians of paired percentages differ from ratios of marginal medians. P95/max from 24 samples are descriptive, not stable tail guarantees.

## Complete results

Time columns are marginal median milliseconds. Paired change columns are median percentages with exploratory 95% interval. Positive means slower.

| Shape / boundary | Frozen ms | Candidate eager ms | Lazy ms | Eager/frozen % [95%] | Lazy/frozen % [95%] | Lazy/eager % [95%] | Lazy slower /24 vs frozen |
|---|---:|---:|---:|---|---|---|---:|
| BOTH_VALID/load_scan | 7.579 | 7.065 | 9.568 | -2.72 [-12.68,+1.90] | +27.82 [+19.15,+36.15] | +34.99 [+27.72,+41.01] | 22 |
| BOTH_VALID/load_scan_update_snapshot | 21.861 | 22.061 | 24.914 | -2.31 [-5.25,+0.22] | +14.21 [+9.14,+16.05] | +13.00 [+10.67,+16.51] | 20 |
| all_64/load_scan | 2.967 | 2.925 | 2.631 | +0.07 [-8.90,+7.25] | -8.45 [-16.30,-3.96] | -10.20 [-15.21,-7.03] | 5 |
| all_64/load_scan_update_snapshot | 6.849 | 6.908 | 6.673 | +2.40 [-3.07,+10.75] | -2.50 [-5.21,+1.04] | -6.12 [-8.55,-0.53] | 8 |
| cached_none/load_scan | 2.015 | 2.178 | 2.113 | +4.24 [-4.48,+19.99] | +3.66 [-2.64,+6.89] | -1.88 [-20.56,+9.65] | 15 |
| cached_none/load_scan_update_snapshot | 2.707 | 2.734 | 2.762 | +3.23 [-11.45,+13.53] | +7.55 [-0.01,+14.41] | -2.01 [-7.52,+11.90] | 16 |
| cfg_192_24_512/load_scan | 7.358 | 7.457 | 5.260 | +0.88 [-6.90,+4.23] | -30.14 [-34.17,-25.23] | -29.69 [-31.95,-24.79] | 2 |
| cfg_192_24_512/load_scan_update_snapshot | 236.585 | 239.217 | 243.701 | +0.54 [-1.59,+3.71] | +2.05 [-1.15,+6.25] | +1.47 [-4.90,+7.31] | 14 |
| corrupt/load_scan | 3.180 | 3.216 | 3.030 | +0.22 [-4.28,+5.11] | -2.45 [-6.95,+0.42] | -6.01 [-11.48,-1.40] | 8 |
| corrupt/load_scan_update_snapshot | 19.452 | 19.212 | 18.812 | -5.47 [-8.65,-1.77] | -5.25 [-7.60,-0.62] | +0.19 [-2.41,+4.31] | 6 |
| deleted/load_scan | 1.730 | 1.822 | 1.468 | +6.90 [-6.62,+13.65] | -13.79 [-20.91,-4.85] | -15.93 [-24.03,-6.83] | 4 |
| deleted/load_scan_update_snapshot | 17.789 | 17.392 | 17.214 | -2.56 [-8.40,+5.84] | -1.68 [-3.46,+1.39] | -0.73 [-7.82,+5.57] | 9 |
| empty/load_scan | 0.345 | 0.342 | 0.348 | -1.16 [-11.71,+9.56] | -4.30 [-10.31,+15.14] | +1.56 [-12.72,+12.96] | 9 |
| empty/load_scan_update_snapshot | 0.720 | 0.722 | 0.703 | +2.49 [-7.39,+7.17] | -2.14 [-12.58,+7.35] | +0.54 [-7.90,+7.18] | 11 |
| full_hash/load_scan | 3.104 | 3.242 | 2.826 | +3.55 [+1.23,+7.99] | -10.59 [-16.07,-6.31] | -17.15 [-21.32,-9.97] | 2 |
| full_hash/load_scan_update_snapshot | 7.080 | 7.145 | 6.928 | +2.27 [-2.73,+6.21] | -3.31 [-7.67,+2.83] | -5.12 [-8.92,+0.47] | 10 |
| full_hash_65000/load_scan | 10.967 | 9.614 | 9.124 | -3.16 [-10.27,+0.90] | -14.01 [-25.22,-5.27] | -9.37 [-16.27,+5.57] | 5 |
| full_hash_65000/load_scan_update_snapshot | 24.632 | 24.361 | 23.950 | +0.34 [-9.23,+2.32] | -1.69 [-9.59,+6.13] | +1.70 [-4.37,+4.75] | 11 |
| json/load_scan | 11.192 | 11.126 | 7.230 | +0.35 [-2.92,+2.72] | -33.36 [-38.68,-27.58] | -32.81 [-37.36,-27.53] | 0 |
| json/load_scan_update_snapshot | 19.013 | 19.274 | 15.027 | +0.92 [-0.93,+5.83] | -19.20 [-22.68,-18.21] | -21.11 [-23.28,-18.86] | 1 |
| large_65000/load_scan | 5.931 | 5.607 | 5.263 | -0.74 [-6.77,+1.67] | -5.98 [-17.46,+2.15] | -6.11 [-15.39,+5.21] | 8 |
| large_65000/load_scan_update_snapshot | 19.742 | 19.480 | 21.353 | -0.12 [-3.60,+2.26] | +6.06 [+2.85,+11.18] | +5.94 [+4.48,+10.13] | 20 |
| large_hit/load_scan | 8.790 | 8.865 | 7.535 | -0.06 [-5.95,+8.59] | -12.38 [-15.40,-9.17] | -14.97 [-19.27,-12.05] | 3 |
| large_hit/load_scan_update_snapshot | 34.203 | 32.043 | 31.313 | -4.94 [-7.15,-0.10] | -8.22 [-10.20,-4.53] | -3.80 [-6.52,-2.19] | 3 |
| many_hits/load_scan | 4.928 | 4.781 | 4.479 | +0.98 [-11.95,+7.57] | -10.73 [-20.33,-2.44] | -12.07 [-14.81,-7.25] | 5 |
| many_hits/load_scan_update_snapshot | 17.371 | 16.712 | 15.935 | -2.74 [-6.28,+3.33] | -5.93 [-11.87,-0.33] | -5.61 [-8.80,+0.53] | 7 |
| many_tiny/load_scan | 4.481 | 4.405 | 4.476 | -4.25 [-10.19,+3.26] | +5.99 [-4.56,+13.59] | +6.03 [-1.56,+18.07] | 15 |
| many_tiny/load_scan_update_snapshot | 6.502 | 6.776 | 6.787 | +3.20 [-0.94,+7.03] | +2.19 [-0.56,+6.96] | +1.65 [-1.20,+5.34] | 17 |
| medium_8/load_scan | 1.527 | 1.514 | 1.385 | -3.39 [-14.42,+7.96] | -12.07 [-22.01,-0.27] | -5.53 [-14.05,+4.60] | 7 |
| medium_8/load_scan_update_snapshot | 3.309 | 3.245 | 3.136 | -1.24 [-9.61,+5.41] | -6.36 [-10.49,+1.23] | -1.51 [-7.06,+1.50] | 9 |
| one_tiny/load_scan | 0.531 | 0.477 | 0.511 | -9.97 [-17.89,+1.08] | -3.27 [-11.11,+0.66] | +0.95 [-5.73,+13.71] | 10 |
| one_tiny/load_scan_update_snapshot | 0.812 | 0.797 | 0.768 | +1.01 [-4.37,+11.69] | -2.61 [-6.24,+0.49] | -3.04 [-12.78,+3.08] | 9 |
| passthrough/load_scan | 2.154 | 2.302 | 2.256 | +0.82 [-3.28,+9.54] | +4.01 [-3.75,+13.35] | -1.01 [-11.26,+8.30] | 14 |
| passthrough/load_scan_update_snapshot | 3.494 | 3.589 | 3.538 | -0.25 [-5.39,+8.77] | +0.81 [-7.25,+8.80] | -3.85 [-7.74,+0.76] | 12 |
| small_8/load_scan | 0.632 | 0.613 | 0.584 | -6.26 [-11.36,+3.02] | -7.18 [-11.51,+6.61] | +1.21 [-7.14,+9.86] | 10 |
| small_8/load_scan_update_snapshot | 1.076 | 1.077 | 1.041 | -3.34 [-9.47,+5.30] | -3.33 [-8.44,+8.01] | +6.20 [-7.13,+12.20] | 10 |
| sparse_2048_32_128/load_scan | 20.328 | 20.474 | 13.446 | -1.14 [-3.59,+3.28] | -34.25 [-37.31,-31.80] | -34.94 [-38.21,-29.23] | 0 |
| sparse_2048_32_128/load_scan_update_snapshot | 792.675 | 809.068 | 809.993 | +0.71 [-3.90,+3.06] | +1.36 [-1.28,+4.90] | +2.35 [-1.96,+5.01] | 14 |
| stale/load_scan | 3.442 | 3.174 | 2.792 | +0.93 [-20.65,+7.09] | -16.13 [-20.21,-4.59] | -9.93 [-16.03,+0.75] | 5 |
| stale/load_scan_update_snapshot | 45.636 | 45.548 | 46.057 | -0.18 [-2.73,+2.67] | -0.43 [-2.08,+4.47] | -0.42 [-2.13,+3.43] | 12 |
| stale_256_128/load_scan | 5.370 | 5.560 | 5.053 | +2.96 [-0.03,+6.20] | -11.46 [-20.13,-3.62] | -14.57 [-19.72,-4.71] | 5 |
| stale_256_128/load_scan_update_snapshot | 110.581 | 108.506 | 109.862 | -0.31 [-4.24,+2.22] | -0.83 [-3.52,+3.32] | +0.47 [-3.66,+5.92] | 11 |
| unused_24/load_scan | 1.279 | 1.253 | 1.026 | -4.71 [-13.87,+1.30] | -22.85 [-25.30,-12.11] | -14.21 [-24.58,-3.11] | 4 |
| unused_24/load_scan_update_snapshot | 7.683 | 7.870 | 7.755 | +3.72 [-0.15,+7.35] | +2.86 [-2.75,+5.42] | -0.78 [-7.64,+4.55] | 14 |
| unused_384/load_scan | 6.426 | 6.456 | 4.263 | -1.64 [-5.41,+5.77] | -34.26 [-38.65,-28.41] | -34.00 [-38.47,-28.29] | 0 |
| unused_384/load_scan_update_snapshot | 214.174 | 209.144 | 205.279 | -2.87 [-8.74,+1.91] | -3.53 [-8.42,+4.42] | +1.29 [-6.06,+6.96] | 10 |

## Tails and memory for every case

Each time cell is P95 / maximum milliseconds. Each memory cell is median peak / median gross requested bytes. All individual samples and phases remain in measurement/summary.json.

| Shape / boundary | Frozen P95/max | Eager P95/max | Lazy P95/max | Frozen peak/gross bytes | Eager peak/gross bytes | Lazy peak/gross bytes |
|---|---:|---:|---:|---:|---:|---:|
| BOTH_VALID/load_scan | 10.906/12.070 | 8.505/9.112 | 11.965/14.493 | 11064905/52938032 | 10676658/52938792 | 22183209/50317132 |
| BOTH_VALID/load_scan_update_snapshot | 29.025/32.598 | 24.383/24.747 | 29.230/31.577 | 11064928/62415399 | 11863214/62417311 | 21935672/59796511 |
| all_64/load_scan | 3.564/4.123 | 4.043/5.940 | 3.699/3.737 | 8581527/136659108 | 8639542/136657852 | 7014068/136000344 |
| all_64/load_scan_update_snapshot | 7.794/7.999 | 9.029/9.740 | 8.980/12.320 | 7914132/139050603 | 8724700/139053875 | 8497172/138400343 |
| cached_none/load_scan | 2.649/3.990 | 5.765/11.227 | 3.063/4.019 | 6447296/134724807 | 6424348/134728003 | 6433738/134736099 |
| cached_none/load_scan_update_snapshot | 4.162/5.755 | 3.670/4.248 | 4.076/4.213 | 6402124/134868761 | 7461803/134874649 | 6439600/134880149 |
| cfg_192_24_512/load_scan | 8.826/13.138 | 8.270/9.516 | 11.124/14.655 | 10707142/59675399 | 11460571/59676815 | 12117330/55699047 |
| cfg_192_24_512/load_scan_update_snapshot | 282.173/350.573 | 274.796/277.677 | 263.873/276.412 | 10585892/61610601 | 12509163/61609449 | 10544482/57633593 |
| corrupt/load_scan | 5.024/5.142 | 4.596/4.716 | 3.687/4.173 | 7319494/170203299 | 7401806/170203367 | 6982899/169738943 |
| corrupt/load_scan_update_snapshot | 24.880/27.612 | 21.602/21.801 | 22.964/23.070 | 8416198/172854048 | 8461974/172858472 | 7908808/172390940 |
| deleted/load_scan | 2.019/2.506 | 3.071/16.198 | 2.506/3.183 | 4963826/10067063 | 6524901/10067063 | 6976176/9391487 |
| deleted/load_scan_update_snapshot | 20.957/31.648 | 21.611/29.477 | 21.485/23.318 | 4957938/10324344 | 6524946/10324344 | 6457840/9648768 |
| empty/load_scan | 0.506/0.655 | 0.969/1.253 | 0.649/0.953 | 90441/248707 | 90453/247947 | 90387/247883 |
| empty/load_scan_update_snapshot | 0.943/0.972 | 0.953/1.185 | 1.199/1.301 | 90457/258639 | 90469/258639 | 90403/257815 |
| full_hash/load_scan | 4.885/8.231 | 4.867/17.803 | 3.143/3.784 | 7190034/137939933 | 7878782/137938125 | 7128112/137285085 |
| full_hash/load_scan_update_snapshot | 7.883/8.529 | 8.524/9.676 | 8.817/8.905 | 8360428/140336377 | 7483468/140338261 | 7230986/139679593 |
| full_hash_65000/load_scan | 14.776/15.596 | 12.559/13.433 | 12.568/13.275 | 11921857/19748572 | 11921869/19748572 | 10067443/12409590 |
| full_hash_65000/load_scan_update_snapshot | 29.205/34.460 | 29.419/36.158 | 29.790/39.481 | 13039608/36955564 | 13039620/36955564 | 13039618/29616582 |
| json/load_scan | 12.442/20.824 | 12.495/15.227 | 9.397/9.516 | 8411616/77106034 | 9335174/77109042 | 13602584/75800662 |
| json/load_scan_update_snapshot | 21.296/21.513 | 23.202/31.686 | 17.431/21.362 | 9770945/81769755 | 9738494/81770515 | 12871406/80461011 |
| large_65000/load_scan | 7.758/8.243 | 6.458/6.839 | 9.805/13.239 | 6835940/14660262 | 6835952/14656438 | 6575894/12061204 |
| large_65000/load_scan_update_snapshot | 22.938/28.622 | 24.501/25.186 | 23.936/24.586 | 13039580/31867226 | 13039592/31865706 | 14633830/29265496 |
| large_hit/load_scan | 11.472/21.758 | 11.017/17.564 | 9.340/11.198 | 8235924/17320240 | 8235936/17319480 | 7835878/13321184 |
| large_hit/load_scan_update_snapshot | 38.839/47.502 | 41.131/45.803 | 35.205/36.701 | 20233412/45721494 | 20233424/45721494 | 20427662/41722438 |
| many_hits/load_scan | 7.654/8.006 | 6.889/11.033 | 5.706/6.076 | 11266724/207673001 | 11271860/207674525 | 10777623/205715661 |
| many_hits/load_scan_update_snapshot | 23.931/31.952 | 20.342/20.559 | 21.450/21.886 | 10894965/214598545 | 10682943/214594133 | 10376992/212642141 |
| many_tiny/load_scan | 6.545/7.084 | 5.118/5.466 | 6.330/6.938 | 1219411/4640385 | 1230339/4640021 | 1228685/4571709 |
| many_tiny/load_scan_update_snapshot | 7.926/9.918 | 7.427/8.458 | 7.694/7.785 | 1222935/5943029 | 1249127/5946165 | 1229921/5854345 |
| medium_8/load_scan | 2.180/2.452 | 1.979/2.610 | 3.709/4.405 | 7219980/17800422 | 7188332/17800422 | 6670992/17555126 |
| medium_8/load_scan_update_snapshot | 4.809/5.875 | 3.774/5.528 | 5.025/8.741 | 7712624/18775383 | 6631771/18775383 | 7082862/18527023 |
| one_tiny/load_scan | 0.906/2.196 | 0.646/0.844 | 0.964/1.439 | 102262/287717 | 102274/286197 | 102072/287742 |
| one_tiny/load_scan_update_snapshot | 0.989/1.056 | 1.062/1.750 | 0.939/1.042 | 98454/298740 | 102290/298740 | 102088/300285 |
| passthrough/load_scan | 3.461/5.213 | 3.139/23.038 | 6.290/9.123 | 562163/2266023 | 561607/2267455 | 549849/2312251 |
| passthrough/load_scan_update_snapshot | 5.962/18.615 | 5.501/12.133 | 4.705/5.181 | 585983/2847089 | 569279/2825765 | 562545/2875889 |
| small_8/load_scan | 0.955/2.669 | 0.745/0.752 | 0.724/2.530 | 119151/372899 | 119163/372899 | 117881/358547 |
| small_8/load_scan_update_snapshot | 1.328/1.342 | 2.273/4.372 | 1.349/1.475 | 119167/437197 | 119179/437197 | 117897/426669 |
| sparse_2048_32_128/load_scan | 23.641/23.738 | 23.087/45.346 | 15.216/16.024 | 12656075/24017976 | 12656087/24018736 | 11558489/12817444 |
| sparse_2048_32_128/load_scan_update_snapshot | 888.419/898.117 | 862.370/892.283 | 894.572/940.883 | 12656091/26971530 | 12654219/26969674 | 11560485/15772246 |
| stale/load_scan | 5.309/10.026 | 4.525/5.037 | 4.316/5.169 | 7688658/137799567 | 7613079/137801075 | 7575563/137145123 |
| stale/load_scan_update_snapshot | 51.038/57.514 | 52.283/61.437 | 54.562/55.064 | 7722140/141087567 | 8419834/141088063 | 7239999/140439291 |
| stale_256_128/load_scan | 7.228/7.323 | 8.729/10.932 | 5.878/6.346 | 3195135/8694953 | 3200111/8702033 | 3078225/7400489 |
| stale_256_128/load_scan_update_snapshot | 125.876/125.906 | 122.201/131.342 | 122.585/129.956 | 4768727/15773288 | 4768739/15779244 | 4768737/14457964 |
| unused_24/load_scan | 1.876/3.066 | 1.513/1.553 | 1.379/1.434 | 5598988/9295165 | 5080023/9289429 | 5570877/9000117 |
| unused_24/load_scan_update_snapshot | 9.609/16.589 | 9.594/10.631 | 9.171/9.819 | 5587230/9500284 | 6647592/9501804 | 4510443/9209428 |
| unused_384/load_scan | 8.474/8.855 | 10.122/12.027 | 5.491/5.598 | 7987294/16771136 | 8505724/16772656 | 9154374/12691932 |
| unused_384/load_scan_update_snapshot | 232.940/239.068 | 225.923/275.131 | 236.100/249.296 | 9548399/17287702 | 10078569/17289614 | 8636039/13208890 |

## Qualification and limitations

Production candidate has 143 Linux tests in debug and release, formatting, warnings-denied Clippy, release build, plus limited Windows-cfg workspace/all-target check and Clippy using pure BLAKE3/pre-generated SQLite bindings. No native Windows linking or runtime execution. Existing eager loader/fence/update transaction bodies remain unchanged; CLI and profile defaults remain eager.

The first harness attempt failed fixture integrity before preflight/timing because Python SQLite transaction contexts did not close connections. It is retained separately. Explicit contextlib.closing fixed the harness; fresh sources/targets/fixtures were used. No failed attempt was pooled with these measurements.

Raw SQL conversions still occur for all nine fields. Codec timing and source-observation windows change. Alias rows still use correctness-only eager replay and can decode ineligible rows. Existing source fences are non-atomic, and the update transaction still does not reacquire source identity at commit. Tests document rather than remove that limitation.

Native Windows/NTFS, real copied mod corpus, ordinary warm shortcut behavior, full CLI/shadow preparation, game-load time, FPS/1% lows, save/content parity and deployment remain unrun. This synthetic mixed result does not justify default promotion.

## Evidence

- measurement/timings.jsonl: all 3,312 samples; SHA-256 3df62470372caef98f75a11d9e6317f700f272a67bde70c00ba265f0d115cc35
- measurement/summary.json: all phases, comparisons, tails, allocator values and arrays
- preflight/allocations.jsonl: 828 allocator controls; preflight/parity.jsonl: 192 untimed parity/fault records
- audit/SHAPE_CONTROLS.json: explicit expected hit/resource/repair/removal counts across all 828 controls
- setup.json, build.json, HARNESS_MANIFEST.sha256, fixture-manifest.json: complete identities and input controls
- Source-only bundle omits executables, targets, dependency downloads, generated SQLite databases and generated golden snapshot/report/SQL payloads. Their hashes, complete raw observations, source/fixture generators and commands are delivered; full golden artifacts remain in the local experiment directory.


---

## Historical correctness-only checkpoint

The following section records the earlier frozen correctness milestone. Its statements about unrun performance are historical; the measured qualification above supersedes them.

# Additive encoded parse-cache prototype: correctness checkpoint

13 October 2026. Isolated source prototype based on frozen combined preparation v2. Correctness and negative controls are qualified on Linux; performance is not established by this checkpoint. The ordinary CLI/profile callers still use the eager loader. No default switch, frozen-source integration, game execution or deployment occurred.

## API and behavior

Adds ManifestDb::load_encoded_cache_with_repairs() and opaque EncodedRepairableParseCache::scan(), returning the existing CacheRepairScan. Existing eager APIs remain available and unchanged in meaning.

The loader reads/converts all nine SQL fields in the original order before filtering, including unselected payloads and unused/obsolete rows. It retains raw signed size, exact time string and both encodings. Ordinary unique-path rows decode only after fresh metadata/token eligibility; blobs keep strict precedence, both-None is a valid cached None, and arbitrary cached parse-error/safety fields are retained. Newly decoded packages move directly into reports. Worker code has no SQLite objects or calls.

Distinct stored strings that compare equal as PathBuf trigger a correctness-only eager compatibility mode. Previously captured rows are replayed by encounter ordinal using the same SQL statement; independent last-successful and last-rejected winners are preserved. This intentionally allows eager/ineligible decoding for alias-containing manifests, including full-hash loads.

Repair provenance is consumed once per path in report order, before marker/eligibility checks, preserving duplicate behavior. Both raw encodings and scalars flow to the unchanged transaction checks. The eager completion loop was mechanically extracted to a private helper so differential pipeline tests exercise the actual baseline completion. The eager SQL loader, source-repair fence and update transaction bodies are byte-identical to v2. Normal source observation/parse and borrowed lookup are shared internally; this can change generated code despite preserved semantics, so later timing must include an independent frozen-v2 eager control as well as candidate eager/lazy.

## Passed gates

- 143 distinct Linux Rust 1.85.0 tests: 129 core, 11 CLI and 3 writer integration, in debug and again in release. No failures/ignored tests in final runs. Two example targets contain zero tests.
- 101 inherited v2 tests, plus replay of all 16 existing repair regressions through the encoded API, 15 focused codec/scanner/fence tests, and 11 parameterized SQL/provenance/compatibility tests.
- Rustfmt check; warnings-denied all-target Clippy; locked offline release workspace build.
- Exact full reports, ordering, cache-hit/parse counts, manifest identities, database rows/resources/update statistics and persisted snapshot bytes across 18 payload/staleness cases.
- All nine SQL conversion failures across six contexts (54 cases), plus conversion-order/exhaustion controls after alias dispatch.
- Thirty alias winner/order combinations, exact stored-path transaction behavior, and a real concurrent WAL writer proving the existing single-statement snapshot is retained while replaying aliases.
- Exact selected/unselected payload and raw scalar proof checks, leading-zero timestamps, negative raw sizes, mixed-update rollback and source-after-wrapper limitations.
- Zero-codec negative controls for ordinary unique-key stale, deleted, excluded, empty and full-hash paths; cached None has no codec attempt. A pointer-identity control proves a freshly decoded entries vector is moved, not deep-cloned.
- Actual repeated-candidate scans with 1/2/4 Rayon workers compare the real eager adapter and original completion helper to lazy reports and full repair proofs.
- Deterministic post-discovery metadata failure and post-metadata token-read failure compare eager/lazy errors, preserve database payloads, and retry via real fresh database/cache loads. Token failure waits for a successful hit on another worker, covering discarded partial work.
- Real identity-to-decode mutation and fresh-parse-to-wrapper mutation/deletion hooks exercise the changed observation window. The deletion hook must run once, leave the source absent, and return NotFound, preventing an unrelated earlier error from satisfying the test.

The two bytes/mtime-restoration duplicate experiments are explicitly cfg(not(windows)) and assert blake3 content-hash tokens. They do not apply to NTFS USNs, which cannot be restored by restoring bytes and mtime. Callback path comparisons use canonical paths, accounting for Windows verbatim prefixes, but native execution remains unrun.

## Scope and remaining risks

Codec timing, allocation lifetime, the identity-to-return window and parallel failure scheduling change. Encoded raw blobs/JSON remain live through scanning; this can increase peak memory, particularly when both valid encodings are present. Clone removal and codec-skipping are proven controls, not end-to-end speed or memory guarantees.

The source fence remains non-atomic. The database transaction still does not reacquire source identity after the completed wrapper. A dedicated test confirms that a source-only change at that point can pass the existing DB repair update and is then rejected by downstream source verification. No open-writer, ABA or immutable-source guarantee is added. The controlled duplicate tests do not claim identical concurrent-file race outcomes.

No performance timings, allocation benchmark, native Windows/NTFS tests, copied real-mod corpus, game loading, FPS/1% lows or deployment are qualified by this checkpoint. The next predeclared benchmark has frozen-v2 eager, candidate eager and candidate lazy controls, plus a dual-valid-encoding memory case. Existing warm launch shortcuts already bypass this full cache path.

## Reproduce

Use run.sh with explicit cargo +1.85.0. It pins CARGO_HOME/RUSTUP_HOME to the approved official toolchain, sets RUSTUP_AUTO_INSTALL=0, uses its own target, and records command/output/exit files. Dependencies are unchanged, locked and offline.

Final logs: fmt-freeze-check, tests-freeze, clippy-freeze, release-tests-freeze and release-freeze. Earlier failed test/lint/format logs remain: missing test imports, two deliberate scoped Clippy design choices, and a differential fixture whose two writes initially received different timestamps. The latter was corrected to use the same predeclared stale timestamp; it was not a production mismatch. The two local lint allowances document preserving alias key spelling without cloning every path and avoiding a per-hit heap box for a short-lived cache decision. No global warning suppression is added.

lazy-encoded-cache.patch applies to frozen v2. VALIDATED_SOURCE_MANIFEST.sha256 describes the exact 107-file delivered source tree; source/SOURCE_MANIFEST.sha256 remains historical input metadata. Packaging verifies clean patch application and exact whole-tree reconstruction. The delivered payload manifest excludes itself to avoid self-reference. Targets, executables, bytecode and downloaded dependencies are excluded; the existing tiny synthetic.package test fixture is data.


---

# Encoded-cache lifetime design audit (read-only)

13 October 2026. Written after the mixed three-arm results were frozen as archive SHA-256 2eceb8891272ad83849836803b5dc8b9de635bb8c5b5e031c71ddf68ba72626a. No production source changes or new performance runs.

## Conclusion

Per-row raw release can reduce overlap with successful decoded reports, but it cannot remove the all-raw-before-scan memory floor. It is not a drop-in change to the existing immutable shared HashMap: lookup receives borrowed rows and cannot safely destroy their payloads while other workers may still observe them. A separate, explicitly reviewed ownership-transfer path would be required. No blanket memory or performance improvement follows from this design.

## Provenance and prevalence

Candidate manifest.rs:600–626 serializes binary metadata on an actual upsert, inserts parsed_json=NULL and explicitly clears JSON on conflict. Thus new/rewritten current-writer rows are normally binary-only. But manifest.rs:557–596 skips the upsert for unchanged fingerprints or updates placement metadata without clearing payloads. Accepted legacy/manual dual-valid rows can persist; prevalence in actual user manifests is unknown. The measured dual-valid regression remains valid API coverage and is not dismissed as impossible.

manifest_encoded.rs:82–111 performs all nine conversions in original order before filtering. The accepted row retains both encodings and exact signed size/time/token/fingerprint. manifest_encoded.rs:114–146 completes this SQL snapshot and alias dispatch before scanning. Moving raw release after eligible success must not prefilter SQL fields, drop the unselected JSON before a possible codec rejection, reinterpret scalars, use worker SQLite or requery a changed database snapshot.

## Quantified irreducible floor

The predeclared BOTH_VALID fixture has 16 rows ×4096 entries, with 2,362,592 blob bytes plus 11,438,656 JSON bytes = 13,801,248 raw payload bytes. All are live when Unique finishes loading, before any source eligibility/decoding. Keys, strings, HashMap capacity and baseline live allocations are additional. A design releasing rows only during scan therefore has a payload-only lower bound above 13.80 MB for this case, already about 24.7% above the measured frozen-eager median peak of 11,064,905 bytes. Perfect post-load release cannot establish parity with that eager peak while preserving this all-raw-before-scan architecture.

Current lazy load+scan median peak is 22,183,209 bytes, so reducing overlap could still help. This bound concerns logical Rust-requested payload sizes, not physical memory/RSS. SQLite/native allocations and allocator-resident freed pages are separate. Phase results also show lazy BOTH_VALID load itself is slower (median 7.36 ms versus frozen 5.55 ms), before workers could release rows. Current measurements establish lifetime cost but do not causally isolate allocator, locality or copy effects.

## Feasible ownership control, if separately authorized

1. Keep the loader and SQL-path-alias eager compatibility branch exactly unchanged. No threshold based on timing or payload sizes.
2. After the same successful discovery, determine whether candidate paths repeat under PathBuf equality. If any repeat, retain the frozen immutable shared lazy path for the entire scan. This correctness dispatch preserves independently refreshed identities, repeated eligible decodes and first-report repair-provenance consumption. It is not a workload-tuned threshold.
3. Only for proven unique discovered paths, move each matching raw row into an owned indexed worker job before Rayon. No shared mutable map, per-worker SQLite, or mutex. Keep report order and the real metadata/token/parse machinery. Public eager/borrowed APIs remain unchanged.
4. An owned job performs fresh metadata/token eligibility first. Ineligible/full-hash rows can be dropped without decoding because no later duplicate can consume them. Eligible successful decoding moves the parsed package and small fields into the record and drops both raw encodings immediately. Success means no rejected-encoding proof is needed.
5. Eligible codec rejection retains the exact owned raw row through fresh parsing. The ordered completion carries it as a possible rejection, applies the same matches_record and post-parse source fence, and publishes proof only after the entire scan succeeds. Unselected JSON, signed size, literal modified_ns, token and fingerprint move unchanged to the existing transactional comparison. No recomputed/normalized provenance.
6. Fatal metadata/token errors discard partial reports/proofs; retries reload the actual database. Existing post-wrapper commit-time source-fence gap stays explicit. Source observation and allocation/deallocation timing can change; no concurrent-source race equivalence is promised.

This adds a serial duplicate check, map removals and owned-job allocation. Earlier decoded-owned experiments demonstrated that such overhead and drop timing can regress tiny/deletion-heavy cases. That history is a warning, not evidence that this different encoded-owned control will improve. A correctness-preserving fallback also intentionally leaves duplicate/alias memory costs unchanged. If preserving the current shared-map architecture is a strict constraint, this approach is out of scope and no safe per-row drop-only patch is proposed.

A per-row mutex/state transition is less attractive: later duplicates still need identical hit values/eligibility, requiring retained parsed state or raw bytes and often a clone. It adds synchronization and error/scheduling questions without eliminating the initial raw floor. Arc alone does not release bytes while the map retains a strong reference.

## Separate retained-vector-capacity hypothesis

The frozen eager lookup clones CachedPackageParse (scanner.rs:286–303); the lazy path moves the freshly deserialized package (manifest_encoded.rs:225–234). Local locked serde_core 1.0.228, src/de/impls.rs:1157–1168, initializes Vec from cautious size_hint then pushes. Its src/private/size_hint.rs caps the initial reservation at 1 MiB. At ResourceEntry size 40, initial capacity for a large sequence is 26,214. Geometric growth would reach 104,856 entries for both 65,000 and 100,000 lengths; the exact capacity must be checked by an owned diagnostic, not assumed as a language guarantee.

For 65,000, that predicts 39,856 spare entries ×40 =1,594,240 bytes. The observed larger-boundary median peak difference is 14,633,830 lazy minus 13,039,580 frozen =1,594,250 bytes. This near-exact agreement motivates the diagnostic but does not establish why snapshot time rose or prove capacity alone caused it. For 100,000, predicted spare capacity is much smaller. Successful-row raw release cannot fix report-vector slack after the raw map is already gone.

## Gates before any implementation or new performance claim

First record decoded, cloned and moved Vec lengths/capacities on actual DbpfPackage using the same locked serde/bincode and sizes around allocation boundaries. No timing claim. Treat shrink_to_fit and exact-size decoding as hypotheses: shrinking may reallocate/copy; trusting an untrusted encoded count for an unbounded allocation can weaken malicious-input/OOM defenses. Preserve the existing decoder and error behavior unless a separate review proves equivalence.

An ownership prototype would need all existing 143 tests, SQL/alias/WAL matrices, duplicate differential pipelines, corruption/raw-proof/fence/retry tests, plus owned-row lifetime counters and worst-case rejected/dual-payload cases. Benchmark original frozen v2, frozen mixed candidate and the structural control with isolated targets, effective-arm checks, all current shapes, capacity boundaries and predeclared new holdouts. Include complete bookkeeping/destruction, downstream update+snapshot work, all tails and all memory regressions. No adaptive cutoffs, source defaults or integrations are proposed here.
