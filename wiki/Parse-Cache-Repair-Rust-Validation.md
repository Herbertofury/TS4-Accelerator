> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

# Parse-cache repair Rust validation

13 October 2026, Linux x86_64. This is an isolated source-development candidate, not a native Windows release, deployed change, or game/performance result.

## Result

The original 14 repair regressions passed on their first Rust run. No production logic, dependency, schema, or API fix was needed. The initial candidate failed `cargo fmt --all -- --check`; Rustfmt 1.85.0 formatting was applied. Two additional synthetic regressions close part of the reviewer's SQLite evidence gap. Final validation passed:

- 16 repair tests: 14 retained original tests plus 2 new tests.
- 3 existing manifest tests.
- 83 distinct workspace tests: 72 core and 11 CLI. The example test target compiled and contains 0 tests. These counts overlap the focused suites above; do not add them together.
- 0 failed, ignored, or measured tests; all discovered Linux workspace test targets executed.
- Warnings-denied all-target Clippy and all-workspace formatting checks.
- Locked Linux release-profile workspace compilation.
- Exact regenerated patch application/reconstruction, source hashes, decoder/API guard checks, and Python execution of the candidate's actual SQLite query/update strings.

The unchanged baseline independently passed all-target test compilation, all 67 original tests (56 core, 11 CLI), warnings-denied Clippy, and formatting before the patch was applied. No baseline failures or dependency/MSRV conflicts were found. The official locked dependencies were fetched; `Cargo.lock` and `Cargo.toml` are unchanged.

## Additional SQLite coverage

`repair_second_connection_stale_target_aborts_every_mixed_report_write` uses a separate connection to a real WAL-mode SQLite file. The scan has two intended repairs, an ordinary changed package, a new package, and a deleted package. A second connection either changes one target's fingerprint or deletes that target. Both variants reject the entire update before any database writes: SQLite `total_changes()` is unchanged, and complete package/resource row snapshots remain exactly equal through both connections. The other intended repair is also left untouched.

`repair_second_connection_write_lock_rolls_back_and_retry_repairs` holds a separate connection's `BEGIN IMMEDIATE` write lock. The updater reports SQLite `DatabaseBusy`, preserves all package/resource rows, and releases its failed transaction. After the other connection rolls back, the same still-valid scan repairs successfully and the next scan is a genuine cache hit. This is deterministic held-lock contention; it does not exercise every possible WAL snapshot/promotion race.

The original rollback regression now executes through actual Rust/rusqlite: an injected resource-insert trigger failure rolls back package and resource changes together, followed by a successful retry. Binary/legacy JSON durability, blob precedence, exact stale-target checks, ordinary full-hash behavior, passthrough, source changes/deletion, and replay rejection all pass.

## Scope and invariants

Only these four source paths differ from the recovered original:

1. `crates/ts4accel-core/src/manifest.rs`
2. `crates/ts4accel-core/src/manifest_repair_tests.rs`
3. `crates/ts4accel-cli/src/main.rs`
4. `crates/ts4accel-core/examples/profile_preparation.rs`

The three production files differ from the pre-validation candidate only by Rustfmt formatting. The test module retains all 14 earlier tests, replaces its obsolete “uncompiled” comment, and adds the two tests described above. Source proofs, scanner/discovery/parser/fingerprint logic, snapshot/build code, all existing report/options/stats layouts, and lockfile remain untouched. The original recovered source and the earlier candidate directory were not edited. Original `SOURCE_MANIFEST.sha256` verification passed before and after validation.

The validated source copy retains historical repository documentation and its baseline `SOURCE_MANIFEST.sha256`. Use the bundle's top-level `VALIDATED_SOURCE_MANIFEST.sha256` to verify the actual validated `source/` tree; the baseline manifest intentionally describes the recovered input, not this patch.

## Exact commands executed

Toolchain/environment:

```sh
export CARGO_HOME=/workspace/shared/ts4-toolchains/cargo
export RUSTUP_HOME=/workspace/shared/ts4-toolchains/rustup
export PATH="$CARGO_HOME/bin:$PATH"
export CARGO_TARGET_DIR=/workspace/shared/ts4-cache-repair-rust-validation/target
cd /workspace/shared/ts4-cache-repair-rust-validation/source
```

An explicit `+1.85.0` was used throughout; the repository's `stable` override did not select another toolchain. The official toolchain, Rustfmt and Clippy were installed into the isolated toolchain directory. No unrelated package was installed for this validation.

Before patch application:

```sh
cargo +1.85.0 test --locked --workspace --all-targets --no-run
cargo +1.85.0 fmt --all -- --check
sha256sum -c SOURCE_MANIFEST.sha256
cargo +1.85.0 test --locked --workspace --all-targets
cargo +1.85.0 clippy --locked --workspace --all-targets -- -D warnings
```

Original candidate and first validation:

```sh
git apply --check --whitespace=error /workspace/shared/ts4-parse-cache-repair-candidate/cache-repair.patch
git apply /workspace/shared/ts4-parse-cache-repair-candidate/cache-repair.patch
cargo +1.85.0 test --locked -p ts4accel-core --lib manifest::repair_tests -- --nocapture
cargo +1.85.0 fmt --all -- --check # Failed: formatting only; retained in logs.
cargo +1.85.0 fmt --all
cargo +1.85.0 test --locked -p ts4accel-core --lib manifest::tests -- --nocapture
cargo +1.85.0 test --locked --workspace --all-targets
cargo +1.85.0 clippy --locked --workspace --all-targets -- -D warnings
```

After adding the two synthetic tests:

```sh
cargo +1.85.0 fmt --all
cargo +1.85.0 fmt --all -- --check
cargo +1.85.0 test --locked -p ts4accel-core --lib manifest::repair_tests -- --nocapture
cargo +1.85.0 test --locked --workspace --all-targets
cargo +1.85.0 clippy --locked --workspace --all-targets -- -D warnings
cargo +1.85.0 build --locked --release --workspace
```

The final patch was regenerated as a unified diff against the recovered original, not as a patch on the initial candidate. Verification from the validation directory:

```sh
python static_checks.py
sha256sum -c VALIDATED_SOURCE_MANIFEST.sha256
```

`static_checks.py` checks original changed-file hashes, applies the regenerated patch to temporary original copies, requires byte-exact reconstruction of all four candidate files, and checks the API/SQL contracts. It does not substitute for the real Rust results recorded here. `logs/` contains actual command output and individual `.exit` status files. `validation_hashes.json` contains complete artifact/source hashes.

## Remaining unrun gates and limitations

- Native Windows/MSVC compilation, linking, execution, NTFS identity/USN/fallback transitions, Windows filesystem semantics, and supported native race/lock behavior remain unrun in this Linux validation. The Windows-gated test count cannot be inferred from the Linux run.
- The source-fence regression calls the helper directly after mutation. Mutation injected between parsing and the wrapper's post-scan fence remains untested end-to-end; no timing-dependent hook was added to production code.
- The extra fence is not an atomic source snapshot and is not repeated at database commit. Existing downstream source/output proofs remain mandatory. Delaying use of a returned scan does not make it fresh indefinitely.
- Current-row rejection applies to the documented identity/fingerprint/encoding fields; this does not claim general multi-writer safety for ordinary misses or every possible SQLite scheduling race.
- C++/PowerShell/native runtime gates were not rerun for this narrowly Rust-scoped patch. No game/vendor executable, injection, launch, real user Mods, save, or game data was executed or modified.
- No end-to-end performance, memory, allocation, or game-speed measurement was performed. Corrupt encodings still remain resident until the repair scan resolves provenance. This patch is separate from lazy-cache ownership work.
- No deployment, remote push, release packaging, or release-readiness claim is made. The attached source bundle excludes compiled binaries, downloaded dependencies, build directories, __pycache__ directories, and .pyc bytecode. Packaging filters nine existing cache files without modifying them locally; its validated manifest covers exactly the 99 delivered source files.

## Key SHA-256 values

- Initial candidate patch: `ea96fa573a399775a4b74f42609ebeacca2bdc03e5bd8f082fbd5beaef843f49`
- Validated patch: `66830e42b970b79fde1cbcf89d49c0505e9630cf52f5f1cac87558351469a3b0`
- Unchanged Cargo.lock: `fb046c90387ab76d43215604780d0c9346dbbf0231157fe96c0f1007642d435f`
- Validated source manifest: `516240b061328f96ad44dbe8993d218dcab24f42f5ffd060206d586f5d7847bd`
- Validated manifest.rs: `8bcc47309cd4eff7e9b60a9e99781c360984e3352e4a93230abda29081002bb1`
- Validated repair tests: `35b1022b088f0517a20b5cff4da3f642e67e3550d2e6629f380a2e2dcfa9c09d`


Independent follow-through: the final 83 workspace tests, formatting, warnings-denied Clippy, static patch reconstruction and source hashes were rerun successfully.
