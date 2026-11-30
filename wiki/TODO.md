# Full TODO — TS4 Accelerator

This list reconciles the **0.7.1-dev.1** development checkpoint. The detailed
acceptance contract remains
[CODEX_MASTER_EXECUTION.md](https://github.com/Herbertofury/TS4-Accelerator/blob/main/docs/CODEX_MASTER_EXECUTION.md).
Its earlier 0.3.x recovery narrative is historical; see
[Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint)
for the verified 0.7.0 baseline and later changes.

## Implemented at this checkpoint

- [x] Recover and verify the complete independently retained 0.7.0 source.
- [x] Version new changes as 0.7.1-dev.1 and derive native DLL version metadata from Cargo.
- [x] Add mandatory inventory/configuration freshness checks and Windows source leases.
- [x] Preserve all six file hooks' last-error and retry/forwarding contracts.
- [x] Add deterministic hook tests and an actual-DLL disposable Windows fixture.
- [x] Add read-only `analyze-game` PE identities and declared-table diagnostics.
- [x] Record pinned optimization assessments without forced ports or destructive shrink actions.

## P0 — prove the recovered conservative path

- [ ] Reconcile the exact final candidate's Windows build, tests, package and artifact hashes with its receipt.
- [ ] Prove standard/FPB suspended launch/injection/handshake on the selected current game.
- [ ] Prove narrow redirect scope in the game, beyond the synthetic host fixture.
- [ ] Prove real DBPF conflict/load-order equivalence.

## P0 — safety

- [ ] Protected-path before/after hashes on the exact game test.
- [ ] Native reparse/symlink, filter-driver and update-race qualification.
- [ ] Source-change-during-build and failed-launch behavior under real Windows workflows.
- [ ] Interrupted generation/publication recovery on the exact artifact.
- [ ] Disposable save/load/restart proof.

## P1 — real speed

- Cold ordinary vs accelerated.
- Warm ordinary vs accelerated.
- One-package incremental update.
- Lot transition/hitch/frame-time comparison.
- CPU/RAM/disk I/O comparison.
- Environment metadata with every benchmark.

## P1 — ecosystem

- Sims 4 Tray Importer.
- Sims 4 Studio.
- Mod updater/manager behavior.
- `.ts4script` visibility.
- Source-to-generated resource diagnostic mapping.

## P2 — only after conservative proof

- Qualify the existing USN Journal shortcut and full-verification fallback.
- Measure existing optional PrefetchVirtualMemory behavior before I/O-ring experiments.
- libdeflate/zlib-ng if decompression is actually hot.
- Tiny NTFS stub + in-process virtual DBPF.
- Safe-boundary package activation/hot staging.

## Release gate

The release remains an unpublished draft until the exact artifact is
current-game runtime-proven and equivalent workloads show a measured gain with
no material content, compatibility, safety or resource regression. Do not replace
an unchecked gate with a historical count, fixture pass or prerelease label.
