# Offline runtime/frame-pacing evidence

`tools/analyze_presentmon.py` reads already captured files. It does not install or run PresentMon, collect ETW, change permissions/settings, inject render hooks, or launch TS4. Its results describe presentation pacing, not startup or simulation throughput. No game capture or performance improvement has been demonstrated by these synthetic tests.

## Source-grounded format boundary

As checked on 2026-10-11, the official release list includes [PresentMon v2.6.0](https://github.com/GameTechDev/PresentMon/releases/tag/v2.6.0). This first analyzer deliberately accepts only that version's console/default format, with an exact collector binary SHA-256.

`MsBetweenPresents` is the interval between application Present calls, in milliseconds. Display duration and GPU/CPU work metrics are different measurements and are not aliases. [Console metric documentation](https://github.com/GameTechDev/PresentMon/blob/v2.6.0/README-ConsoleApplication.md)

Important documentation/source discrepancy: the tagged default CSV emitter uses `CPUStartTimeInMs`; `CPUStartTime` belongs to the legacy `--v2_metrics` output, which does not emit `MsBetweenPresents`. The analyzer follows the [tagged CSV writer](https://github.com/GameTechDev/PresentMon/blob/v2.6.0/PresentMon/CsvOutput.cpp), and the [command-line implementation](https://github.com/GameTechDev/PresentMon/blob/v2.6.0/PresentMon/CommandLine.cpp) confirms default millisecond timestamps. It refuses legacy/QPC/date-time aliases rather than guessing units. PresentMon's [v2.5.1 release notes](https://github.com/GameTechDev/PresentMon/releases/tag/v2.5.1) include an FPS-percentile-ordering fix, another reason to preserve exact versions rather than combine them.

## Usage

```text
python tools/analyze_presentmon.py baseline.capture.json
python tools/analyze_presentmon.py baseline.capture.json observe.capture.json --output comparison.json
python tools/test_analyze_presentmon.py
```

Python 3.10+ standard library only. Inputs stay unchanged. Output defaults to stdout. An optional output file must be new; the tool refuses overwrite, including its own previous report. Put reports in a separate evidence workspace, never the game installation or original user-data tree.

## Capture manifest contract

Each externally finalized CSV needs a sidecar JSON. The example below shows the required shape; replace the illustrative SHA-256 strings with actual 64-character lowercase hexadecimal hashes and use actual capture metadata. The analysis tool does not manufacture these attestations or declare that capture succeeded.

```json
{
  "schema": "ts4accel-presentmon-capture-v1",
  "evidence_kind": "external-game-capture",
  "run_id": "unique-baseline-capture-id",
  "condition": "baseline",
  "collector": {
    "name": "PresentMon",
    "version": "2.6.0",
    "format": "console-default",
    "binary_sha256": "REPLACE_WITH_EXACT_COLLECTOR_BINARY_SHA256"
  },
  "metric": {
    "column": "MsBetweenPresents",
    "unit": "ms",
    "semantics": "present-call-interval",
    "timestamp_column": "CPUStartTimeInMs",
    "timestamp_unit": "ms"
  },
  "context": {
    "scenario_id": "fixed-live-mode-camera-route-v1",
    "scenario_script_sha256": "REPLACE_WITH_SCRIPT_SHA256",
    "profile_sha256": "REPLACE_WITH_DISPOSABLE_INITIAL_PROFILE_SHA256",
    "content_sha256": "REPLACE_WITH_MODS_CONTENT_SHA256",
    "game_sha256": "REPLACE_WITH_GAME_EXECUTABLE_SHA256",
    "renderer": "DX11",
    "settings_sha256": "REPLACE_WITH_GRAPHICS_SETTINGS_SHA256",
    "machine_id": "stable-machine-hardware-fingerprint",
    "os_build": "exact-Windows-build",
    "gpu_driver": "exact-driver-version",
    "hags": "off",
    "cache_condition": "safety-audited-warm",
    "simulation_speed": "normal-unpaused",
    "display_id": "resolution-refresh-VRR-vsync-and-frame-cap-identity",
    "measurement_protocol_sha256": "REPLACE_WITH_PROTOCOL_SHA256",
    "collector_options_sha256": "REPLACE_WITH_CAPTURE_OPTIONS_SHA256",
    "frame_generation": "off"
  },
  "capture": {
    "completed": true,
    "collector_exit_code": 0,
    "lost_events": 0,
    "selection": "entire-csv-single-process-single-swapchain",
    "expected_cpu_start_span_ms": 90000,
    "span_tolerance_ms": 500
  },
  "target": {
    "application": "TS4_x64.exe",
    "pid": 12345,
    "swapchain": "0x1234",
    "present_runtime": "DXGI",
    "process_created": "EXACT_PROCESS_START_IDENTITY_FROM_CAPTURE_CONTROLLER"
  },
  "csv": {
    "path": "baseline.csv",
    "sha256": "REPLACE_WITH_FINAL_RAW_CSV_SHA256",
    "bytes": 123456,
    "rows": 5400
  }
}
```

Requirements and limits:

- CSV hash, byte length and data-row count must match the finalized artifact exactly. A final newline is required. Maximum input is 64 MiB/1,000,000 rows; manifest limit is 1 MiB.
- Require explicit finalized success and zero lost ETW events, backed by retained collector diagnostics. A sidecar claim is not independent proof of event completeness or binary provenance.
- One process/application/runtime/swapchain must match every row. No automatic process selection, dropped-row removal, warmup trimming, best-window selection, or outlier removal occurs. Prepare a controlled capture window; do not edit raw evidence to make it pass.
- Preserve actual process creation identity in the manifest. The CSV lacks that identity, so offline analysis can retain it but cannot independently validate PID reuse.
- All selected intervals must be finite and positive; selected CPU timestamps must be finite, nonnegative and strictly increasing. Missing/NA/zero intervals, duplicate headers, partial rows and unexpected identities are rejected. NA in an unrelated unanalysed metric does not invalidate a valid selected interval.
- The measured CPU-start span must fit the preregistered expected span and tolerance. Tolerance is capped at 1% and 1000 ms; span is bounded to 24 hours. Choose this protocol before seeing results, accounting for capture boundary frames.
- Context must contain exactly the documented fields. HAGS is explicitly on/off; supported renderer/runtime pairs are DX11/DXGI and DX9/D3D9. This does not authorize an accelerator launch for an unsupported game build. Frame generation is currently unsupported.
- Compare distinct run IDs, conditions and raw hashes only. Collector identity, metric/time units, full scenario/environment context, evidence kind and span protocol must match exactly. PID, process start and swapchain address may legitimately differ between separate runs.
- Synthetic fixtures are labeled `synthetic`; they cannot be compared with `external-game-capture` evidence. Neither label automatically establishes a speedup.

## Statistics and interpretation

The report retains both original manifests, manifest/CSV hashes and input paths. It reports sample count, interval sum, mean, median, p95, p99 and maximum in milliseconds. Percentiles use linear interpolation (Hyndman–Fan type 7); small samples are descriptive, not statistically convincing.

`aggregate_present_rate_fps = 1000 × interval_count / sum(interval_ms)`. This is an interval-weighted Present-call rate. It is not the arithmetic mean of `1000 / each_interval`, not displayed FPS, and not a “1% low FPS” claim. The tool never converts p99 frame time into a differently defined FPS percentile. Lower interval percentiles and higher aggregate rate indicate different aspects of this one measured sequence.

Percentage change is `(candidate - reference) / reference × 100`. Negative frame-time change is directionally better; positive aggregate rate change is directionally better. Each result states the direction. A single pair cannot establish significance, a universal improvement, or causation. The report always keeps `real_game_speedup_verified: false`.

For overall Sims performance, separately evaluate representative disposable-save scenarios: live-mode camera movement, populated-lot simulation at fixed game speed, build/buy catalog traversal, and CAS interactions. Prespecify the exact content, camera/actions, warmup/capture window and settings, repeat matched baseline/accelerated runs in rotated order, and retain all failures. This is an evaluation plan, not a claim that the current accelerator improves those workloads. Present-call pacing does not measure simulation tick progress; gameplay responsiveness, save/load correctness and simulation-rate evidence need separate verified endpoints. Preserve the original Mods/Saves/Tray/installation and use the isolation requirements in `UNATTENDED_BENCHMARK.md` before any real-game experiment.
