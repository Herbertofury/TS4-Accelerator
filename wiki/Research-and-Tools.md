# Research & Tools

The current 0.7.1-dev.1 assessment retains the native Rust core and small C++
Windows adapter. Language rewrites, binary size reduction and engine hooks need
measured equivalent-work evidence; their names do not establish a speed gain.
See the [pinned optimization assessment](https://github.com/Herbertofury/TS4-Accelerator/blob/work/accelerator-release-0.7.1/docs/evidence/optimization-review.md)
for actual Fast Anything, Shrink Anything, Rust Anything and Google
migrate-to-rust applicability, commands and decisions.

## Current local binary report

`ts4accel analyze-game --game <path>` hashes and inspects declared PE tables in
the selected game/Simulation pair without executing either. The output is
public metadata and names, not vendor executable bytes. Static import lists
omit dynamically resolved activity; export names do not establish private
function signatures, ownership, thread rules or replacement compatibility.

The historical [Bin analysis](https://github.com/Herbertofury/TS4-Accelerator/blob/work/accelerator-release-0.7.1/docs/BIN_ANALYSIS.md)
is explicitly dated. No game binary bytes were newly retrieved during this
development checkpoint. Trace the actual installed build before choosing a
resource, decompression or scheduling intervention.

## DBPF/Sims

- ytaa/dbpf_reader
- sims4toolkit/compression
- stark-studio-labs/sims4-stark-devkit
- The Sims 4 Modders Reference DBPF/file-format documentation

## Windows runtime/performance

- GameTechDev/PresentMon
- Windows Performance Recorder / Analyzer
- TsudaKageyu/minhook
- microsoft/Detours
- Microsoft ProjFS docs
- Windows I/O rings docs
- PrefetchVirtualMemory docs

## Compression challengers

- ebiggers/libdeflate
- zlib-ng/zlib-ng

Nothing becomes a shipping dependency just because it benchmarks well in isolation. Codex must prove the bottleneck exists in TS4, byte/result equivalence, safe calling semantics and a real end-to-end gain.

## Highest-value next experiments

1. Qualify the conservative path on the exact current Windows/game pair and a
   disposable profile, including real winner and save/restart behavior.
2. Measure repeated discovery, ordering, metadata decoding, publication and
   source-proof cost with the complete mod workload.
3. Trace the distribution of unrelated file-hook calls before designing an
   allocation-free rejection path; preserve Unicode and Win32 error semantics.
4. Measure resource-manager/decompression work before proposing a narrow,
   build-specific adapter. Keep host-owned resource lifetime and buffer behavior.
5. Compare complete cold/warm/incremental launches and frame-time tails, retaining
   original content, load order and external-tool access throughout.
