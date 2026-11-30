# Current development measurement — 2026-11-30

The equivalent path-order microbenchmark sorts the same deterministic 50,000 paths with baseline and candidate comparators, alternates AB/BA order for 12 pairs and checks the complete sorted vector every time. Median baseline: **95.74675 ms**. Median candidate: **28.38975 ms**. Ratio of medians: **3.373×**; median paired ratio: **3.327×**. One baseline sample was 236.447 ms; raw samples and ranges are retained in the optimization review. Twelve samples do not support reliable p95/p99 claims.

This is a Linux release-mode sorting-step result, not a Sims 4 startup, mod-loading or FPS result. It removes comparator allocations without introducing an O(n) normalized-key cache; Unicode paths retain the reference fallback. It does not measure total scan, hashing, I/O or game cost.

The new mandatory publication/resume inventory checks add work proportional to source count; full-hash/portable paths can reread contents. Historical journal-only timing does not apply. Current whole-game performance remains unmeasured until equivalent workloads can run on an accessible game host. See docs/evidence/optimization-review.md and VALIDATION.md.

## Historical benchmarks and retained game protocol

The following observations belong to their original checkpoint. Keep their original environment/scope when quoting them.

# Benchmarks

## v8.4 proof requirement

v8.3 added `scripts/benchmark-launch.ps1`. v8.4 retains the same end-to-end proof requirement: no real-game speedup is claimed until that script produces repeated results on the target Windows machine.

The harness:

- rotates baseline, accelerated-observe, and accelerated-normalize order in the default `compare` mode;
- requires at least two runs per mode and defaults to three;
- measures process launch to manually confirmed fully interactive main menu;
- avoids loading a save;
- records cache-policy observation/normalization/retry evidence;
- hashes the real Mods tree before and after unless explicitly disabled;
- exports raw CSV and a JSON summary with per-mode medians;
- recommends normalization only when it was actually exercised, never retried, and beats observe by at least 3%.

Default command:

```powershell
.\scripts\benchmark-launch.ps1 -Game "<TS4_x64[_fpb].exe>" -RunsPerMode 3 -CachePolicy compare
```

Expanded matrix:

```text
baseline vs accelerated-observe vs accelerated-normalize
cache-policy off control
warm journal-certified path
--full-hash fallback
--prewarm-indexes forced
```

A smaller internal preparation time is not sufficient. The end-to-end accelerated median must improve while the source safety audit, conflict proof, and runtime logs remain clean.

No new Windows timing is claimed for v8.2 because the USN and mapped-prefetch paths require native Windows NTFS and the actual game launch environment.

## Historical v8.1 synthetic baseline

Environment:

- Date: 2026-07-10
- Isolated Linux container
- Rust debug profile
- 10,000 separate synthetic DBPF 2.1 packages
- One unique TGI resource per package
- 46 generated shards
- Full BLAKE3 identity fallback
- Exact source/output compressed-payload verification

| Scenario | Time | Result |
|---|---:|---|
| Cold first build | 8.53 s | 10,000 reparsed; snapshot and 46 verified shards built |
| Unchanged full build | 4.19 s | 10,000 cache hits; 46 shards reused |
| v8.1 lightweight warm preparation | 1.768 s internal | Resource vectors skipped; all source/output BLAKE3 identities checked |
| One same-size/restored-time source change | 4.97 s | One package reparsed; 45 of 46 shards reused |
| One same-size/restored-time output mutation | 6.57 s | Seal rejected; zero outputs reused; all 46 rebuilt |

These are accelerator-preparation measurements, not Sims 4 startup measurements.

## Expected v8.2 measurement target

The journal shortcut is designed to replace the v8.1 unchanged Windows work:

```text
enumerate package paths
+ open/identify every package
+ compare 10,000 ordered records
```

with:

```text
read compact checkpoint
+ query journal metadata
+ read only records since checkpoint
+ validate sealed snapshot/shadow
+ second preparation fence
+ final suspended-process fence before resume
```

This is an architectural expectation, not a published speed claim. The actual benefit depends on journal delta size, storage, antivirus/filter drivers, number of Mods directories, and Windows cache state.

## Required paired Windows benchmark

Record on the same machine and exact Mods/save state:

1. unaccelerated cold launch;
2. unaccelerated warm launch;
3. accelerator first build;
4. accelerated cold launch;
5. accelerated unchanged launch using the USN certificate;
6. accelerated unchanged launch with `--full-hash` as the safe fallback comparison;
7. one-package update;
8. journal-reset fallback;
9. mapped-prefetch enabled and disabled.

Capture Windows build, game/Simulation hashes, CPU, RAM, storage model, package/resource/generated-shard counts, antivirus state, OneDrive state, menu/save endpoint, preparation time, process-start-to-endpoint time, journal records scanned, mapped/fallback prewarm counts, and every fallback reason.
