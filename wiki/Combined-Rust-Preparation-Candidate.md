> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

# Combined preparation candidate v2

13 October 2026. Separate source-development candidate containing exactly the frozen 97-test combined preparation source plus the reviewed NTFS token-formatting patch. The older combined artifact is unchanged. This is not a deployed mod, production merge, native Windows release, or game-speed result.

## Included changes

1. Durable parse-cache corruption repair with exact provenance/identity/fingerprint/encoding checks and transactional resource replacement.
2. Logical-cursor DBPF writing with checked byte accounting, explicit flush, independent physical-length check, sync/close/rename, and exact byte-parity regressions.
3. Exact 75-byte NTFS token formatting into one preallocated String, preserving lowercase padding, file-ID byte order and signed-USN reinterpretation.

The only source difference from frozen v1 is `crates/ts4accel-core/src/file_identity.rs`, byte-exact with the separately reviewed formatter candidate. The prior cache/writer source hashes remain identical. The mixed owned-cache proposal, partial journal-refresh remediation, physical staging candidate and decoder experiments are not integrated.

## Validation

- 101 distinct Linux Rust 1.85.0 tests pass in debug and again in release: 87 core, 11 CLI, 3 writer integration tests. Both examples compile as test targets and contain 0 tests.
- The total is 67 original tests + 16 cache-repair tests + 14 writer tests + 4 formatter tests. Repeated profiles do not increase the distinct count.
- 0 failed or ignored tests in either profile.
- Rustfmt, warnings-denied Linux all-target Clippy, and locked Linux release workspace build pass.
- Limited Windows-cfg all-target check and warnings-denied Clippy pass using `blake3/pure` and `LIBSQLITE3_SYS_USE_PKG_CONFIG=1`.
- Clean patch application and complete source reconstruction pass. All 103 packaged source files match the top-level manifest, without missing or extra source entries.

The Windows checks use SQLite pre-generated Rust bindings and external link metadata; no native SQLite library or Windows binary was linked. They do not qualify default BLAKE3 native assembly, bundled SQLite C compilation, Windows SDK/ABI/runtime behavior, or native release readiness. Windows runtime tests executed: 0. No vendor/game software was executed.

## Important inherited limitations

- This candidate deliberately retains the original journal-refresh implementation. Its callers still warn and continue after refresh errors or no-certificate results, and final-fence acquisition can remain optional. The separately reviewed partial refresh remediation is not included. Do not describe v2 as having fixed those launch-freshness gaps.
- No complete final portable inventory/config proof, immutable source-acquisition contract, open-writer protection or ABA-race solution has been added. Warm-journal/external-config coverage and full-hash proof consistency still need work.
- Cache repair's extra fence remains non-atomic and is not rechecked at database commit. Its source-mutation helper test does not inject mutation between parser completion and wrapper verification. Existing downstream source/output proofs remain mandatory.
- Writer failure/byte-parity tests do not replace Windows filesystem durability, atomic rename, source/temp mutation, or real copied-corpus qualification.
- Native MSVC/NTFS, Windows-only runtime tests, C++/PowerShell gates, supported fallback behavior, copied-mod-corpus preparation, cold/warm/incremental performance, memory/tail behavior, save/content/tool parity, game loading, FPS and frame-time lows remain unrun here.

## Performance scope

This v2 integration received correctness/build checks only. No combined-tree timing or allocation benchmark was run. Earlier writer timings and formatter allocation counts belong to their separate qualification artifacts and must not be presented as measurements of v2 or combined into an end-to-end gain. There is no game/loading-speed claim.

## Reproduce

Use official Rust 1.85.0; dependencies must already be cached for offline commands. From `source/`:

```sh
cargo +1.85.0 fmt --all -- --check
cargo +1.85.0 test --locked --offline --workspace --all-targets
cargo +1.85.0 clippy --locked --offline --workspace --all-targets -- -D warnings
LIBSQLITE3_SYS_USE_PKG_CONFIG=1 cargo +1.85.0 check \
  --locked --offline --workspace --all-targets \
  --target x86_64-pc-windows-msvc --features blake3/pure
LIBSQLITE3_SYS_USE_PKG_CONFIG=1 cargo +1.85.0 clippy \
  --locked --offline --workspace --all-targets \
  --target x86_64-pc-windows-msvc --features blake3/pure -- -D warnings
cargo +1.85.0 build --locked --offline --release --workspace
cargo +1.85.0 test --locked --offline --release --workspace --all-targets
```

All commands in this validation used:

```sh
export CARGO_HOME=/workspace/shared/ts4-toolchains/cargo
export RUSTUP_HOME=/workspace/shared/ts4-toolchains/rustup
export PATH="$CARGO_HOME/bin:$PATH"
export CARGO_TARGET_DIR=/workspace/shared/ts4-combined-preparation-v2/target
```

The combined patch applies directly to the recovered original with `git apply --check --whitespace=error` followed by `git apply`. Alternatively, the exact v1 combined patch and token-only patch are under `patches/` and apply in that order. The final reconstruction was compared across every source file.

Use top-level `VALIDATED_SOURCE_MANIFEST.sha256` to verify the delivered `source/` tree. `source/SOURCE_MANIFEST.sha256` remains its historical recovered-input manifest. All logs, command exit statuses, package versions and key source/input hashes are included. Cargo.toml and Cargo.lock are unchanged.

## Frozen inputs and output identity

- Frozen v1 ZIP SHA-256: `4feecf36719738decbf854cb339050662c97078726db3b13bcd2bfd5b2410960`
- Token-only patch SHA-256: `42800432377117a62f05e12b37614e12890e0658b5e1e9af4f8bc9a7ebfcfe34`
- Combined v2 patch SHA-256: `68625c41039d7e95ec16171f89d1e49e243458c6736485403be9fdbdc86c4dbd`
- Validated v2 source manifest SHA-256: `f6827863ccd4f73a2d5634d2352bb883a3f569fbee3d7b9a454bf3a305cf1610`

`SOURCE_HASHES.json` records the exact manifest/dbpf/file_identity/journal/scanner hashes and complete reconstruction result. The source-only archive excludes compiled binaries, target directories, downloaded crates/toolchains, Python bytecode and caches; original synthetic fixtures remain. No repository push, deployment, vendor launch or change to frozen v1/standalone artifacts was performed.


---

## Historical v1 qualification

# Combined Rust preparation candidate

13 October 2026. Isolated integration of the validated parse-cache repair and logical-cursor DBPF writer against the recovered Cargo 0.7.0 source. This is a source-development checkpoint, not a deployed mod or Windows/game release.

## Integration result

Both frozen patches apply cleanly in sequence to a fresh complete source copy. Their production edits do not overlap: cache repair changes manifest handling, its CLI caller and profiling example; the writer changes dbpf.rs. Original recovered source, individual candidate trees, dependencies and Cargo.lock remain unchanged.

The combined Linux Rust 1.85.0 workspace passes 97 distinct tests in both debug and release: 83 core, 11 CLI and 3 writer integration tests. This is the 67 original tests plus 16 cache-repair regressions and 14 writer regressions; counts overlap focused suites and must not be added again. All-target Clippy with warnings denied, all-workspace formatting and a locked Linux release-profile workspace build pass. Both test-profile results are recorded in the logs.

The final manifest.rs and dbpf.rs hashes match the separately qualified candidate files exactly. Combining them does not change their algorithms. The bundle contains a combined patch and full filtered source tree, with exact manifests and command logs.

## What the two changes do

- Cache repair makes rejected corrupt binary/legacy JSON cache encodings durably repairable under exact identity/fingerprint/encoding provenance checks. Actual Rust tests include real SQLite rollback, a separate writer lock and stale-target rejection before any mixed-report write. It does not remove source proofs or make arbitrary stale data reusable.
- The writer replaces buffer-draining position queries with checked logical byte accounting, preserves exact DBPF bytes and opaque compressed metadata/payloads, then explicitly flushes, checks physical size, syncs, closes and renames. Existing downstream verification remains mandatory.

Separate writer qualification found exact byte agreement for 720 synthetic timing outputs, with substantial many-small-resource preparation gains. Its large/buffer-boundary and tail results are inconclusive. Those timings were measured on the writer-only candidate, not on this combined tree; they are not end-to-end loading or FPS measurements. Cache repair received correctness tests, not a performance claim.

## Reproduce

Use the official Rust 1.85.0 toolchain with standard registry dependencies and existing C build tools. From source/:

    cargo +1.85.0 fmt --all -- --check
    cargo +1.85.0 test --locked --offline --workspace --all-targets
    cargo +1.85.0 clippy --locked --offline --workspace --all-targets -- -D warnings
    cargo +1.85.0 build --locked --offline --release --workspace
    cargo +1.85.0 test --locked --offline --release --workspace --all-targets

Offline commands require the unchanged locked dependencies already cached. The original debug test run fetched nothing new from the previously prepared shared cache. Do not infer Windows-only test coverage from Linux results.

## Provenance

Cache patch SHA-256: 66830e42b970b79fde1cbcf89d49c0505e9630cf52f5f1cac87558351469a3b0

Writer patch SHA-256: ba3714eb154c49d3a4fb96d61b70a2974bc612c38322a287a99995185f36969e

manifest.rs: 8bcc47309cd4eff7e9b60a9e99781c360984e3352e4a93230abda29081002bb1

dbpf.rs: 98c01c2aa3e69a39480b1bdfdec26936abebf686da71496e805ac8751e22e7ab

Unchanged Cargo.lock: fb046c90387ab76d43215604780d0c9346dbbf0231157fe96c0f1007642d435f

The recovered source retains its historical SOURCE_MANIFEST.sha256 and documentation. Use this bundle's top-level VALIDATED_SOURCE_MANIFEST.sha256 for the actual delivered combined tree. Bytecode caches, build targets, compiled binaries and downloaded dependencies are excluded.

## Remaining gates

- Native Windows/MSVC/NTFS, supported rename and source identity semantics, Windows-only Rust tests, C++/PowerShell runtime gates.
- Real copied-mod-corpus preparation, cold/warm/incremental states, memory and tail non-regression, filesystem durability and source/temp races.
- Cache parser-to-wrapper mutation injection, unsupported journal/final-proof cases and all separately documented retained assumptions.
- Game loading, content/save/tool compatibility, gameplay FPS and frame-time lows.

No engine decoder replacement is integrated. zlib-ng remains a separate experiment with tiny-call regressions, allocator differences and potentially observable generic output writes. No vendor executable was run, no process was patched, and neither production source nor the public repository was overwritten.
