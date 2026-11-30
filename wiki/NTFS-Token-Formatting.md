> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

# NTFS token formatter: standalone validation

13 October 2026. Official Rust 1.85.0, Linux x86_64. This isolated micro-candidate removes avoidable temporary formatting allocations and resolves a pre-existing Windows-cfg Clippy lint. It is not a merged change, a native Windows release, or a loading-speed claim.

## Change and preserved semantics

Only `crates/ts4accel-core/src/file_identity.rs` differs from the recovered original. A private platform-neutral helper builds the existing token in a single String with capacity 75:

```text
ntfs-usn:<16 lowercase hex volume digits>:<32 lowercase hex file-ID digits>:<16 lowercase hex USN digits>
```

The helper uses a fixed lowercase hexadecimal lookup table. Volume serial and `usn as u64` are rendered from big-endian bytes, producing the same zero-padded 16-digit numerical hexadecimal representation as the original format string. The 16 file-ID bytes remain in their original byte order. The signed-USN cast remains exactly the same modulo-u64 reinterpretation.

No Windows API call, file acquisition, error/fallback path, BLAKE3 hashing, token prefix/domain, parser/cache contract, source fence, checkpoint schema, launcher path, or final proof was changed. The helper is included for Windows builds and platform-neutral tests. It has no new dependency and exposes no new public API.

The legacy formatter remains only as a parity/probe oracle. Its narrowly scoped `#[allow(clippy::format_collect)]` is confined to that intentionally historical test oracle; production code does not suppress the lint.

## Correctness results

- 71 Linux workspace tests passed: 60 core and 11 CLI; 0 failed, 0 ignored. The example target compiled and contains 0 tests.
- The 67 original tests remain, plus 4 new tests:
  - exact prefix, field widths, separators, ASCII and zero padding;
  - all 256 file-ID byte values, each exercised in every file-ID position;
  - seven volume boundaries crossed with eight signed-USN boundaries, compared against the legacy formatter;
  - mixed file-ID bytes confirming original byte order.
- Rustfmt check passed.
- Linux warnings-denied all-target Clippy passed.
- Locked offline Linux release-profile workspace build passed.
- All-target Windows-cfg `cargo check` and warnings-denied Clippy passed under the explicitly limited dependency configuration below.
- Regenerated patch applies cleanly to a complete filtered copy of the recovered original and reproduces every candidate source file byte-for-byte.

The prior separate Windows-cfg check reproduced the exact `clippy::format_collect` failure in the unchanged baseline file at line 142. Its log is included here. This formatter removes that production lint without changing unrelated files or hiding production warnings.

## Allocation-only probe

`prepare_allocation_probe.py` extracts the actual final candidate helper and the retained legacy oracle into `allocation_probe.rs`. Their hashes are recorded. The standalone host probe was compiled with Rust 1.85.0, edition 2021, `-C opt-level=3` and a counting wrapper around `std::alloc::System`.

The probe first verifies equality for 10,000 varying volume/USN inputs. It then performs four alternating-order rounds of 10,000 legacy and 10,000 candidate tokens, counting only the formatter call/drop loop. Printing and preflight equality checks occur outside the enabled counter. Both returned values and inputs pass through `black_box`. All four rounds produced identical counts:

| Per 10,000 tokens | Legacy | Candidate |
|---|---:|---:|
| Allocation calls | 170,000 | 10,000 |
| Reallocation calls | 40,000 | 0 |
| Bytes requested by allocation calls | 1,500,000 | 750,000 |
| New sizes requested by reallocation calls | 1,800,000 | 0 |

Per token, the measured change is 17 allocations plus 4 reallocations to 1 allocation and no reallocations. Summing requested allocation sizes and reallocation new sizes gives 330 bytes versus 75 bytes per token in this probe. That sum is allocator-request volume, not peak/live memory, and includes storage requested again during growth.

These are measurements of the pure formatting helper on this Linux Rust/allocator setup. They exclude file opening, NTFS queries, hashing, scanning, database work and launching. They are not Windows allocator measurements, timing measurements, end-to-end memory savings, or evidence of faster game/loading behavior. The final token remains exactly 75 bytes in both implementations.

## Windows qualification

Windows-cfg checks used:

- target `x86_64-pc-windows-msvc` with official Rust 1.85.0;
- Cargo feature `blake3/pure`;
- environment `LIBSQLITE3_SYS_USE_PKG_CONFIG=1`;
- existing pre-generated SQLite Rust bindings and external link metadata, without a native SQLite library or Windows link step.

This validates the Rust Windows call site and helper types, including `FILE_ID_INFO` field compatibility, and checks Windows-gated Rust/test code. It does not validate default BLAKE3 native assembly, bundled SQLite C compilation, native linkage, SDK/ABI/runtime behavior, or real NTFS identity acquisition. Windows tests executed: 0. Windows binaries linked or executed: 0. No vendor/game execution occurred.

## Exact commands

```sh
export CARGO_HOME=/workspace/shared/ts4-toolchains/cargo
export RUSTUP_HOME=/workspace/shared/ts4-toolchains/rustup
export PATH="$CARGO_HOME/bin:$PATH"
export CARGO_TARGET_DIR=/workspace/shared/ts4-token-format-candidate/target
cd /workspace/shared/ts4-token-format-candidate/source
cargo +1.85.0 fmt --all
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

cd ..
python prepare_allocation_probe.py
mkdir -p probe-build
rustc +1.85.0 --edition=2021 -C opt-level=3 allocation_probe.rs -o probe-build/allocation_probe
./probe-build/allocation_probe
sha256sum -c VALIDATED_SOURCE_MANIFEST.sha256
```

Compilation and the probe started only after the other worker confirmed its unrelated quiet timing window had ended. No performance time measurement was made by this formatter probe.

## Artifact integrity and limits

The source bundle contains 98 original-tree files with only the one intended source file changed, plus this report, standalone patch, probe source/generator/results, hashes and logs. No compiled binaries, downloaded crates/toolchains, target directories, `__pycache__`, or `.pyc` files are included. The original synthetic DBPF test fixture is retained.

Use top-level `VALIDATED_SOURCE_MANIFEST.sha256` for the delivered `source/` tree; the repository's own `source/SOURCE_MANIFEST.sha256` remains the historical recovered-input manifest. Every source entry is verified directly from the archive against the top-level manifest, including checking for missing/extra source entries. `Cargo.lock` and Cargo.toml are unchanged. Original source and frozen refresh/cache/combined work were not edited.

- Patch SHA-256: `42800432377117a62f05e12b37614e12890e0658b5e1e9af4f8bc9a7ebfcfe34`
- Candidate file_identity.rs SHA-256: `7bc53bf8254f3b169facba47d3528f41b026eb7ff06862efb25fe80674348d1f`
- Original file_identity.rs SHA-256: `af8232084736d44dcfb1e21eb25e5beebe4215a55214018a612cd45b6002d5f1`
- Validated source manifest SHA-256: `1e32aee05a0f35466f0f16c2e85343f67cfbcd81be0bb53276a569e7b66ff221`

A native Windows run is still needed before qualification of the actual file/USN acquisition path. Existing source-stability and final-proof limitations are unaffected. Any later merge/composition requires its own integration tests; this candidate was deliberately kept separate.
