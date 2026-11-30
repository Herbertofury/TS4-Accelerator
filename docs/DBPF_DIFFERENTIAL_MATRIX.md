# Deterministic DBPF differential robustness matrix

## Scope and result

This is a bounded, synthetic-only parser/build equivalence pass. It does not launch Sims 4, use original Mods/Saves/Tray, infer game compatibility, or measure game speed.

On 2026-10-11 the current Linux release CLI passed:

- 58 structural cases: 39 accepted by the Rust parser and 19 rejected as expected;
- 58 isolated physical-shadow builds, including byte-identical preservation of 19 unparsed inputs and one duplicate-TGI input;
- three ordered resource-occurrence and final-winner scenarios;
- unchanged source hashes in every fixture;
- no unexpected parser rejection/acceptance, panic/crash, timeout, resource metadata/payload change, or winner mismatch.

Release CLI SHA-256 for that run:

```text
5b11be20659b5b04e08e1ea1c39f3db46cd926c1faaf9dbd08682ec7325160be
```

The result applies to that tested binary and these bounded cases only. New binaries require a new run. Normal Python and optimization mode (`python -O`) both passed during development. The runner is portable but has not yet been executed on native Windows in this environment.

## Repeat the pass

Run after a successful native release build, from the source/release root:

```text
python tools/run_dbpf_differential_matrix.py --cli target/release/ts4accel --output /path/to/NEW-disposable-evidence-directory
```

On Windows:

```powershell
$Evidence = Join-Path $env:TEMP ('ts4-dbpf-matrix-' + [Guid]::NewGuid().ToString('N'))
python tools/run_dbpf_differential_matrix.py --cli .\target\release\ts4accel.exe --output $Evidence
if ($LASTEXITCODE -ne 0) { throw "DBPF differential matrix failed: $Evidence/report.json" }
```

The output directory must not already exist. Do not point it at original game or user-data directories. Known Sims 4 original-path patterns are rejected; every fixture additionally gets its own `profile/Mods` tree and a separate sibling workspace, so the accelerator's full safety guards remain active.

Python 3.10+ standard library and the existing `deep_package_audit.py`, `reference_dbpf_validator.py`, and `generate_package_corpus.py` modules are required. No new packages, plugins, privileges, Windows-only APIs, shell interpolation, or game executable are needed. Python pathlib/subprocess argument lists and a portable read-only SQLite URI support spaced/Windows paths. There are no platform skips. Native execution remains the final portability check.

Each Rust CLI command has a 20-second limit. A timeout, panic marker, signal or unexpected Windows process exit status fails the pass. Only Rust CLI statuses zero and one are recognized as normal success/error, and each case's expected structural result must match. The runner stops at its first unexpected result and saves its active case, partial report, fixture bytes and stdout/stderr. It never changes core source automatically.

## Reproducible evidence

The fixed seed is `0x54A42026`. The full report records:

- exact CLI path and SHA-256, verified unchanged again at the end;
- runner and independent oracle source SHA-256 values;
- every case name, documented expected contract and expected result for each applicable oracle;
- fixture size and SHA-256, Rust verify logs, deep audit entry metadata/hashes and narrow-validator result;
- observed scanner safety class and independent passthrough/resource identity checks;
- winner scenario occurrence count, final winner count and ordered resource-sequence digest.

The fixture packages and disposable workspaces remain beside the report for reproduction. To inspect one failure, rerun `ts4accel verify --package <fixture.package>` directly. To regenerate everything, use the same runner/seed in a new output directory. No time-based random inputs are used.

## Meaningful cases

1. All eight compact-index constant-field flags, each with all-extended, all-nonextended and mixed entries (24 legal cases).
2. Empty packages with no constants and all constants.
3. Header/index/payload truncation, bad magic/version/index version, unsupported flag bits, an index overlapping the header, huge offset/count declarations, undersized/trailing index data and out-of-file resources.
4. Resource payload overlaps with the header/index and partial overlap with another resource.
5. Legal exact payload sharing under different TGIs, a zero-size resource at offset zero, reserved DBPF 2.1 words and short-offset precedence.
6. Contradictory uncompressed sizes, duplicate TGIs, non-default committed metadata and opaque/deleted/streamable/internal compression labels.
7. Valid zlib and two structurally plausible but decode-invalid zlib variants.
8. Cross-file conflicts, a priority boundary, and a byte-preserved duplicate-TGI passthrough barrier.

The source-order scenarios compare the entire ordered sequence of TGI, size, raw-size, compression, committed and stored-payload hash tuples against independently read generated outputs. This is stronger than checking only the final winner. Duplicate-TGI packages remain byte-identical; the tool does not invent a rule for how the real game interprets ambiguous internal duplicates. In the barrier scenario a later unambiguous package supplies the final conflicting winner.

## Oracle contract distinctions

“Mutated” does not mean invalid. The expected contract is declared before running a case.

- **Rust verify** reads DBPF headers/indexes and enforces structural layout. It intentionally does not decompress resource payloads.
- **Deep Python audit** also validates zlib decode integrity. `zlib-corrupt-stream` and `zlib-decoded-size-mismatch` are therefore expected Rust accepts / deep-audit rejects. The build must still preserve the exact opaque bytes and metadata; the runner independently checks that. Neither the runner nor the accelerator claims to repair those streams or make them game-safe.
- **Compact reference validator** was written for a narrower generated-fixture format: extended entries, unique TGIs and `committed == 1`. Its rejection of legal nonextended, duplicate-TGI or committed-zero source cases is recorded without calling that a Rust defect. It is required to pass where its stated contract applies. Generated committed-zero output is checked by the broader deep auditor and exact resource-copy oracle instead of weakening that narrow validator.
- **Scanner/build safety** is checked independently from parser acceptance. A structurally invalid source must be `passthrough-unparsed`, a duplicate-TGI source must be `passthrough-duplicate-tgi`, and their output bytes must exactly equal their inputs.

During runner development the existing safety guard correctly rejected a fixture workspace placed inside the implied user-data parent. The final fixture layout separates those roots; no guard was weakened. The older compact validator's committed-one restriction was likewise treated as a scope distinction, not used to reject preserved metadata or change the core parser.
