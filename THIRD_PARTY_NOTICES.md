# Third-Party Notices

The Rust build resolves dependencies through Cargo. Their exact versions and licenses must be captured in the release process after `Cargo.lock` is generated.

The Windows runtime build fetches:

## MinHook

- Project: MinHook, The Minimalistic x86/x64 API Hooking Library for Windows
- Upstream: `https://github.com/TsudaKageyu/minhook`
- Pinned tag: `v1.3.4`
- License: 2-clause BSD

A production release must include MinHook's upstream license text and a generated dependency/license report for all Rust crates.

No EA, Maxis, Sims 4, or user mod binary is included in this repository or its intended release bundle.

## Research references (no copied code)

- Epic Games Unreal Engine Zen Loader documentation: offline dependency graph and containerized runtime loading design.
- raziell74/RAPID: prebuilt loose-file index and resource-registration injection design.
- QTR-Modding/SKSELoadTimeProfiler: startup instrumentation and CSV/TXT/Perfetto export design.
- Microsoft Win32 file buffering and CreateFile documentation: cache-bypass and write-through semantics.

These projects and documents informed architectural decisions only. No source code was copied into TS4 Accelerator.
