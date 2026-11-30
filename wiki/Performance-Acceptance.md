# Performance Acceptance

“Faster” requires equivalent work and equivalent results.

The 0.7.1-dev.1 checkpoint has no current-game loading-time or frame-time claim.
Recovered October timings and new offline comparator/preparation measurements
belong to their recorded artifacts and workloads; they cannot be transferred
to the user's present game or machine.

## Required measurements

- cold startup -> main menu / first stable frame;
- warm startup;
- one-package incremental update/relaunch;
- representative lot/zone transition;
- frame-time/hitch distribution;
- CPU;
- peak/steady RAM;
- disk bytes/IOPS/queue behavior.

Record the exact TS4 build, mod/package count, total bytes, storage device, Windows build, GPU/driver, shader state and Memory Boost state.

## Invalid wins

Do not accept speed caused by:

- loading fewer mods/resources;
- changing conflict winners/load order;
- hiding scripts/config files;
- skipping validation;
- losing tool compatibility;
- consuming materially more memory/disk in a way that simply moves the cost elsewhere.

Use PresentMon and WPR/WPA alongside accelerator-owned timing so the benchmark has independent evidence.

## Existing measurement route

After disposable profile isolation and baseline safety have been verified,
the manual harness rotates ordinary, observe and normalize launches:

```powershell
.\scripts\benchmark-launch.ps1 -Game $Game -Mods $Mods -Workspace $Workspace -RunsPerMode 3 -CachePolicy compare
```

The manual route waits for the tester to identify a fully interactive menu;
retain that measurement limitation. The unattended route requires an
independently validated menu detector and explicit isolation evidence. See
[Unattended Benchmark](https://github.com/Herbertofury/TS4-Accelerator/blob/work/accelerator-release-0.7.1/docs/UNATTENDED_BENCHMARK.md).
A runtime `.ready` marker means hooks initialized, not that the game menu or a
save is ready.

Separate cold, warm and changed-input runs. Include source verification,
generation/reuse, launch, first useful result and full completion. Preserve
identical packages, settings and conflict winners, repeated samples and relevant
tail/resource metrics. `state/last-launch-preparation.json` describes preparation;
the benchmark CSV/JSON and external captures describe their own measured phases.

The default remains `observe`. The harness uses exact first-use diagnostic
messages to distinguish observed flags, normalization and retry. Its noise-margin
recommendation is only a candidate for further controlled trials, not a release
qualification. Prewarming is optional and must not turn a warm-cache number into
a cold-start claim or relocate mandatory cost out of the measured interval.
