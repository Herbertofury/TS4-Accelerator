> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

# Explicit physical-only runtime snapshot staging candidate

## Scope and result

This isolated candidate adds `launch --snapshot-staging physical-only`. It skips the otherwise unused runtime snapshot installer/mapping/structural traversal while retaining the physical-shadow hooks. The default is `legacy`, with existing snapshot staging and readiness text preserved.

This is **runtime staging only**. Rust still builds/reuses/validates the compiled snapshot, stores its path, builds/verifies the physical shadow and performs the same source fences. No private resource-manager route is added or enabled. No production/game file or frozen combined source was changed.

Validation passed: 108 Rust workspace/all-target tests, formatting, warnings-denied Linux Clippy, new C++ policy/orchestration tests in debug and optimized NDEBUG builds, existing portable runtime regressions, and a Windows-cfg Rust compile-only check with the native-dependency settings described below. Native Windows execution and actual startup savings remain untested. This is a source candidate, not a release-ready DLL.

## Explicit selection and compatibility

Example flag on an otherwise unchanged Launch command:

    ts4accel launch ... --snapshot-staging physical-only

Use `--snapshot-staging legacy`, or omit the option, for the previous behavior. CLI accepts only those two exact tokens.

- RuntimeConfig gains `snapshot_staging`, defaulting to legacy when absent. Legacy serialization omits the new field, preserving the previous JSON shape. Explicit physical-only adds `"snapshot_staging": "physical-only"`.
- Launch diagnostics likewise omit the field for legacy and add it only for explicit physical-only. Snapshot metadata/path remains present because generation is unchanged.
- The new launcher removes every case variant of inherited `TS4ACCEL_SNAPSHOT` and `TS4ACCEL_SNAPSHOT_STAGING`. It emits the selected policy and emits a snapshot path only for legacy. Unrelated environment values and the existing accelerator-variable scrub remain intact.
- The runtime reads policy once: absent/empty or exact `legacy` preserves the old path; exact `physical-only` never calls the installer, even if a snapshot path is separately present. Unknown, oversized or unreadable policy fails closed before lease/staging/hooks.
- Physical-only readiness says the snapshot was intentionally omitted. Legacy success retains its counts and exact text; legacy snapshot failure remains nonfatal and retains “unavailable” text.
- New launcher plus old runtime: explicit physical-only omits the snapshot path, so the old source’s already-nonfatal absent-snapshot path applies; it lacks the new omission diagnostic. This is source reasoning, not a tested Windows mixed-version combination.
- Old launcher/config plus new runtime: absent policy retains legacy. Older launchers do not know to sanitize the new variable; use matching candidate launcher/runtime for the tested explicit-selection contract.
- No live policy changes, DLL live unloading, or in-process mode switching are supported.

## Preserved safety boundaries

The following core/runtime implementations are byte-identical to the frozen combined source: package scanner/cache repairs, DBPF parser/writer, shadow construction and verification, manifest identity, load-order proof, shadow seals, journal checks, source identity checks, snapshot validator/lookup, path policy/redirection, cache policy, read-only-open policy and workspace/game lease implementation.

Within runtime initialization, every valid policy still acquires the game lease before staging/hooks; lease failure stops work; hook failure prevents readiness; legacy snapshot failure alone remains nonfatal. Invalid new policy fails before callbacks. Final suspended-process NTFS fence, immediate-resume ordering and checkpoint commit remain untouched. No new filesystem redirect target or API hook is introduced.

## Source changes

- Rust CLI: `main.rs`, new `snapshot_staging.rs`, and minimal `windows_launch.rs` environment wiring
- C++ runtime: `dllmain.cpp`, new `snapshot_staging.h/.cpp`, new portable callback tests, CMake test/source registration and policy documentation
- Cargo manifests/lock and dependency declarations are unchanged

`physical-only-staging.patch` applies to the frozen combined source. `scope-verification.json` and manifests identify every changed/added file and unchanged safety-critical source. Historical input documentation inside `source/` is preserved; this top-level document describes the candidate’s actual validation state.

## Validation

Rust 1.85.0 with existing cached locked dependencies:

    cargo +1.85.0 fmt --all -- --check
    cargo +1.85.0 test --locked --offline --workspace --all-targets
    cargo +1.85.0 clippy --locked --offline --workspace --all-targets -- -D warnings

Run those from `source/`, with an isolated `CARGO_TARGET_DIR`. Tests passed: 22 CLI, 83 core, 3 writer differential. Eleven new Rust tests cover explicit CLI/default/invalid values, old-config shape/defaults, opt-in round-trip, unchanged legacy diagnostic shape, poisoned mixed-case inherited environment and repeated environment-policy selection.

Portable C++ checks:

    bash runtime-validation/run-runtime-checks.sh

The new helper tests cover 96 valid-policy callback scenarios, 17 invalid strings and an invalid enum in both debug and optimized NDEBUG builds. They check exact callback counts/order and show zero snapshot-installer calls in physical-only mode. Existing snapshot tests reject 21 malformed fixtures; cache, path and read-only-open callback-shim regressions also pass. Tests use owned fixtures and fake callbacks, not a game process.

An independent review reran all 108 Rust tests, with the output preserved as `logs/parent-rust-tests.log`. The reviewer also reported a passing C++17 `-Wall -Wextra -Werror -O2 -DNDEBUG` parser/callback matrix with the same 96 valid scenarios, 17 invalid strings and invalid enum. That C++ result is attributed review evidence; the candidate's retained directly captured C++ logs use C++23.

Windows-cfg compile-only validation also passed with existing toolchain/locked dependency caches:

    LIBSQLITE3_SYS_USE_PKG_CONFIG=1 cargo +1.85.0 check --locked --offline \
      --workspace --all-targets --target x86_64-pc-windows-msvc --features blake3/pure

This checks the actual Windows-only Rust module and tests for type consistency, including the `RuntimeConfig` destructuring and call to environment construction in `windows_launch.rs`. It uses altered native-dependency settings: the SQLite environment override selects the external-library build-script branch rather than compiling bundled SQLite, and BLAKE3 uses its pure-Rust feature. In this run, cross-target pkg-config was unsupported (all relevant override variables were absent); the SQLite build script fell back to external link metadata (`cargo:rustc-link-lib=dylib=sqlite3`) and copied pregenerated bindings. No SQLite library was provided, validated or linked. Build-script output and fingerprint evidence are retained in `logs/windows-sqlite-*`, with details in `logs/windows-native-dependency-details.md`. It does not link or execute a Windows program and does not prove native C/ABI/runtime compatibility. The unrelated pre-existing Windows Clippy `format_collect` lint was not part of this check; the passing warnings-denied Clippy result above is Linux-only.

Exact logs/commands are retained in `logs/`, `validation.json`, and `runtime-validation/`. Compiled executables, build targets, dependency caches and downloaded libraries are excluded from the source bundle. A quiet benchmark window for another worker was respected; no performance measurement was made for this policy candidate.

## Remaining gates

- Native Windows/MSVC DLL build, normal native-dependency Windows Rust build/link and execution of Windows-only tests, real Win32 environment-read behavior, MinHook initialization, status-file publication, leases and launcher/runtime integration
- Actual physical-only cold/warm readiness timing and mapped-memory/page-fault observation, compared against legacy with identical prepared state
- Matching-version and any intended mixed-version migration validation
- Real-game compatibility and release review

The Linux tests exercise the common Rust environment-construction helper and portable C++ orchestration. The separate Windows-cfg check covers Rust type wiring only. Neither executes Windows `DllMain` or the final launch wire-up. Skipping Rust snapshot generation is deliberately deferred.
