# Compatibility

The accelerator must coexist with the normal Sims ecosystem.

## Executable identity and supported scope

The diagnostic/launcher accepts `TS4_x64.exe` with `Simulation_x64.dll`, or
`TS4_x64_fpb.exe` with `Simulation_x64_fpb.dll` in the same directory. Both must
be x64 PE32+ inputs. Use `analyze-game --game <path>` for a current read-only
report and `doctor` for the launcher checks.

A recognized historical hash pair identifies previously inspected bytes; it
does not certify a current installation or a new accelerator release. A known
EXE with an unexpected Simulation companion is rejected as mixed/partially
updated input. Unknown pairs receive no guessed internal-engine adapter.
The source supports the conservative physical-shadow path for unknown builds,
but that eligibility is not a game-tested compatibility claim.

The **0.7.1-dev.1** Windows DLL fixtures exercise a synthetic host, not the Sims
engine or a real mod collection. Standard/FPB game acceptance remains a release
gate for the exact candidate and selected game build.

## Required proof

- Sims 4 Tray Importer sees the real expected files/content.
- Sims 4 Studio workflows continue against the real Mods tree.
- `.ts4script` loading remains ordinary.
- Replacing/updating a source package invalidates the right cache/shadow unit.
- Generated accelerator files are not mistaken for source-of-truth mods by update tooling.
- Save/load/restart behavior remains normal.

For each generated resource/shard, diagnostics should be able to answer which original source file owns it.

## Filesystem and update behavior

NTFS journal and file-identity shortcuts are optional. Unsupported filesystems,
restricted journal access, lost history or changed state must use the supported
full verification route or report a concrete error. Verify OneDrive/filter-driver
and non-NTFS behavior on the target system; do not assume a fixture proves it.

Close mod editors/updaters during preparation when they hold write handles.
Windows leases deliberately reject those conflicts instead of generating from
unstable input. Updating a package between runs must invalidate its metadata
and affected generation while retaining identical precedence rules. Keep
mod-management tools pointed at original files, never generated shards.
