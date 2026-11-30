> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

# Journal-refresh outcome candidate: Rust validation

13 October 2026. Isolated Linux x86_64 correctness validation with official Rust 1.85.0. This is a qualified source-development proposal, not merge approval, a Windows release, deployment, or a complete safe-launch fix.

## Subsequent compiler-only Windows check

[[Windows Cfg Rust Checks]] now records successful fresh baseline and refresh Windows-target all-target Rust typechecks, using BLAKE3 pure and SQLite external-binding configuration. This supersedes the earlier unrun Windows-cfg status only. Default native dependency compilation, linking, all Windows tests and runtime behavior remain unqualified. Windows-cfg Clippy fails on the same pre-existing format_collect lint in both trees; no suppression was used.

## Results

- First unformatted candidate run: all 84 workspace tests passed.
- Final candidate: all 84 tests passed again, comprising 67 core and 17 CLI tests; 0 failures, 0 ignored. The profiling example compiled as an all-target test target and contains 0 tests.
- The coordinating reviewer independently reran all 84 debug workspace tests on the final source and confirmed another clean pass; its separate raw log is included as `logs/parent-independent-tests.log`.
- Focused refresh suites: 11 core tests and 6 CLI tests passed. These 17 tests are included in the 84-test total; do not add the counts together.
- All-workspace Rustfmt check passed after formatting.
- Warnings-denied all-workspace/all-target Clippy passed.
- Locked, offline Linux release-profile workspace build passed.
- Static caller/outcome/export/config guards and clean regenerated patch application passed.
- A complete filtered copy of the recovered source plus the regenerated patch reproduced every final source file byte-for-byte.

The initial Rustfmt check failed on the proposal's formatting. Applying `cargo +1.85.0 fmt --all` was the only source change. No compilation, test, or Clippy defect required a semantic fix. A second fresh copy of the initial candidate was independently formatted and compared against the final source tree: they are byte-exact. All 17 original added tests remain unchanged apart from formatting; no new tests were added.

The cached dependencies were used with `--locked --offline`. No dependency download, additional installation, lockfile change, or Cargo.toml change was needed. The prior 67-test recovered-source baseline was separately validated earlier in this session; this report's executed test counts concern the refresh candidate itself.

## What the passing tests establish

The helper-level tests exercise identical and changed inventory, added members, same-scheme strong-token changes, hash/USN policy mismatch, definite-change precedence, differing unknown tokens, selected external config mutation/deletion, default config appearance, and comment-only semantic equivalence. CLI tests exercise the explicit Certified/Dirty/Uncertain/Unsupported/IdentityPolicyIncompatible policy and rejection when a required fence cannot be acquired.

Important limits to those results:

- The Linux empty-inventory test executes the public API and non-Windows Unsupported branch. It does not execute the Windows empty-corpus branch.
- The failed-fence test exercises the actual acquisition helper, but on Linux the reuse implementation reports Unsupported. It does not inject Windows checkpoint corruption, journal loss, or a suspended process.
- The error-propagation test uses a miniature caller with the same `?` pattern. It does not inject errors through either complete preparation/launch path.
- A synthetic CLI test constructs a Certified result and prints a certificate message. No actual NTFS certificate was created in this run.
- Linux compilation and Clippy do not type-check the `cfg(windows)` refresh implementation.

## Scope preserved

Only these three files differ from the recovered original:

- `crates/ts4accel-core/src/change_journal.rs`
- `crates/ts4accel-core/src/lib.rs`
- `crates/ts4accel-cli/src/main.rs`

The original candidate directory and recovered source were not modified. Initial candidate hashes still match exactly, and the recovered `SOURCE_MANIFEST.sha256` verification passes. This candidate is independent of the parse-cache repair and other combined work.

The proposal still distinguishes positive Dirty evidence, post-start Uncertain outcomes, initial Unsupported capability, policy-incomparable identities, and successful certification. It preserves the deliberate legacy fallback for Unsupported/IdentityPolicyIncompatible and preserves the stricter post-Certified required-fence behavior. No checkpoint serialization format, public report layout, discovery/parser behavior, source-data policy, or launch semantics were changed during this validation.

## Remaining blockers and unrun gates

1. Unsupported and IdentityPolicyIncompatible still retain the pre-existing unfenced fallback. A final portable inventory/config proof has not been supplied. Passing tests do not certify these fallback launches as freshness-safe.
2. Config revalidation remains stage-local and semantic. The warm journal-reuse arm and changes after the refresh guard, including external config, still require final proof. Comment-only changes remain deliberately equivalent.
3. The full-hash/USN scheme mismatch remains incomparable; no coherent full-hash final-proof design or immutable source-acquisition contract was added.
4. Windows/MSVC compilation/linking, native NTFS/USN execution, failure injection, journal continuity, post-Certified fence loss, persistence/read errors, directory/file identity changes, and suspended-process cleanup/resume behavior remain unrun. The Windows-gated test count is not established by this Linux run.
5. Stable-input/open-writer/ABA/mapped-write hypotheses remain unresolved. No test here proves an atomic source revision.
6. Identical unknown token strings still bypass token-kind classification because equality is checked first. This documented robustness concern was preserved rather than expanded into an unrelated semantic change; no scanner-generated-input regression was demonstrated.
7. The refresh API remains a public signature change requiring external-caller migration. Contract/version migration review is still necessary despite unchanged checkpoint encoding.
8. No C++/PowerShell native gates, vendor/game execution, real-game save/tool parity, timing, memory, or performance measurement was performed. No release-readiness or speed claim is made.

## Exact validation commands

The work used a new filtered copy at `/workspace/shared/ts4-refresh-rust-validation/source` and a separate build directory:

```sh
export CARGO_HOME=/workspace/shared/ts4-toolchains/cargo
export RUSTUP_HOME=/workspace/shared/ts4-toolchains/rustup
export PATH="$CARGO_HOME/bin:$PATH"
export CARGO_TARGET_DIR=/workspace/shared/ts4-refresh-rust-validation/target
cd /workspace/shared/ts4-refresh-rust-validation/source

cargo +1.85.0 fmt --all -- --check # Initial failure: formatting only.
cargo +1.85.0 test --locked --offline --workspace --all-targets
cargo +1.85.0 fmt --all
cargo +1.85.0 fmt --all -- --check
cargo +1.85.0 test --locked --offline -p ts4accel-core --lib change_journal::tests::refresh -- --nocapture
cargo +1.85.0 test --locked --offline -p ts4accel --bin ts4accel refresh_launch_contract_tests -- --nocapture
cargo +1.85.0 test --locked --offline --workspace --all-targets
cargo +1.85.0 clippy --locked --offline --workspace --all-targets -- -D warnings
cargo +1.85.0 build --locked --offline --release --workspace
```

The regenerated `refresh-outcomes.diff` applies directly to the recovered original. In a fresh disposable source copy:

```sh
git apply --check --whitespace=error /path/to/refresh-outcomes.diff
git apply /path/to/refresh-outcomes.diff
```

From the validation directory:

```sh
python check_candidate.py
sha256sum -c VALIDATED_SOURCE_MANIFEST.sha256
```

The static checker was copied and made whitespace-tolerant for Rustfmt output; its original source/caller/outcome guards are retained. Its recovered-source path is environment-specific. Static checks do not replace the actual Rust results. Raw logs and exit statuses are under `logs/`.

## Artifacts and hashes

The ZIP contains the complete 98-file source tree, patch, this report, logs, hashes, and review history. `__pycache__`, `.pyc`, build directories, compiled program binaries, and downloaded dependencies are excluded. The original synthetic package test fixture is retained. Every packaged source entry is listed in `VALIDATED_SOURCE_MANIFEST.sha256` and verified directly from the ZIP, with no missing or extra source entries.

The repository's own `source/SOURCE_MANIFEST.sha256` remains its historical recovered-input manifest. Use the top-level `VALIDATED_SOURCE_MANIFEST.sha256` for this delivered candidate.

- Validated patch SHA-256: `093fa5d146f25302d9bb82ec5881e7b1cabce0c4413dd66f049a94d25fe7df0e`
- Validated source manifest SHA-256: `a3af0c43721da27c43e5661877d9138001ca172860e94dc0967cb78d404eeabd`
- Unchanged Cargo.lock SHA-256: `fb046c90387ab76d43215604780d0c9346dbbf0231157fe96c0f1007642d435f`

Complete individual changed-file hashes are in `validation_hashes.json`. The earlier README/review are included as dated history; this report supersedes only their formerly unrun Linux Rust validation status, not their retained design/native limitations.
