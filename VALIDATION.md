> **2026-10-11 recovery development candidate:** the exact v8.4 source was recovered and hardened. See [recovery report](docs/RECOVERY_VALIDATION_2026_10_11.md), [Rust/offline validation](docs/OFFLINE_VALIDATION_2026-10-11.md), [runtime audit](docs/RUNTIME_AUDIT_2026_10_11.md), and [unattended benchmark integration](docs/UNATTENDED_BENCHMARK.md). This is source/test evidence, not a native Windows or Sims 4 release. Historical statements below describe their original checkpoints.

# Validation v8.4

## Completed in this source environment

- Independent 10,000-resource DBPF fixture: passed.
- Independent compact DBPF index (`flags=0x7`) self-test: passed.
- Deep DBPF audit self-test covering raw, zlib, deletion marker, corrupt zlib, header overlap, and resource overlap: passed.
- Three real CAS packages: 84 resources structurally validated; all 68 zlib streams reached exact EOF/size; all 16 raw resources matched declared sizes.
- Independent 84-resource byte-copy round trip: ordered TGI, metadata, stored-byte hash, and decoded-byte hash parity passed.
- Cross-package TGI collisions in the three samples: zero.
- TS4 DBPF 2.1 reserved header bytes 48–59: recorded without legacy hole-table interpretation; all three samples contain zeroes.
- Exact shared payload-range fixture: accepted; partial-overlap fixture: rejected.
- Obsolete and deliberately corrupted parsed-metadata cache rows: rejected and converted to safe cache misses.
- Independent snapshot contract self-test: passed.
- Independent NTFS USN contract validator: passed.
- Portable C++ compiled-snapshot runtime test with warnings denied: passed.
- Portable C++ generated-package cache-policy test with warnings denied: passed.
- Python source validators compile successfully.
- Compact-index test proves constants reconstruct the original ordered TGI keys and exact index boundary.
- Rust regression coverage rejects trailing bytes inside a declared DBPF index rather than accepting ambiguous metadata.
- Static delimiter audit across Rust/C++ sources: passed.
- Shard reuse is explicitly format-version gated; v8.3 physical outputs cannot be hard-linked into v8.4 even when source fingerprints match.
- Cache-policy test proves:
  - missing policy, unknown policy, off, and observe do not mutate flags;
  - only no-buffering/write-through are removed;
  - asynchronous/random-access flags survive;
  - write intent, create intent, and non-generated paths are untouched.

## Rust and Windows CI coverage added

The repository requires:

```text
PowerShell parser validation for every scripts/*.ps1
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets
cargo build --release --workspace
independent deep DBPF + compact + 10,000-resource validators
snapshot validator
USN validator
MSVC runtime build
CTest snapshot + cache-policy tests
```

The Rust test suite includes generated-index full-constant and partial-constant cases plus stale shard-format reuse rejection. The Windows launcher exposes `--cache-policy off|observe|normalize`, defaults to observe-only, and passes the selected mode through the suspended process environment.

## Not completed in this container

Rust, MSVC, the Windows SDK, NTFS change-journal access, and The Sims 4 runtime are not available here. Therefore this package does not claim:

- a successful native Windows v8.4 build;
- an injected standard or FPB launch;
- a measured main-menu speedup;
- save/Tray Importer parity;
- evidence that the current TS4 build actually requests no-buffering or write-through for generated packages;
- a PowerShell parser/runtime execution of the new benchmark harness in this Linux container.

Use `scripts/build.ps1`, then `scripts/benchmark-launch.ps1 -CachePolicy compare`. A release candidate is acceptable only if the source safety audit passes and the accelerated median is materially better without new errors, conflicts, save changes, or tool incompatibility.
