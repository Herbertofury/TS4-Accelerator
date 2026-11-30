> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

## Coverage-only follow-through: 167-test checkpoint

The published 164-test checkpoint remains frozen. A separate source copy adds three Linux tests in two test-only files; production code, dependencies, defaults, and launch routing are unchanged.

- **Real truncation:** hashing observes actual reads `AAAA`, `BB`, then EOF after a 12-byte file is truncated to six bytes. The digest matches those six bytes, and the strict observer rejects the unstable file.
- **Mixed-read limit:** ordered real writes produce completed states `AAAABBBB` → `CCCCBBBB` → `CCCCDDDD`, while hashing reads `AAAADDDD`, a whole-file state that never existed. The test deliberately changes mtime so this fixture is rejected. That rejection does not establish general coherent hashing or detection of every mixed read.
- **Actual cwd change:** an isolated single-test child captures relative Mods/config paths, changes its cwd to conflicting decoys, and still validates the original selection. Editing the original config is detected. The shared test runner's cwd stays unchanged.

All 167 distinct tests passed in both Linux debug and release: 153 core, 11 CLI, and 3 integration, with zero failures or ignored tests. Formatting, warnings-denied Linux Clippy, release build, and limited Windows-cfg check/Clippy passed. Independent source review found no bounded-scope blocker. Windows results are compile/cfg evidence only, not native runtime qualification.

The existing tests that deliberately demonstrate unobserved ABA and late-write outcomes remain unchanged and passing. `Proven` still means observed equality under stable-input assumptions; no coherent-snapshot, writer-exclusion, or game-speed claim is added.

The source-only evidence package includes all 107 source files, the two-file patch, exact command logs, review, and integrity manifests. Final tested source manifest SHA-256: `0303bd562928367fc0e97391653cf2adddd5de2d1ca512ac4544788d328e1a51`.


---

## Original frozen 164-test checkpoint

# Portable proof prototype results

13 October 2026. This is a source-development prerequisite for a safer final validation gate, not a deployed accelerator or game-speed result.

## Implemented outcome

The new core module captures canonical root evidence and explicit/auto Resource.cfg selection before preparation. An immutable contract copies the original report's ordered records, validates internal consistency, and binds them to the matching manifest, snapshot association and an opt-in receipt from the exact already-validated shadow-seal bytes. Capture does not walk membership or claim filesystem completeness.

Validation requires the same generation association, fresh root/config evidence, a complete production discovery pass, sequential fresh expected-scheme package observations, a second complete production discovery pass, and fresh config/root evidence again. Both membership passes compare count and every ordered tuple against the unchanged prepared baseline. There is no source cache, database reread, journal shortcut or absent-proof success branch in this new API.

The initial real adapter is Unix/BLAKE3. It uses the production EOF hash reader and ordinary read handles, compares pre/post handle/path metadata and object identity, and checks ancestor identity/link evidence. It never introduces broad write-denying handles. Expected NTFS tokens are strictly parsed but unsupported by the real adapter; no incompatible current digest can substitute for their old expected token.

Results are explicitly typed: `Proven(StableInputsObservedEquality)`, `Changed`, or `Uncertain`. Pathname absence is distinguished from read/handle-metadata failure, with original uncertainty error chains retained. Definite config appearance/disappearance, membership/order changes, metadata/token changes and root replacement are rejected. Unreadable/incomplete/unsupported evidence does not become defaults or success.

## Production compatibility boundary

Only nine core source files changed or were added. CLI, `windows_launch`, runtime, vendor/game software, Cargo manifests/lockfile, database schema, manifest/token/seal formats, production flags/defaults and launch routing are unchanged. The older optional-fence/config-freshness gaps are consequently not fixed in production by this artifact.

- Production discovery/sorting and ordinary token/hash functions retain their existing behavior. Discovery visibility is extended within the crate; no alternate glob/sort implementation supplies final proof.
- A new parse-from-text entry point calls the existing Resource.cfg parser. Existing load behavior is untouched. The new proof path is deliberately stricter about ambiguous absence/topology and read errors.
- Legacy sealed-shadow validation and miss/error order are retained. Its finish returns BuildReport directly. Receipt hashing, owned-field copies and construction occur only in the opt-in API, from the same bytes that passed validation. Tests count these new operations, not all loader allocations. Machine-code/codegen and total-performance nonregression remain unmeasured.
- The first prototype is report-bound. A journal summary cannot construct a historical expected inventory; warm-journal fallback and production integration remain separate work.

`source_diff.json` identifies every changed file and exact old/new hashes. `patch_reconstruction.json` records successful reconstruction of the entire candidate from the frozen baseline and patch, without missing or extra files.

## Validation results

The authoritative machine-readable execution record is `VALIDATION.json`; final commands and exit codes are in `../logs/final-command-status.tsv`.

- 164 distinct Linux tests pass in debug and again in release: 150 core, 11 CLI, three writer integration; zero failures or ignored tests in either final profile. Both example targets compile and contain zero tests.
- The inherited 101 tests remain included. New distinct tests: 41 portable proof, 15 strict identity, seven exact-seal receipt tests, totaling 63.
- Focused suites also pass. They exercise real temporary Mods/config/workspace files and existing discovery/parser/hash behavior. Additional matrix subcases are not counted as separate tests.
- Rustfmt, warnings-denied Linux workspace/all-target Clippy, and Linux release workspace build pass.
- The limited Windows workspace/all-target cfg check and warnings-denied Clippy both pass with zero reported warnings, using installed `x86_64-pc-windows-msvc` std metadata, `--features blake3/pure` and `LIBSQLITE3_SYS_USE_PKG_CONFIG=1`. Their final exits are recorded separately. This route uses pre-generated SQLite Rust bindings and external link metadata; it performs no native linking, SDK/toolchain installation or Windows execution. It does not qualify default BLAKE3 assembly, bundled SQLite C compilation, Windows ABI/SDK/runtime behavior or release readiness.
- Explicit `cargo +1.85.0`, locked/offline resolution, `CARGO_INCREMENTAL=0` and `RUSTUP_AUTO_INSTALL=0` were used. No dependencies were added or installed.
- Every final source file is hashed before/after final validation. Frozen combined-v2 source is independently rechecked against all 103 original manifest entries.

## Important real tests

- Persistent eligible package additions to already enumerated directories during later identity checks are rejected by the second real walk. Empty inventory still performs both walks and rejects its first arriving package.
- External config changes during hashing, auto absent-to-present transitions, explicit selection despite an unrelated standard config, true ordered-rule reversal, comment equivalence and malformed config handling are tested.
- Same-size/restored-time changed bytes are detected by fresh content hashing. Equal content/size/time replacement remains permitted under BLAKE3, preserving expected identity policy.
- Actual root replacement, leaf/ancestor substitution and ordinary skipped descendant links are covered. Public report path adversaries include parent components, rooted/absolute external paths and lexical `root/child/../` aliases; assertions require their early path-validation diagnosis so later manifest mismatch cannot mask a missing check.
- Real mode-bit permission failures for selected config, package and denied subtree were all exercised in this cloud environment. The denied traversal reaches root/directory entries but does not assert a particular number of candidates yielded first. The test explicitly reports unavailable branches on platforms/users that bypass mode-bit restrictions; none was unavailable in these final runs.
- Exact injected ENOENT handle read/metadata tests require uncertainty rather than a fabricated disappearance. Original error kind/code is retained.
- Seal tests exercise empty/nonempty success, malformed/missing inputs, safety-error ordering, exact-byte digest and replacement after validation. The old path's new-receipt work counters stay zero.

## Explicit limitations and missing proposed coverage

The original design matrix is broader than the implemented suite. The independent review records the gaps, including simulated successful/different NTFS/coalesced-token cases, a mixed-read stream demonstrating noncoherent bytes, actual truncation during the new real-file hash observation, truncated config reads/native sharing violations, and execution after an actual process-cwd change. Unsupported Windows root/NTFS behavior is a deliberate refusal, not simulated qualification.

Tests intentionally demonstrate that the following can remain unobserved and return conditional observed equality:

- A same-size/restored-time write to package A after A was hashed while package B is checked later.
- An eligible package added and removed entirely between the two membership walks.
- Config changed and restored between reads, or changed after the last config read.

No finite sequence here guarantees a coherent point-in-time tree, coherent bytes during concurrent writes, ABA detection, USN open-writer/mapped-writer behavior, stable inputs after return/before resume/after resume, or coherent preparation across index/payload reads. Inode reuse, transient path-component substitution and filesystem-specific identity semantics remain limits. These facts are part of the API scope, not hidden test failures.

The source proof also does not independently upgrade existing snapshot or shadow validation. Its generation association prevents accidental cross-capture reuse; it does not prove artifact immutability after capture. Stronger no-loss assurance requires separately reviewed source acquisition and native qualification.

## Costs and next gate

Each successful proof performs two complete directory walks, two config observations, two root observations and one fresh expected-scheme observation per package, with additional same-handle/path/ancestor checks. Forced-content proof rereads all selected bytes. It is sequential and bounded to one package read at a time. Capture adds no membership walk; the opt-in seal receipt adds one hash of already-read seal bytes plus its owned fields. Fixture preparation can reload the seal, while future integration should carry a receipt from the validation already occurring.

This is additional correctness work and may erase preparation-time gains on large libraries. No timing/allocation benchmark was run and no speedup is claimed. Mandatory Journal-or-Portable production routing, historical warm expectations, final placement after runtime readiness, surfaced native cleanup, and source-writer qualification require separate approval and tests.

## Review and workflow history

An independent source reviewer found no remaining blocking defect in the bounded Unix/BLAKE3 observed-equality scope after corrections. The review was completed before packaging and rechecked the final cfg-only adjustments. See `INDEPENDENT_REVIEW.md`.

Preserved intermediate issues:

1. Initial all-target Clippy failed on four test-only style issues: format-collect, redundant pattern matching and two complex test case types. They were corrected; the next run passed.
2. Independent review identified overly broad nested-ENOENT classification and an inadequately isolated rule-reordering test. Error mapping and specific test assertions were corrected; related root-kind/path-adversary coverage was strengthened. No intermediate test suite reported a failure.
3. A later Clippy attempt rejected the test permission literal `0`; it was changed to equivalent explicit octal `0o000`. The failed attempt and ledger are retained under `logs/pre-octal-final-attempt/`.
4. The first limited-Windows invocation used the artifact directory rather than `source/` and exited before compilation because Cargo.toml was absent there. The corrected invocation compiled and exposed only unsupported-platform dead-code/test-cfg warnings. A Unix-only test helper was cfg-narrowed, and the intentionally unconstructed non-Unix internal error vocabulary was documented with a not-Unix-only dead-code allowance. All affected final gates were rerun; no native adapter was added.
5. Two local artifact/edit helper attempts stopped before making changes: one exact-text pattern assertion and one nonexistent reconstruction cwd. They were corrected; successful final patch reconstruction is independently verified.

The source-only archive includes final and intermediate evidence. Cargo-reported build/test durations are ordinary execution logs and are not a performance experiment.
