# Development Checkpoint

**30 November 2026 — 0.7.1-dev.1, development and draft release only.**

## Recovered source identity

The selected baseline is the complete 103-file source tree from
`TS4-Accelerator-combined-Rust-candidate-2026-10-13.zip`, with Cargo version
0.7.0. Its archive SHA-256 is
`6778e48f7d10bb580d6a9943c879d85d741bd59fe39f94776eac865b39f4c2ad`.
Every selected source file matched its retained manifest; the manifest SHA-256
is `f6827863ccd4f73a2d5634d2352bb883a3f569fbee3d7b9a454bf3a305cf1610`.
The later real-corpus checkpoint embedded the same source bytes.

Recovery was committed as
[`0d4e07118448baa91c1ab10aa39bee8ed654caf7`](https://github.com/Herbertofury/TS4-Accelerator/commit/0d4e07118448baa91c1ab10aa39bee8ed654caf7).
This is a verified later development lineage, not a reconstruction of the old
missing 0.3.4 archive. Earlier V8/v8.4 descriptions and July/October game hashes
remain historical records. They do not describe the user's present installation
or certify the current candidate.

## What changed after recovery

- Preparation, shadow/snapshot publication and suspended launch share an
  explicit source-freshness contract. Final inventory and Resource.cfg checks
  remain mandatory when the optional journal shortcut is unavailable.
- Windows leases reject existing writers and deny write/delete access to known
  source files during the protected preparation/resume boundary. Ancestor
  directory leases prevent renames; a final enumeration checks added children.
  This is not an atomic snapshot of an arbitrarily changing directory tree.
- All six file detours preserve incoming and final Win32 last-error values
  across conversion, logging, retry and cleanup. Existing once-only cache-policy
  diagnostics remain compatible with the benchmark consumer.
- Deterministic production-hook tests and actual-DLL Windows fixture tests now
  cover the ready handshake, narrow paths, enumeration, mapped package reads,
  denied writes, unrelated paths and original-file readback.
- A separate required Windows pipeline fixture invokes the actual Rust launcher
  against original synthetic EXE/Simulation binaries and a generated DBPF. It
  checks the suspended startup, remote injection, readiness and resume sequence;
  its existence does not mean the exact-candidate run has passed.
- `analyze-game --game ...` inspects the selected EXE and exact Simulation
  companion read-only. It reports hashes and declared PE tables without loading
  game code, assigning private ABI compatibility, or installing hooks.
- The Rust package-ordering comparator avoids repeated normalization allocation
  for ASCII paths while retaining the previous non-ASCII comparison and exact
  precedence/tie rules. Its fixture benchmark must be distinguished from game
  loading or frame-time measurements.
- The DLL's native version resource derives from Cargo's workspace version.
  Build/package receipts identify the candidate and binaries; pinned dependencies
  and checksums preserve reproducibility.

## Evidence must match its claim

| Evidence | What it establishes | What it does not establish |
| --- | --- | --- |
| Verified recovery archive and manifest | Exact source provenance | Acceptance of every historical experiment |
| Rust, Python and portable C++ checks | The covered source/format contracts | Native Windows or game behavior |
| Production-hook mocks | Deterministic API forwarding and error contracts | Actual MinHook interception in Sims |
| Windows actual-DLL fixture | Covered behavior in a disposable synthetic host, when its exact-candidate job passes | Current-game launch, mod semantics, saves or speed |
| Actual Rust launcher fixture | Suspended startup, injection, readiness and resumed host routing, when its exact-candidate job passes | Sims loader behavior, game-owned TLS/DLL initialization, mod semantics or speed |
| `analyze-game` report | Observed identities and declared PE metadata | Runtime API coverage, safe private offsets or engine replacement |
| Offline preparation benchmark | The measured equivalent fixture workload | FPS or whole-game startup improvement |

Consult the exact commit's [Windows CI run](https://github.com/Herbertofury/TS4-Accelerator/actions/workflows/windows-ci.yml)
and packaged build receipt for current build/fixture outcomes. The suite's
existence and a prior successful run do not certify a changed artifact.

## Remaining promotion gates

The release stays an unpublished draft until the exact candidate has current
standard/FPB game launch and handshake evidence, real conflict-winner parity,
script and external-tool compatibility, disposable save/load/restart results,
protected-data before/after audit, and repeated cold/warm/incremental and
frame-time/resource comparisons. The actual user game and mod corpus were not
executed in this checkpoint's Linux development environment.

The previous Bin archive reference could not be retrieved through the connected
Drive access in this session. Retained analysis informed the investigation;
its bytes were not freshly rehashed. Run `analyze-game` on a stable local
installation or authorized private copy to establish the current identity.
Do not redistribute vendor binaries in source or release assets.

The pinned optimization assessments are recorded in
[the development assessment](https://github.com/Herbertofury/TS4-Accelerator/blob/work/accelerator-release-0.7.1/docs/evidence/optimization-review.md).
Their conclusions do not waive the project's real-game release gates.
