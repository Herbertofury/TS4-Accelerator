> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

# Refresh candidate Windows-cfg Rust checks

13 October 2026. **Compiler-only cross-target evidence with altered native-dependency configuration.** No Windows binary or game/vendor software was executed; no SDK installed. Frozen refresh source and its delivered ZIP were not changed.

## Results

- Recovered baseline: fresh all-workspace/all-target `cargo check` for `x86_64-pc-windows-msvc` passed.
- Refresh candidate: fresh all-workspace/all-target `cargo check` for the same target passed.
- Warnings-denied Windows-cfg Clippy: failed identically on both baseline and refresh in unchanged `crates/ts4accel-core/src/file_identity.rs:142`, lint `clippy::format_collect`. The 16-byte file ID uses `.iter().map(|byte| format!("{byte:02x}")).collect::<String>()`. This is a pre-existing lint, not introduced by refresh. No source fix or lint suppression was applied in this check.
- Windows tests executed: 0. Native Windows builds/links executed: 0. Runtime/NTFS/injection/game behavior remains unqualified.

Workspace package artifacts were explicitly cleaned before each final baseline/candidate check, preserving dependency artifacts but forcing actual compilation of each source tree. Final logs show both core and CLI package paths being checked. The check includes test and example code for the target but does not execute it.

## Native-dependency qualification

The official Rust 1.85.0 MSVC standard-library target and existing lockfile's Windows crates were downloaded. No project or lockfile change was made. A target-specific fetch was insufficient for two host-side locked import-library packages, so one baseline `--locked` check fetched `windows_x86_64_gnu` 0.52.6 and 0.53.1 as needed; subsequent checks ran offline. Downloading those dependencies did not execute their Windows code.

The check enabled BLAKE3's `pure` feature and `LIBSQLITE3_SYS_USE_PKG_CONFIG=1`. This avoids testing the default BLAKE3 native assembly and bundled SQLite C compilation. SQLite uses its existing pre-generated bundled Rust bindings and emits external link metadata; no native SQLite library was provided or linked. These choices allow Windows-gated Rust code to be checked without an MSVC compiler/SDK, but **do not establish a default-feature Windows build, linkage, ABI/runtime behavior, or native release readiness**.

## Commands

Setup:

```sh
export CARGO_HOME=/workspace/shared/ts4-toolchains/cargo
export RUSTUP_HOME=/workspace/shared/ts4-toolchains/rustup
export PATH="$CARGO_HOME/bin:$PATH"
rustup target add --toolchain 1.85.0 x86_64-pc-windows-msvc
cargo +1.85.0 fetch --locked --target x86_64-pc-windows-msvc
```

Final checks in each separate baseline/candidate source directory:

```sh
export CARGO_TARGET_DIR=/workspace/shared/ts4-refresh-windows-check-assessment/target
export LIBSQLITE3_SYS_USE_PKG_CONFIG=1
cargo +1.85.0 clean --target x86_64-pc-windows-msvc -p ts4accel -p ts4accel-core
cargo +1.85.0 check --locked --offline --workspace --all-targets \
  --target x86_64-pc-windows-msvc --features blake3/pure
cargo +1.85.0 clippy --locked --offline --workspace --all-targets \
  --target x86_64-pc-windows-msvc --features blake3/pure -- -D warnings
```

Actual logs and exit files are under `logs/`, particularly `baseline-windows-cfg-check-final`, `refresh-windows-cfg-check-final`, and the matching Clippy logs. The initial `WINDOWS_CHECK_ASSESSMENT.md` records the pre-install blockers and remains historical.

## Remaining limits

The new Windows refresh branches now have actual Rust type-check evidence. Native tests must still verify directory/file IDs, empty-corpus behavior, NTFS continuity/capability failure, config races, persistence failure, post-Certified fence loss, and safe suspended-process cleanup/resume policy. The intentionally retained fallback/final portable/config-proof gaps are unchanged. Public API migration, source-stability/open-writer/ABA concerns, and real Windows release gates remain outstanding.

## Versions and source identity

```text
rustc 1.85.0 (4d91de4e4 2025-02-17)
binary: rustc
commit-hash: 4d91de4e48198da2e33413efdcd9cd2cc0c46688
commit-date: 2025-02-17
host: x86_64-unknown-linux-gnu
release: 1.85.0
LLVM version: 19.1.7
cargo 1.85.0 (d73d2caf9 2024-12-31)
clippy 0.1.85 (4d91de4e48 2025-02-17)
x86_64-pc-windows-msvc
x86_64-unknown-linux-gnu
```

The evidence ZIP includes 98 files each in `baseline/` and `source/`, with all 196 entries verified against `CHECKED_SOURCE_MANIFEST.sha256`. It contains source and logs only, excluding downloaded crates, toolchains, build outputs, bytecode and binaries. Both source trees match their authoritative originals byte-for-byte.

- Checked-source manifest SHA-256: `3a58a3551db16585e6605c29ecd73c8546961ac1ff093d4e2e91544fc1fcd30c`
- Frozen refresh ZIP SHA-256: `cea112a57ecf8dd29f777666d62888af00f88076ad0af6e95d6af21a679265fc`
- Unchanged file_identity.rs SHA-256: `af8232084736d44dcfb1e21eb25e5beebe4215a55214018a612cd45b6002d5f1`
- Unchanged Cargo.lock SHA-256: `fb046c90387ab76d43215604780d0c9346dbbf0231157fe96c0f1007642d435f`

Final counts are two distinct successful typecheck cases (baseline, refresh), two failed warnings-denied Clippy cases with the same baseline lint, and zero Windows runtime tests. These are separately executed checks, not an independent external review.
