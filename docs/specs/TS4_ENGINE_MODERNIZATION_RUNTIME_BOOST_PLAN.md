# TS4 ENGINE MODERNIZATION RUNTIME BOOST PLAN

## Objective

Add a runtime engine modernization layer to the existing package accelerator.

Scope: Windows, DX11, FPB / Memory Boost path, injected native DLL, no DX9 path.

This document targets whole-game responsiveness after package loading is fixed: boot CPU usage, thread scheduling, page faults, frame pacing, render-present overhead, shader/cache warmup, and safe resource-manager acceleration.

## Highest-confidence answer

The strongest full accelerator is two layers:

1. Package acceleration layer
   - Real mods stay separate.
   - TS4 sees a tiny stable set of accelerator package stubs.
   - In-process DBPF virtualization removes file-count, scan, and random index-read overhead.

2. Engine modernization layer
   - Force FPB / DX11 process path.
   - Inject before first engine initialization.
   - Apply process, thread, memory, file, and DXGI present-path upgrades.
   - Avoid generic renderer translation unless the native DX11 path proves worse on a specific system.

Do not replace the package plan. Stack this on top of it.

## Non-negotiable design rules

1. Do not patch random engine code first.
2. Do not rewrite gameplay simulation semantics.
3. Do not force all threads to realtime priority.
4. Do not convert TS4 to D3D12 as the default path.
5. Do not make DXVK the default path.
6. Do not rely on one global tweak.
7. Every forced engine boost must be feature-flagged and reversible.

## Build order

Build in this order.

```text
01 launcher_fpboost
02 injected_runtime_dll
03 process_power_boost
04 thread_scheduler_boost
05 package_io_fastpath
06 mapped_hot_asset_prefetch
07 dx11_present_tightener
08 shader_and_render_cache_prewarm
09 memory_residency_manager
10 simulation_tick_guard
11 optional_dxvk_profile
12 optional_d3d11on12_profile
13 resource_manager_hook_research
```

## 01 launcher_fpboost

Always prefer the FPB executable when present.

Target order:

```text
TS4_x64_fpb.exe
TS4_x64.exe
```

Launcher actions:

1. Resolve TS4 Bin folder.
2. Prefer `TS4_x64_fpb.exe`.
3. Start suspended.
4. Inject accelerator DLL before the main thread runs.
5. Apply process boost configuration.
6. Resume main thread.

Reason: EA's current Windows performance direction is DX11 plus Memory Boost / FPB. The accelerator should ride the officially faster path instead of fighting it.

Sources:

- https://forums.ea.com/blog/the-sims-game-info-hub-en/memory-boost---step-by-step-guide/12559448
- https://forums.ea.com/discussions/the-sims-4-technical-issues-pc-en/directx-11-dx11-for-the-sims-4---a-step-by-step-guide/11811172

## 02 injected_runtime_dll

Inject before TS4 initializes filesystem, Python, DBPF, or DX11.

Preferred injection method:

```text
CreateProcessW(..., CREATE_SUSPENDED)
VirtualAllocEx
WriteProcessMemory
CreateRemoteThread -> LoadLibraryW
WaitForSingleObject
ResumeThread
```

Alternative loader:

```text
Reloaded-II style launcher integration
```

DLL initialization must be minimal:

1. Start a control thread.
2. Install hooks.
3. Open shared memory command channel.
4. Return from `DllMain` quickly.

Hook libraries:

```text
MinHook first
Detours second
PolyHook 2 fallback
```

## 03 process_power_boost

Apply a startup boost window, then switch to gameplay profile.

Startup profile:

```text
SetPriorityClass(process, HIGH_PRIORITY_CLASS)
timeBeginPeriod(1)
SetProcessInformation(ProcessPowerThrottling, disable execution speed throttling)
SetProcessInformation(ProcessPowerThrottling, disable ignore-timer-resolution behavior when supported)
```

Gameplay profile:

```text
SetPriorityClass(process, ABOVE_NORMAL_PRIORITY_CLASS)
Keep process power throttling disabled
Keep timer resolution only if frame pacing benefits
```

Hard rule:

```text
Never use REALTIME_PRIORITY_CLASS.
```

Reason: Microsoft explicitly recommends temporary priority raising for time-critical work rather than leaving everything elevated forever.

Sources:

- https://learn.microsoft.com/en-us/windows/win32/procthread/scheduling-priorities
- https://learn.microsoft.com/en-us/windows/win32/api/timeapi/nf-timeapi-timebeginperiod
- https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/ns-processthreadsapi-process_power_throttling_state

## 04 thread_scheduler_boost

Classify TS4 threads and assign better scheduling.

Thread classes:

```text
MAIN_UI_THREAD
RENDER_THREAD
AUDIO_THREAD
SIMULATION_THREAD
PACKAGE_IO_WORKER
ACCELERATOR_IO_WORKER
UNKNOWN_THREAD
```

Hook these creation and naming surfaces:

```text
CreateThread
_beginthreadex
SetThreadDescription
RaiseException thread-name pattern if present
```

Apply rules:

```text
RENDER_THREAD -> MMCSS Games profile, THREAD_PRIORITY_ABOVE_NORMAL or HIGHEST
AUDIO_THREAD -> MMCSS Audio profile, never starve
SIMULATION_THREAD -> ABOVE_NORMAL, stable CPU set
PACKAGE_IO_WORKER -> ABOVE_NORMAL during load only
ACCELERATOR_IO_WORKER -> BELOW_NORMAL after boot, ABOVE_NORMAL during boot
UNKNOWN_THREAD -> leave alone until classified
```

Use CPU Sets instead of hard affinity when possible.

CPU policy:

1. Query CPU topology with `GetSystemCpuSetInformation`.
2. Prefer performant cores for render and simulation threads on hybrid CPUs.
3. Keep accelerator background work away from render and simulation cores during live gameplay.
4. Do not pin everything to all cores.

Sources:

- https://learn.microsoft.com/en-us/windows/win32/procthread/multimedia-class-scheduler-service
- https://learn.microsoft.com/en-us/windows/win32/procthread/cpu-sets
- https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-setthreadselectedcpusets

## 05 package_io_fastpath

Keep this as the primary heavy-load acceleration layer.

Actions:

1. Replace thousands of visible real packages with a tiny stable accelerator package list.
2. Hook `CreateFileW` for accelerator stubs.
3. Hook `ReadFile`, `SetFilePointerEx`, `CreateFileMappingW`, `MapViewOfFile` for those handles only.
4. Serve DBPF headers and indexes from memory.
5. Serve payloads from original offsets or chunk cache.
6. Update reserved hot shards when new package files appear.

This is still the highest probability large gain. Engine boost work cannot compensate for huge file-count overhead as strongly as hiding that overhead from the engine.

## 06 mapped_hot_asset_prefetch

Use memory mapping and prefetch to turn random startup reads into large early reads.

Actions:

1. Memory-map virtual DBPF shard backing files.
2. Build hot-range table:
   - DBPF headers
   - DBPF indexes
   - top startup resources
   - shader files
   - config files
   - cache files
3. Call `PrefetchVirtualMemory` on hot ranges before TS4 requests them.
4. Use a bounded worker queue for read-ahead.
5. Use `FILE_FLAG_SEQUENTIAL_SCAN` for large sequential shadow reads.
6. Use `FILE_FLAG_RANDOM_ACCESS` for source packages when serving sparse payloads.

Source:

- https://learn.microsoft.com/en-us/windows/win32/api/memoryapi/nf-memoryapi-prefetchvirtualmemory

## 07 dx11_present_tightener

Purpose: improve smoothness and reduce CPU/GPU queue waste.

Hook:

```text
D3D11CreateDevice
D3D11CreateDeviceAndSwapChain
CreateDXGIFactory1 / CreateDXGIFactory2
IDXGIFactory::CreateSwapChain
IDXGISwapChain::Present
IDXGISwapChain::ResizeBuffers
```

Actions:

1. Query `IDXGIDevice1`.
2. Call `SetMaximumFrameLatency(1 or 2)`.
3. Add a frame pacing controller around `Present`.
4. Prefer stable frame cadence over maximum uncontrolled FPS.
5. Detect borderless / windowed mode.
6. If swap chain already uses flip model, leave it.
7. If swap chain uses older discard/sequential presentation, allow an experimental flip-model recreation path.

Aggressive experimental path:

```text
Intercept CreateSwapChain
Clone descriptor
Change swap effect to DXGI_SWAP_EFFECT_FLIP_DISCARD when compatible
Recreate with buffer count >= 2
Fallback instantly if creation fails
```

Risk:

```text
Medium. Swapchain recreation can break overlays, resizing, capture, and UI composition.
```

Keep as optional.

Sources:

- https://learn.microsoft.com/en-us/windows/win32/api/dxgi/nf-dxgi-idxgidevice1-setmaximumframelatency
- https://learn.microsoft.com/en-us/windows/win32/direct3ddxgi/for-best-performance--use-dxgi-flip-model

## 08 shader_and_render_cache_prewarm

TS4 Bin includes DX11 shader assets. Prewarm the filesystem and memory path before the renderer asks for them.

Actions:

1. Discover shader directories under Bin.
2. Memory-map shader files.
3. Prefetch shader ranges.
4. Hook `CreateFileW` and `ReadFile` for shader paths.
5. If shader bytecode is repeatedly read, cache it in-process.
6. If D3D shader creation calls repeat identical bytecode, deduplicate by hash.

Hook candidates:

```text
ID3D11Device::CreateVertexShader
ID3D11Device::CreatePixelShader
ID3D11Device::CreateGeometryShader
ID3D11Device::CreateComputeShader
ID3D11Device::CreateInputLayout
```

Rule:

```text
Do not alter shader bytecode. Only cache and deduplicate repeated creation inputs.
```

## 09 memory_residency_manager

Goal: reduce avoidable page faults and memory churn.

Actions:

1. Raise TS4 working-set minimum during startup if enough RAM is available.
2. Avoid trimming TS4 working set while loading.
3. Keep accelerator caches memory-mapped, not copied into duplicate buffers.
4. Use `VirtualAlloc2` placeholders for large accelerator-owned virtual address arenas.
5. Use content-addressed chunks so identical resources are not cached multiple times.
6. Lower memory priority of accelerator background maintenance threads after boot.

Optional experiment:

```text
External manifest-based segment heap opt-in for TS4 process.
```

Risk:

```text
Medium. Segment heap can improve some allocation patterns and regress others. Ship as optional profile only.
```

Sources:

- https://learn.microsoft.com/en-us/windows/win32/api/memoryapi/nf-memoryapi-setprocessworkingsetsizeex
- https://learn.microsoft.com/en-us/windows/win32/api/memoryapi/nf-memoryapi-virtualalloc2
- https://learn.microsoft.com/en-us/uwp/schemas/appxpackage/uapmanifestschema/element-heap-heappolicy

## 10 simulation_tick_guard

Goal: reduce stutter from runaway background work without changing gameplay logic.

Hook only timing and wait surfaces first:

```text
Sleep
SleepEx
WaitForSingleObject
WaitForSingleObjectEx
WaitForMultipleObjects
MsgWaitForMultipleObjectsEx
QueryPerformanceCounter
```

Allowed actions:

1. Track long stalls.
2. Detect background tasks blocking the main thread.
3. Boost package/cache worker only during blocking load windows.
4. Prevent accelerator work from competing with live simulation.

Forbidden actions by default:

```text
Do not shorten engine sleeps.
Do not fake QueryPerformanceCounter.
Do not accelerate simulation time.
Do not patch animation/gameplay tick delta.
```

Research path:

```text
Find TS4's task scheduler queue.
Identify worker pool size.
Only increase worker count for resource loading queues, never gameplay simulation queues.
```

## 11 optional_dxvk_profile

DXVK is not default. It is an optional renderer-translation profile.

Use only when native DX11 path is poor on a specific GPU/driver combination.

Profile goal:

```text
D3D11 -> Vulkan translation to improve driver overhead or frame pacing on selected systems.
```

Limitations:

1. Can introduce shader compilation stutter.
2. Can break overlays/capture/mod injectors.
3. Can perform worse than native DX11.
4. Does not fix package loading.

Source:

- https://github.com/doitsujin/dxvk

## 12 optional_d3d11on12_profile

D3D11On12 is not default. It is an experiment.

Purpose:

```text
Run D3D11 interfaces over D3D12 infrastructure.
```

Use only if a specific user system benefits.

Reason:

Microsoft documents D3D11On12 as a mechanism for D3D11 interfaces to drive D3D12, but that does not automatically mean legacy D3D11 games become faster.

Source:

- https://learn.microsoft.com/en-us/windows/win32/direct3d12/direct3d-11-on-12

## 13 resource_manager_hook_research

This is the deepest engine-improvement path.

Goal:

```text
Make TS4 resource lookup faster and enable stronger package hot-stage activation.
```

Find these internal surfaces:

```text
TGI lookup
DBPF package index lookup
resource cache insert
resource cache invalidate
resource stream open
zlib inflate dispatch
Maxis internal compression dispatch
thumbnail/resource miss handling
```

Starting binary targets:

```text
TS4_x64_fpb.exe
Simulation_x64_fpb.dll
TS4_x64.exe
Simulation_x64.dll
```

Known local strings from uploaded Bin inspection:

```text
PackedFile recursive .package scan patterns
inflate 1.2.7
deflate 1.2.7
GFx_InflateWrapper
CreateFileW
ReadFile
FindFirstFileW
FindNextFileW
ReadDirectoryChangesW
```

Patch targets by priority:

1. Static zlib inflate callsites.
2. DBPF index search routine.
3. Resource cache miss path.
4. Package list iteration path.
5. Resource-manager invalidation path.

Safe interpose pattern:

```text
Original callsite -> trampoline -> accelerator dispatcher -> fast path -> original fallback
```

Never remove fallback.

## Engine modernization methods ranked by likely payoff

### Tier S

1. FPB / DX11 forced launch.
2. Package stub virtualization.
3. Package index and payload prefetch.
4. Runtime zlib fast path for confirmed TS4 package inflates.
5. Thread scheduler boost during startup load windows.

### Tier A

1. DXGI maximum frame latency control.
2. Present pacing controller.
3. Shader file prewarm.
4. Working-set startup residency boost.
5. CPU Sets for render/simulation isolation on hybrid CPUs.

### Tier B

1. Flip-model swapchain recreation.
2. Segment heap opt-in profile.
3. D3D11 shader-object deduplication.
4. Resource-manager cache hook.
5. DXVK per-system renderer profile.

### Tier C

1. D3D11On12 profile.
2. DirectStorage-style asset pipeline simulation.
3. GPU decompression experiments.
4. Driver-level frame generation injection.
5. Global affinity hard pinning.

## DirectStorage position

Do not make DirectStorage the default implementation.

Reason:

TS4 is not authored around DirectStorage queues, GDeflate/Zstd asset conditioning, or D3D12 resource destination buffers. Microsoft DirectStorage is powerful, but it works best when the game's asset pipeline is built for it.

What to borrow:

```text
queue-based reads
large contiguous asset ranges
asset conditioning
fewer copies
async preload
```

What not to do first:

```text
try to bolt full DirectStorage GPU decompression onto DBPF resources
```

Sources:

- https://github.com/microsoft/DirectStorage
- https://learn.microsoft.com/en-us/gaming/gdk/docs/features/console/storage/directstorage/directstorage-overview

## Upscaling and frame generation position

Not a primary engine-speed method.

Use only as visual smoothness layer after engine and package improvements.

Reason:

TS4 does not expose native DLSS/FSR/XeSS integration surfaces. Tools such as OptiScaler are designed around games that already support modern upscalers or DX12 experimental frame generation paths. FSR 3 frame generation SDK targets DX12/Vulkan integrations.

Sources:

- https://github.com/OptiScaler/OptiScaler
- https://github.com/NVIDIA-RTX/Streamline
- https://gpuopen.com/fidelityfx-super-resolution-3/

## Special K position

Special K is useful as a reference and optional compatibility layer, not the core accelerator.

Use it to study:

```text
D3D11/DXGI injection patterns
frame pacing
latency control
swapchain diagnostics
overlay coexistence
```

Do not depend on it as the main TS4 package accelerator.

Source:

- https://github.com/SpecialKO/SpecialK

## Concrete implementation tasks

### Launcher

1. Add `--engine-boost`.
2. Add `--engine-boost-profile=boot|gameplay|max`.
3. Add `--renderer-profile=native-dx11|dxvk|d3d11on12`.
4. Add `--fpb-required`.
5. Add suspended launch and DLL injection.
6. Add rollback to clean launch.

### DLL

1. Install file hooks.
2. Install process/thread policy manager.
3. Install DXGI/D3D11 hooks.
4. Install memory prefetch manager.
5. Install resource-manager research probes behind a flag.
6. Expose named-pipe control interface.
7. Expose crash-safe feature disable file.

### Config

```toml
[engine]
prefer_fpb = true
force_dx11 = true
startup_priority = "high"
gameplay_priority = "above_normal"
disable_power_throttling = true
timer_resolution_ms = 1

[threads]
mmcss_render = true
mmcss_audio = true
cpu_sets = "auto"
boost_package_workers_during_load = true

[dx11]
max_frame_latency = 1
present_pacing = true
experimental_flip_model = false
shader_prewarm = true
shader_object_dedup = true

[memory]
startup_working_set_boost = true
prefetch_hot_ranges = true
virtualalloc2_arenas = true
segment_heap_profile = false

[renderer_profiles]
dxvk = false
d3d11on12 = false
```

## Failure-proof fallback rules

1. If TS4 crashes before main menu, disable the last enabled engine feature.
2. If D3D11 hook fails, keep package accelerator and disable render hooks.
3. If frame pacing causes input lag, set max frame latency to 2 or disable pacing.
4. If CPU Sets hurt performance, clear selected CPU sets.
5. If working-set boost fails, continue without it.
6. If zlib interposer mismatches output, fallback to original call immediately.
7. If any renderer profile fails, return to native DX11.

## Final ranking

Best whole-engine upgrade stack:

```text
1. FPB / DX11 launch path
2. Package stub virtualization
3. mapped package and shader prewarm
4. process power throttling disable
5. startup priority boost
6. thread classification and MMCSS
7. DXGI frame latency control
8. present pacing
9. working-set residency boost
10. zlib fast-path interposer
11. resource-manager lookup hook research
12. optional DXVK or D3D11On12 profile
```

This is the practical maximum without EA source code. It forces modern Windows scheduling, memory, I/O, and DXGI behavior around TS4 while preserving the package accelerator as the main severe loading-time win.
