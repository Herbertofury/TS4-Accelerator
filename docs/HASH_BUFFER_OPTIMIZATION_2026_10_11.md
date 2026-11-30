# Small-file content hashing: development evidence

## Retained change

Only files whose already-observed length is at most 4,096 bytes use a single
4,096-byte hashing scratch buffer. Larger files retain the original 1 MiB
`BufReader` plus 1 MiB scratch-buffer implementation. Six scanner/seal call sites
reuse metadata they already obtained. Standalone token functions retain their
interface and obtain their own length hint.

The hint chooses an implementation, never an acceptance rule or read limit.
Both implementations read through actual EOF. Growth, truncation, short reads,
zero-length files, buffer boundaries, multichunk inputs and I/O failures have
regression coverage. Exact BLAKE3 tokens, source fencing, provenance validation,
resource verification and output-corruption recovery remain required.

This is development code; native Windows acceptance remains open.

## Evidence leading to the change

The unchanged 10,000-package corpus still spent a median 311.5 ms hashing its
content tokens sequentially, 72.8 ms in the parallel source fence, 123.1 ms in
cached scan and 165.6 ms in shadow processing. These overlapping diagnostic
phases are not additive. Five allocation-tracked passes separately measured
20,972,370,000 requested bytes per token pass. Almost all were two 1 MiB buffers
per tiny file. Requested allocation volume is not peak memory.

For those same 10,000 tiny files, retained scratch-buffer capacity is 40,960,000
bytes across all calls instead of 20,971,520,000 bytes. Token strings and other
allocations are additional. Larger-file allocation behavior is deliberately
unchanged.

## Final paired matrix

Each pair alternates AB/BA order. Timed binaries were preserved; an isolated
candidate used the baseline lock implementation so the independent lock safety
fix could not contaminate the comparison. Compilers and Wine attempts had
finished before this matrix. Source hashes and generated-package byte parity
were verified outside timing. Corruption keeps size and restores timestamps;
all previous output reuse must be rejected.

| Workload | Pairs | Before median | Candidate median | Change | Candidate slower pairs |
|---|---:|---:|---:|---:|---:|
| 10,000 tiny packages, unchanged | 6 | 484.87 ms | 283.37 ms | -41.56% | 0 |
| 256 mixed packages, unchanged | 12 | 253.06 ms | 250.78 ms | -0.90% | 4 |
| 256 mixed packages, output corruption | 12 | 197.95 ms | 203.23 ms | +2.67% | 6 |
| Large-only packages, unchanged | 12 | 238.63 ms | 245.99 ms | +3.08% | 8 |
| Large-only packages, output corruption | 12 | 251.14 ms | 228.66 ms | -8.95% | 4 |

Mixed and large distributions overlap substantially. Mixed corruption IQRs are
187.79–214.37 ms before and 187.98–213.47 ms after. These workloads are
inconclusive: neither a general improvement nor zero regression is established.
The clear tiny-corpus reduction is preparation timing on Linux. It does not
measure NTFS USN behavior, game startup or FPS, and must not be combined with
an earlier resource-comparison optimization's 54% result from different runs.

## Rejected candidates and retained raw evidence

A broad size-adjusted-buffer candidate produced a clean mixed-corruption median
198.3→210.8 ms (+6.3%, 8/12 slower). Reusing metadata at all six call sites did
not fix this: 201.8→221.7 ms (+9.9%, 7/12 slower). Neither implementation is
retained. Earlier exploratory runs overlapped brief failed Wine bootstrap
attempts and are explicitly marked potentially contaminated. No unfavorable
observations were excluded.

The final tiny/mixed elapsed values were recovered to six decimal places from
retained stdout after large-fixture setup failed: its workspace was correctly
rejected inside the protected input parent. Only that disposable fixture layout
was corrected; completed measurements were not rerun. Large-only runs retain
per-run host-clock timestamps. This recovery limitation is recorded in the raw
JSON.

Raw evidence files retained with the development workspace:

- `second-phase-profile-before.json`, `second-phase-profile-after.json`
- `hash-timing-caveats.json`
- `hash-buffer-clean-comparison.json`
- `hash-buffer-refined-clean-comparison.json`
- `hash-buffer-small-clean-comparison.json`
- `hash-small-timings.log`, `hash-small-large-timings.log`
- `hash-second-optimization.patch`, `hash-second-binary-identities.json`

Preserved baseline SHA256:
`57203da27700c240ccbda74b7e73af115351d5218ff4f7fc449d1d06af36734e`

Retained small-file timing candidate SHA256:
`d387752ed82dcb5c593aa74d72217290670137fd01b22473c252630bfd34e06d`

The final aggregate release also includes the separate lock-hardlink safety fix;
its hash is intentionally different from the isolated timing candidate.

## Reproduction and gates

To reproduce the deterministic mixed DBPF correctness/performance matrix with
preserved binaries and fresh disposable fixtures:

```sh
python tools/benchmark_buffer_verification.py --before OLD_BINARY --after NEW_BINARY --output NEW_DIRECTORY --pairs 12 --packages 256
```

This additionally exercises same-size/restored-timestamp source mutations and
independent deep DBPF/zlib audits. It writes all observations and binary hashes.
Exact captured five-workload runs and scripts are retained in the evidence
workspace; the table above is not an assertion that another host reproduces its
medians.

Final stable and Rust 1.85.0 workspace tests pass: 67 tests (11 CLI, 56 core),
including the parent's lock-hardlink regression. Formatting, warnings-denied
Clippy and Linux release compilation pass. Full Windows GNU release linking and
all-target test-executable linking pass with bundled SQLite and normal BLAKE3
features. Windows MSVC-cfg linting passes, but is only a type/lint gate.
Windows executables were not run; native MSVC, loader/injection/NTFS fixtures and
actual game acceptance are still required.
