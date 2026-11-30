# TS4 Accelerator

**Reduce package-loading work while preserving the complete mod collection.**

TS4 Accelerator is a Windows project for reducing Sims 4 package discovery and
DBPF index work. The Rust core builds a verified physical shadow outside the real
Mods tree. A small native DLL redirects the game's reads of the generated
Resource.cfg and reserved package namespace. Scripts, ordinary mod files,
Saves, Tray and the installation remain outside that generated-data path.

## Current development checkpoint

The complete, independently retained **0.7.0** source was recovered and verified
on 30 November 2026. New work is versioned **0.7.1-dev.1**. This is a development
checkpoint with an unpublished release draft; current-game acceptance remains
open. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint)
for provenance, changes and the exact proof boundary.

| Area | State |
|---|---|
| Complete 0.7.0 source lineage | Recovered; archive and source manifest verified |
| Strict DBPF parsing, cache, ordering and physical shadows | Implemented with independent fixture checks |
| Final source/configuration freshness | Mandatory inventory recheck and Windows read leases added |
| Native file hooks | Last-error/retry contracts hardened; actual-DLL fixture coverage added |
| Windows build and fixture result | Must match the exact candidate's CI/build receipt |
| Current Sims launch, save/restart and tools | Still require real-game qualification |
| Whole-game loading and frame-time gain | Not established by this checkpoint |
| Private resource-manager replacement | Disabled; mapped snapshot is staged data only |

## Start here

- [Getting Started](https://github.com/Herbertofury/TS4-Accelerator/wiki/Getting-Started): build, inspect and prepare a controlled test.
- [Architecture and Safety](https://github.com/Herbertofury/TS4-Accelerator/wiki/Architecture-and-Safety): ownership, leases, redirection and rollback.
- [Compatibility](https://github.com/Herbertofury/TS4-Accelerator/wiki/Compatibility): supported inputs and remaining ecosystem checks.
- [Performance Acceptance](https://github.com/Herbertofury/TS4-Accelerator/wiki/Performance-Acceptance): equivalent baseline/accelerated measurements.
- [Troubleshooting](https://github.com/Herbertofury/TS4-Accelerator/wiki/Troubleshooting) and [TODO](https://github.com/Herbertofury/TS4-Accelerator/wiki/TODO).
- [Historical Research Archive](https://github.com/Herbertofury/TS4-Accelerator/wiki/Research-Archive): retained experiments and prior findings, with their original limits.
- [Source repository](https://github.com/Herbertofury/TS4-Accelerator) and [Windows CI](https://github.com/Herbertofury/TS4-Accelerator/actions/workflows/windows-ci.yml).

## Release rule

A compiled public release remains gated on the exact artifact running the
current game with equivalent content and conflict winners, successful save and
restart, protected-data and external-tool checks, and measured target-workload
improvement without a material regression. A prerelease label does not waive
those gates. Historical reports and synthetic tests retain their stated scope.
