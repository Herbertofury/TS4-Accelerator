# Local TS4 Bin Inspection Notes

These notes were produced from the user-supplied `Bin.7z` on 2026-07-10. The repository intentionally does **not** redistribute any EA executable, DLL, shader binary, or other game asset.

## Exact inspected build

| File | Reported file version | SHA-256 |
|---|---:|---|
| `TS4_x64.exe` | `1.125.59.1030` | `8ed219270317adc91a1c76b7616d96671fe1f6c49c005052b71a55d1e5f0574a` |
| `TS4_x64_fpb.exe` | `1.125.59.1030` | `392dd6078ac366a5295f059bfae0d588234b310eded040ddb4753ec41e980d32` |
| `Simulation_x64.dll` | `1.200.0.711` | `cf90cc7a30f1bacadfc2d8382b2ef1d79a34217ec09fff8b577aaffd0c11f92a` |
| `Simulation_x64_fpb.dll` | `1.200.0.711` | `fbbaa87e5353f2ad82f63e3fdbe80c50c156df7a72289a4bfb43661384f8817b` |
| `python37_x64.dll` | inspected companion | `98e15859a0f44dd39c3cc85d8fc8b8a6194a1e686221cc97c6691eea3ce03e83` |
| `res/Shaders_DX11.precomp` | inspected companion | `734ea81e166befcdff8a3c06e22be4471900834920653a48ad89f9339fb4d638` |

The executable PE timestamp observed during inspection was 2026-06-18. Hashes are compatibility identifiers for this exact supplied Bin, not authenticity certificates.

## Relevant static imports

The current `Simulation_x64.dll` imports the file APIs that matter to the physical-shadow runtime, including:

- `CreateFileW`
- `CreateFileA`
- `ReadFile`
- `SetFilePointer`
- `SetFilePointerEx`
- `FindFirstFileW`
- `FindNextFileW`
- `GetFileAttributesExW`

`python37_x64.dll` also imports file-open, mapping, enumeration, and read APIs. The protected executable exposes little useful static import information, so no internal resource-manager address is inferred from the executable alone.

## Changes made because of this Bin

1. Added exact executable plus matching Simulation DLL fingerprints for standard and FPB builds.
2. Added mixed/partial-update rejection. A known executable paired with the wrong Simulation DLL aborts before preparation or injection.
3. Added a safe unknown-build profile. Unknown builds remain eligible only for the verified physical-shadow redirect; internal resource-manager adapters remain disabled.
4. Added `CreateFileA` interception because the current Simulation DLL imports it.
5. Added the game-build profile to the injected runtime environment and per-launch runtime status.
6. Added session-specific ready/failure files so a stale status from an older process cannot authorize a new launch.
7. Added an OS-held game lease so a second launch or rebuild cannot mutate the workspace while accelerated TS4 is active.

## Deliberately not enabled

No signature scan, internal address, structure layout, package-registration hook, resource-stream hook, or decompression hook is enabled from static inspection alone. Those features require repeatable runtime traces and live Windows validation for each exact build. Unknown or changed binaries fall back instead of receiving a guessed patch.
