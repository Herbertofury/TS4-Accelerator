# Optimization assessment — recovered 0.7.0 and 0.7.1 candidate

Date: 2026-11-30. Scope: the recovered source, the working release candidate,
supported diagnostic tools, and the C++ DLL policy boundary. This is source and
fixture evidence. It does not establish a Sims 4 loading-time or frame-time gain.

## Outcome

All four named assessments were performed. No automatic port or destructive
shrink operation was accepted. The best present target is reducing work in the
existing Rust scanner and verified incremental preparation path. Rewriting the
small native DLL solely because Rust is available is not supported by these
measurements.

| Assessment | Outcome | Evidence and decision |
| --- | --- | --- |
| Fast Anything | `no_safe_win` | Calibrated the independent DBPF validator and profiled the isolated C++ path-policy regression workload. The native Rust core has no applicable language backend. The C++ candidates fail the tool's supported bridge-type checks. |
| Shrink Anything | `no_safe_win` | Read-only library-aware scan, doctor and a scoped verifier completed. Preserve public APIs, independent reference implementations, tests and original content. No `cut`, cleanup or mutation-agent command ran. |
| Rust Anything | `no_safe_win` | Python and PowerShell analyses and a real Python validator profile completed. The tool does not support C++ or an already-native Rust migration. Independent validators and build orchestration remain in their existing languages. |
| Google migrate-to-rust | `no_safe_win`, `mode: assessment` | Reviewed the pinned skill and reference, ran its local census helper, and assessed the smallest useful C++ policy boundary. A native ABI adapter remains necessary and no measured advantage justifies a migration pilot for this release. |

The recovered baseline is commit
`0d4e07118448baa91c1ab10aa39bee8ed654caf7` on the release work branch.
The source recovery archive SHA-256 is
`6778e48f7d10bb580d6a9943c879d85d741bd59fe39f94776eac865b39f4c2ad`.
The final release receipt must identify the promoted commit separately; this
assessment also inspected subsequent working-candidate changes.

## Reviewed provenance and execution

Tools were reviewed from their official source, pinned, and extracted from
official Linux x86-64 release archives into one local assessment directory.
Archive SHA-256 values were checked before execution. No global installation,
agent setup, external code submission or production-data operation was used.
The official repositories' published advisory endpoints returned empty lists;
that lookup is acquisition provenance, not a security certification or a
dedicated project vulnerability audit.

| Tool | Version / immutable source | License |
| --- | --- | --- |
| [Fast Anything](https://github.com/EL4CTEO/fast-anything/tree/53161c9c9351e90c8fff2fcd8eb2bc31b0b79ef0) | 0.9.2 / `53161c9c9351e90c8fff2fcd8eb2bc31b0b79ef0` | MIT |
| [Shrink Anything](https://github.com/EL4CTEO/shrink-anything/tree/ea0c07e9f33611adaf03a5c47142c31a200d3ac2) | 0.1.1 / `ea0c07e9f33611adaf03a5c47142c31a200d3ac2` | MIT |
| [Rust Anything](https://github.com/erkamyaman/rust-anything/tree/1cc3cd4f618cc0f07305d901122240732fce4098) | 5.1.0 / `1cc3cd4f618cc0f07305d901122240732fce4098` | MIT OR Apache-2.0 |
| [Google migrate-to-rust](https://github.com/google/skills/tree/10c799ee69bcdb10b82836403d1531bfcc3d9d24/skills/developers/migrate-to-rust) | 1.0.0 / `10c799ee69bcdb10b82836403d1531bfcc3d9d24` | Apache-2.0 |

Official archive digests:

```text
fast-anything-x86_64-unknown-linux-gnu.tar.gz
ecf76a13f717734958d2cf0a4bb4af2be1471c07eaac8cff32f6d4c339b7a82e
shrink-anything-x86_64-unknown-linux-gnu.tar.gz
84776e1814bc9be80964b47869232fd70fe4230adfbc3d05a9e94279048bc358
rust-anything-v5.1.0-x86_64-unknown-linux-gnu.tar.gz
4da065607c7f4b9e7783f5440261a0f2ddf1dd2c6efb607acb48dd000991f911
```

The local Google helper is the exact upstream `scripts/telemetry.py`, SHA-256
`a9a9d02509aba54e2e14529d1ceac3191e71bc10e0171399ee78a12bdc4f1d73`.
Its report contains non-personal local-assessment labels and no source excerpts.

## Commands and observed results

Commands below run from the repository root. `A` is shorthand for
`.work/assessment`; the binaries actually used were under `$A/bin`.
Raw logs remain under `$A/results`. Fast's temporary C++ instrumentation ran
only against exact copied sources under `$A/path-policy`.

| Command | Exit / result |
| --- | --- |
| `fast-anything --json doctor` | Initially 1 while Cargo was unavailable; 0 after the local Cargo 1.100.1 toolchain was on `PATH`. |
| `shrink-anything doctor` | 0. Missing optional language tools are listed by the tool. |
| `rust-anything doctor --json` | 1. Cargo and the tool's own MCP self-check pass. Global Codex MCP/skill installation is absent, deliberately; no global setup was performed. Actual CLI analysis/profile commands below work. |
| `shrink-anything -C . scan --lib --json` | 0. Repeated on the final frozen source: raw root scan recognizes 68 source files, 20,442 lines, 806,472 bytes and 24 dependency declarations. This raw total includes the preserved third-party source, which is excluded from first-party metrics below. |
| `shrink-anything -C docs/third-party scan --lib --json` | 0. Scope-only census recognizes the two unchanged option-ext source files: 91 lines, 2,887 bytes and zero dependency declarations. These files are retained for notice/source availability and are not optimization candidates. |
| `shrink-anything -C "$A/validator" verify -- python3 -m unittest discover -s . -p test_validator_optimization.py -v` | 0; 2 tests pass against exact copied validators. This is a focused validation check, not a substitute for the full project suite. |
| `shrink-anything -C "$A/validator" weigh "$PWD/target/release/ts4accel"` | 0. Assessed Linux development executable: 6,300,944 bytes. No destructive follow-up was run. This is an intermediate Linux artifact, not the final Windows package. |
| `shrink-anything -C "$A/validator" report --lib` | 1, with “nothing has been cut yet”. The upstream report requires a destructive-cut baseline. No fake baseline was inserted and no cut was performed. This document records the read-only assessment. |
| `fast-anything -C "$A/validator" --json scan --calibrate -- python3 reference_dbpf_validator.py ten-thousand.package --minimum-resources 10000` | 0. Complete 10,000-resource synthetic DBPF validation. |
| `fast-anything -C "$A/path-policy" --json scan -- g++ -std=c++20 -O2 path_policy_tests.cpp path_policy.cpp -I.` | 0. Native policy regression workload executes; bridge eligibility is rejected for `std::wstring`, `std::wstring_view` and `std::optional<RedirectedPath>`. |
| `fast-anything -C "$A/validator" --json report` | 1, with “no benchmark yet”. No port was adopted, so there is no original-versus-port benchmark report to claim. |
| `rust-anything analyze tools --lang python --json --out "$A/results/rust-analyze-python-final.json"` | 0. Ten source files, four test files, ten units, 2,626 code lines, zero parse errors; nine ready and one caution are heuristic migration labels. Includes the native-build receipt helper. |
| `rust-anything analyze runtime/tests --lang python --json --out "$A/results/rust-analyze-fixture-python-final.json"` | 0. One source file/unit, 76 code lines, zero parse errors, labeled ready. This native PE smoke-test adapter remains an independent Python verifier; it is not a game performance target. |
| `rust-anything analyze scripts --lang powershell --json --out "$A/results/rust-analyze-powershell-final.json"` | 0. Six source files/units, 511 code lines, zero parse errors; five ready and one caution. Static parsing does not prove PowerShell execution or Windows compatibility. |
| `rust-anything profile "$A/validator" --lang python --json -- python3 reference_dbpf_validator.py ten-thousand.package --minimum-resources 10000` | 0. Same complete validator workload; no migration selected. |
| `python3 "$A/google-migrate-to-rust/telemetry.py" scan-codebase --telemetry "$A/results/google-migration-telemetry.json" --phase before --dir runtime/src` | 0, following local `init`; repeated after hook error-preservation changes. Census: eleven native source/header files, 1,104 code lines, maximum file 426 lines. Lexical hazard counts are heuristic matches, not confirmed bugs. |

The final **first-party source metrics** are **66 recognized files, 20,351 lines,
18,319 code lines, 803,585 bytes and 24 dependency declarations**. The pinned
Shrink CLI has no exclusion flag, so these metrics are the exact root-scan
counts minus the separate `docs/third-party` census; both raw outputs are
retained. The calculation is recorded in
`$A/results/shrink-first-party-final.json`. No ignore rules or source inputs
were changed to obtain it. These are source metrics, not package size.

The complete third-party notice collection, including the unchanged published
`option-ext` source, is outside the first-party optimization scope. Preserve its
exact upstream bytes and attribution. Its machine-readable inventory can add
lexical references to a whole-repository scan, so dependency-cut hints from
earlier scans are retained as historical observations, not silently upgraded
to proof that a dependency is used or unused. No notice or source-availability
file is a shrink target.

The validator fixture was created with:

```sh
python3 .work/assessment/validator/reference_dbpf_validator.py \
  .work/assessment/validator/ten-thousand.package \
  --make --count 10000 --minimum-resources 10000
```

It contains all 10,000 declared resources and is 800,040 bytes. SHA-256:
`57d527bda4c50701e6ea07c88ba62fe990fc81ea07a8cd545395ab3c3e10a9d5`.
The profiled validator source SHA-256 is
`9c036847dafe03c76d1417990fd4aca1d1594b065fc156f8a86f9a6e2ba94564`.
The path-policy implementation SHA-256 is
`f077da7be1533193c38f95260d08559d61db2f060c7049336f9c7932ab7a9cbf`;
its regression source SHA-256 is
`445f8074c4513817693c4bdb4ccec320dfa2c1eddafb020e12ef8ce3b4f974a6`.
Copied inputs were compared byte-for-byte with the repository after profiling.

## Findings and preservation decisions

**The validator is not the game bottleneck.** Fast measured 55.027 ms for the
unprofiled validator process and 56.952 ms for the instrumented run, an observed
profiling multiplier of 1.035. Its `require` helper took 2.619 ms across 40,008
calls. Rust Anything's separate profile found the same helper at 2.510 ms and
refused a return-value-only bridge because a no-op replacement could falsely
pass for a function that raises errors. Preserve the independent validator and
its error behavior. These single synthetic profiling observations do not
establish stable benchmark distributions or game speedups.

**The DLL should retain a native boundary.** Fast observed 35 path classifications
in the small regression workload, with 28.28 microseconds of instrumented
cumulative classifier time. That is useful eligibility and smoke evidence, not a
representative CreateFile trace or a runtime latency bound. A JSON bridge in a
per-file hook would add conversions and ownership transitions that this workload
does not justify.

**Shrink's proposed cuts are not accepted.** `notify` and `thiserror` declarations
were flagged without imports, but are retained in this assessment. Public
`RemovePathRedirectHooks`, `assert_read_source` and `replace_scan` remain. The
duplicated DBPF writer helpers in `tests/support/original_writer.rs` deliberately
provide an independent byte-equivalence oracle; sharing the production helpers
would weaken that proof. A small duplicated environment reader is not evidence
of a meaningful performance problem. All existing source, tests and content
remain present.

## Google migration assessment: six-section decision

### 1. Audit and original contract

The eligible legacy component is the project's native C++ DLL, not the proprietary
game executable and not the already-native Rust core. Its contract includes
Win32 calling conventions, UTF-16 paths, unchanged error/fallback semantics,
read-only redirection, native handle ownership, MinHook trampolines and process
lifetime. The original policy tests were executed through Fast's isolated C++
backend. No Windows or game result is inferred from Linux `wchar_t` tests.

### 2. Smallest possible safe Rust design

| Existing boundary | Possible future safe unit | Required native boundary |
| --- | --- | --- |
| `path_policy.cpp::ClassifyRedirectPath` | Borrowed UTF-16 path classification with explicit output-buffer ownership | Raw-pointer validation, calling convention, Windows path/case behavior and hook dispatch |
| `cache_policy.cpp::DecideGeneratedPackageCachePolicy` | Pure fixed-width flag decision | Win32 open, original flags, retry and error handling |
| `compiled_snapshot.cpp` parsing | Bounded slice-based snapshot reader | File mapping lifetime and independent cross-language format validation |

The pure unit could use `#![forbid(unsafe_code)]`. That would not make the native
FFI adapter, dependencies or entire game memory-safe. No migration was made.

### 3. API and call-site design

A prospective API would group mode, package ownership, access, disposition and
flags into a typed request and return a decision plus a borrowed path range.
The existing native call `DecideGeneratedPackageCachePolicy(mode, generated,
access, creation, flags)` already has a small boundary. Replacing it with a new
bridge has no demonstrated benefit. Keep native pointer and handle handling
outside a future safe kernel and avoid per-call serialization.

### 4. Complete parity requirements

Any pilot must compare exact decisions, output UTF-16 units, errors and fallback
effects for normal and verbatim paths, UNC paths, Unicode/case aliases, malformed
surrogates, alternate streams, reserved DOS names, dot components, trailing
spaces/dots, all supported open flags and filesystem races. Integer/path parity
is exact: no numerical tolerance applies. Preserve independent parser and
original-writer oracles. The current Linux policy tests do not cover the native
Windows ABI and do not supply a branch-coverage percentage.

### 5. Measurement and PGO decision

Measure real game path distributions, allocations per intercepted call and
full launch I/O before choosing a pilot. Compare the C++ baseline, any safe Rust
kernel, a native allocation-reduction candidate and their complete boundary
costs independently. SoA, SIMD and PGO are not justified by the tiny policy
fixture. No safe-Rust, SIMD or PGO stage was logged as completed; no invented
four-stage speedup chart was produced.

### 6. Roadmap and decision

No safe speed pilot is justified for this candidate. First remove proven
redundant work in native Rust and measure the supported Windows build. A later
path-policy pilot should preserve the current C++ fallback, use a caller-owned
buffer or similarly narrow ABI, and pass the full path/error corpus plus
interleaved real-game trials before promotion. The assessment is complete;
migration implementation and Windows performance proof are not claimed.

## Independent review of the native Rust improvement

The candidate scanner compares ASCII path bytes directly, folds ASCII case and
normalizes backslashes while comparing. This is equivalent to the previous
lossy-string/slash/lowercase ordering for ASCII input, without allocating strings
per comparison. If either path is non-ASCII, the original comparison remains in
use, including its lossy-encoding behavior. Exact-case tie-breaking, priority,
depth, rule ordinal and stable sorting remain unchanged. The ordinary pairwise
equivalence test is separate from the explicitly ignored performance experiment.

The release-mode experiment sorted the same 50,000 complete deterministic ASCII
paths in twelve alternating baseline/candidate and candidate/baseline pairs.
Every result was asserted equal to the original complete order. An independent
readback of the log found:

| Metric | Original comparator | Candidate comparator |
| --- | ---: | ---: |
| Median of twelve sorts | 95.747 ms | 28.390 ms |
| Minimum observed | 89.793 ms | 26.627 ms |
| Maximum observed | 236.447 ms | 32.597 ms |

The ratio of medians is 3.373×; the median of paired ratios is 3.327×. The
236.447 ms original-path outlier is retained in the evidence. Twelve runs do not
establish reliable p95/p99 tails. This is a measured sort-only improvement on
this synthetic ASCII workload, with independently reviewed ordering equivalence.
It is not a 3.373× game-load claim. The actual game, Windows launch and total
preparation performance still require their own measurements.

Reproduction:

```sh
cargo test --locked --release -p ts4accel-core \
  scanner::tests::benchmark_path_order_equivalence -- --ignored --nocapture
```

The new `analyze-game` path is already native Rust and requires no language
migration. Its read-only PE parser has ten passing focused regression tests,
including every truncated fixture prefix, bounded import/export tables, ordinal
and delay imports, explicit unresolved bound-IAT names, and unchanged fixture
file hashes. This proves the synthetic diagnostic path, not analysis of game
bytes that were unavailable in this session.

The weighed Linux executable reports `ts4accel 0.7.1-dev.1` and has SHA-256
`f219dd16b4a45cb9394c7220d92dd14e3739d33a4c35475af0b101202a9bc733`.
It predates the final diagnostic, launch and safety fixes;
the final Windows receipt must identify the actual shipped binary separately.
No before/after binary-size reduction is claimed.

## Prioritized causal work

1. Keep launch freshness fail-closed through the final process-resume boundary.
   Journal-based reuse must preserve complete inventory/configuration proof and
   detect source changes; a warning followed by launch cannot prove freshness.
2. Reduce repeated package-ordering, parser and manifest work while preserving
   full precedence and payload identity. The allocation-free comparator is the
   present bounded candidate; complete source/resource counts remain unchanged.
3. Investigate a no-allocation rejection path for unrelated global file-hook
   traffic. Current path classification copies and lowercases before checking
   the Mods prefix. Use Windows trace and parity evidence before changing it.
4. Treat the compiled TGI snapshot as staged infrastructure until a verified,
   build-specific resource-manager adapter actually consumes it. Its presence
   alone does not eliminate the game's DBPF parsing or replace engine code.
5. Measure whole cold and warm launches, including preparation, hooks, package
   opens, time to a usable save and frame-time tails. Preserve scripts, CC,
   payloads, Resource.cfg precedence and original data throughout. Prewarming
   or moving mandatory work later cannot establish a causal gain.

## Evidence limits

The final frozen native-launch/safety source census manifest contains
84 source-tree/build-input files and has SHA-256
`61a77be3cdeff3bba2b35f5ddcc2310d068b4a162538c3deb7fe1e4a1cbe92f5`.
It includes the Cargo files and lockfile, pinned Rust toolchain, `crates`,
`runtime`, `scripts`, `tools` and workflow inputs; `docs/third-party` is excluded.
Each input was compared byte-for-byte with its Git blob at the source freeze.
The local manifest is
`$A/results/assessed-source-manifest-final.json`; each sorted entry records its
relative path and SHA-256. The accompanying static assessments were refreshed
at commit `92a0a3bb585c62dec594726bc7586a7e088f0944` without rerunning the
earlier performance experiments or treating them as measurements of new code.
Reconcile changed input hashes before reusing any result for a later candidate.
Full project tests, packaging, final artifact digests, native Windows CI and
actual Sims 4 acceptance belong in the single final release receipt. Neither
tool success, a static PE report nor fixture equivalence substitutes for those
runtime checks.
