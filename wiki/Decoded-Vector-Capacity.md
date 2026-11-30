> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

# Decoded Vec capacity diagnostic

Frozen observational result, 13 October 2026. No production edits or runtime performance measurements.

## Result

The actual `ResourceEntry` occupies **40 bytes** (alignment 8) on this x86_64 Rust 1.85.0 build. The locked Serde cautious reservation ceiling is therefore floor(1,048,576 / 40) = **26,214 entries**. Sizes are derived from the measured type width in the driver.

At **65,000 entries**, bincode decoding and ownership transfer retain capacity **104,856**, leaving **1,594,240 spare requested bytes**. Cloning the actual `DbpfPackage` yields capacity **65,000**. JSON is different: decoded/moved capacity **65,536**, leaving **21,440 spare bytes**.

At **100,000 entries**, bincode has **194,240 spare bytes**; JSON has **1,242,880 spare bytes**. Thus the retained-capacity effect depends on encoding and position relative to growth boundaries.

Debug and release produced identical capacities, lengths, serialized equality results and move/clone ownership results in all **26 observations per profile**. Raw addresses and allocator-dependent shrink pointer identity are excluded from cross-process parity comparison. The two focused tests passed. Ordinary Cargo/test-harness output includes build/test elapsed time; that is not a diagnostic performance measurement and is not analyzed as one.

## Complete observed capacity matrix

The moved vector always has exactly the decoded vector's length, capacity and pointer. For both codecs at every row, cloned and `shrink_to_fit` capacities equal the row's length in this build.

| Entries | Bincode decoded/moved capacity | Bincode spare bytes | JSON decoded/moved capacity | JSON spare bytes |
| ---: | ---: | ---: | ---: | ---: |
| 0 | 0 | 0 | 0 | 0 |
| 1 | 1 | 0 | 4 | 120 |
| 26,213 | 26,213 | 0 | 32,768 | 262,200 |
| 26,214 | 26,214 | 0 | 32,768 | 262,160 |
| 26,215 | 52,428 | 1,048,520 | 32,768 | 262,120 |
| 52,427 | 52,428 | 40 | 65,536 | 524,360 |
| 52,428 | 52,428 | 0 | 65,536 | 524,320 |
| 52,429 | 104,856 | 2,097,080 | 65,536 | 524,280 |
| 65,000 | 104,856 | 1,594,240 | 65,536 | 21,440 |
| 100,000 | 104,856 | 194,240 | 131,072 | 1,242,880 |
| 104,855 | 104,856 | 40 | 131,072 | 1,048,680 |
| 104,856 | 104,856 | 0 | 131,072 | 1,048,640 |
| 104,857 | 209,712 | 4,194,200 | 131,072 | 1,048,600 |

All original parsed packages have capacity equal to length. Every decoded, cloned, moved and shrunk value reserializes to the original bincode bytes **and** original JSON bytes. All nonempty live clones have pointers distinct from their source. The zero-entry case treats dangling empty-vector pointer equality as non-evidence of ownership. `shrink_to_fit` happened to preserve the pointer for every observation in both profiles; this does not imply absence of allocator work, physical-memory release, or any particular cost.

## Method and source provenance

- A fresh owned copy of the frozen candidate's 107 source/input files was created. The sole added source file is `source/crates/ts4accel-core/examples/decoded_capacity.rs`; no Cargo manifest, dependency or original source file changed.
- The driver constructs valid synthetic DBPF 2.1 files with nonoverlapping one-byte uncompressed payloads and full extended index entries, then calls the actual `DbpfPackage::parse_bytes`. It uses the exported production `DbpfPackage` and `ResourceEntry`, derived Clone, and unchanged `bincode::serialize`/`deserialize` and `serde_json::to_vec`/`from_slice`.
- It checks decoded values, keeps a live clone while comparing pointers, consumes the decoded package into an owned wrapper, then separately observes `shrink_to_fit`. No custom deserializer, allocator hook, timing loop or production shrink was introduced.
- Locked dependencies: bincode 1.3.3, serde 1.0.228, serde_core 1.0.228, serde_derive 1.0.228, serde_json 1.0.150. Full lock package versions/checksums and toolchain details are retained in `evidence/`.
- Candidate, baseline and owned `Cargo.lock` SHA-256 are identical: `fb046c90387ab76d43215604780d0c9346dbbf0231157fe96c0f1007642d435f`.
- The original candidate and baseline frozen-source SHA-256 manifests both verify successfully; raw check output is in `logs/`. The owned 107 original files also match their before-copy hashes. The original candidate and baseline production `dbpf.rs` have identical SHA-256.
- Builds use explicit `+1.85.0`, `RUSTUP_AUTO_INSTALL=0`, `--locked --offline`, the existing shared Cargo/Rustup caches, and a fresh diagnostic-owned `target-owned` directory. No install or network access was used.
- An initial full Cargo metadata query failed offline because an unrelated macOS `fsevent-sys` dependency was not cached. Its raw failure is retained under `logs/initial-metadata-attempt`. Metadata was changed to `--no-deps`; targeted example builds then succeeded with the original lock unchanged.

## Mechanism and limits

Locked `serde_core` creates a Vec using its cautious size hint and then pushes elements. Bincode supplies the sequence length, which is capped at the 1 MiB reservation ceiling. Observed subsequent growth matches 26,214 → 52,428 → 104,856 → 209,712. JSON's sequence access does not override Serde's default absent size hint, so its observed capacities follow a different growth sequence. Source excerpts with line numbers and complete source-file hashes are in `evidence/locked-serde-source-excerpts.txt` and `evidence/provenance-hashes.json`.

The frozen mixed benchmark's `large_65000/load_scan_update_snapshot` median peak difference was **14,633,830 − 13,039,580 = 1,594,250 bytes**, only 10 bytes above the **1,594,240-byte** vector slack confirmed here. That numerical agreement supports this specific retained-capacity mechanism. It does **not** isolate the full pipeline's peak contributors, establish timing causality, or prove that shrinking improves performance. The old peak values are separately labeled and copied as a hash-attributed extract; no benchmark was rerun or rewritten.

These values describe logical requested vector storage, not total object memory, RSS, native SQLite allocations, allocator usable size or retained pages. Growth, Clone right-sizing and shrink behavior are observations of these locked dependencies, toolchain, platform and allocator. The small synthetic metadata corpus is not actual game data. This diagnostic neither resolves the dual-raw-input memory floor nor tests a raw-release ownership design. No game/native Windows run, FPS claim, deployment or production optimization is included.

## Artifacts and reproduction

- `logs/debug.stdout.jsonl`, `logs/release.stdout.jsonl`: untouched raw diagnostic stdout, including pointers and all equality fields
- `logs/test.stdout`, `logs/test.stderr`: focused test evidence
- `logs/commands.log`, `run-diagnostic.sh`: exact build/run commands and environment
- `evidence/summary.json`: validated capacity matrix and parity checks
- `evidence/original-source-manifest.json`, `evidence/provenance-hashes.json`, `SOURCE_MANIFEST.sha256`, `PACKAGE_MANIFEST.sha256`: source and deliverable hashes
- `analyze.py`: checks raw output, equality, clone/move ownership, capacity arithmetic, profile parity and unchanged source; emits the summary

On the same provisioned offline environment, run `./run-diagnostic.sh` and then `python3 analyze.py`. This rebuilds only the targeted core example/test, never the game or runtime. Frozen-source verification commands were `(cd /workspace/shared/ts4-lazy-encoded-cache-candidate/source && sha256sum -c ../VALIDATED_SOURCE_MANIFEST.sha256)` and `(cd /workspace/shared/ts4-combined-preparation-v2 && sha256sum -c VALIDATED_SOURCE_MANIFEST.sha256)`.

The deliverable ZIP contains source, scripts, evidence and raw logs only. Compiled binaries, build targets and toolchain caches are excluded. The original tiny DBPF test fixture is retained as inert source-test input. The existing full workspace suite was not rerun; verification is limited to this diagnostic's two focused tests, debug/release checks and source/lock preservation.
