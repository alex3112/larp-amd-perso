# CLI Commands & Environment Variables Reference

---

## 1. CLI Subcommands (`larp.exe`)

| Command | Description |
|---|---|
| `larp.exe run "<game_exe>" --execute [--console series-x\|series-s] [--stream-budget <MB>]` | Runs the title (normally invoked via `series-s.cmd` / `series-x.cmd`). |
| `larp.exe nv-profile` | Shows the current NVIDIA driver shader heap (`0x001ABC0F`) setting for `larp.exe` (no Admin needed). |
| `larp.exe nv-profile --mb 2048` *(or `1024`)* | Creates/updates the `"Larp (shader heap)"` NVIDIA driver profile (run from **Administrator** PowerShell/CMD). |
| `larp.exe nv-profile --remove` | Removes the `"Larp (shader heap)"` NVIDIA profile (requires Administrator). |
| `larp.exe zip-logs` | Bundles `logs/*.log`, `options.ini`, `controls.ini`, `crashes.log`, and `settings.ini` into `Larp\logs\larp-logs-<timestamp>.zip` with your Windows username stripped out. |
| `larp.exe config` | Displays active `LARP_GAME_DIR`, `LARP_CACHE_DIR`, and `LARP_DATA_DIR` paths. |

---

## 2. Environment Variables (`LARP_*`)

Set these in `Larp\bin\launch.ps1` (or in your shell before running `larp.exe run`):

### Input, Mouse & DualSense
| Variable | Values | Default | Description |
|---|---|---|---|
| `LARP_CONTROLS` | `auto`, `mnk`, `pad` | `auto` | `mnk` forces PC Mouse & Keyboard mode; `pad` disables Raw Input mouse capture; `auto` uses KB+M until a gamepad is used. |
| `LARP_MOUSE_SENS` | float (e.g. `1.0`, `1.5`) | `1.0` | Mouse look sensitivity multiplier (can also be set in `controls.ini`). |
| `LARP_MOUSE_INVERT_Y` | `0`, `1` | `0` | Inverts vertical mouse look when `1`. |
| `LARP_WHEEL_SCROLL_INVERT` | `0`, `1` | `0` | Inverts scroll-wheel weapon/radio cycling direction. |
| `LARP_VEHICLE_AUTO_CENTER` | `0`, `1` | `1` | Set `0` to disable camera auto-center nudge behavior. |
| `LARP_PROMPTS` | `auto`, `playstation`, `keys`, `xbox` | `auto` | In-game button icon style (`auto` = PlayStation symbols if DualSense/DS4 connected; `keys` = PC keyboard key caps). |
| `LARP_DS_TRIGGERS` | `0`, `1` | `0` (`1` in `launch.ps1`) | Enables DualSense adaptive triggers over USB & Bluetooth. |
| `LARP_DS_TRIGGER_RUMBLE` | `0`, `1` | `0` | Mirrors controller rumble onto DualSense triggers. |
| `LARP_DS_LIGHTBAR` | `RRGGBB` hex or `off` | blue | Custom DualSense LED lightbar color (e.g. `FF0080`) or `off`. |

### Display, HDR, Upscaling & Frame Generation
| Variable | Values | Default | Description |
|---|---|---|---|
| `LARP_DISPLAY_MODE` | `windowed`, `borderless`, `fullscreen` | `windowed` | Automatically enters Borderless or Exclusive Fullscreen at startup. |
| `LARP_DISPLAY_REFRESH` | `<Hz>` (`24..500`) | desktop | Target refresh rate when `LARP_DISPLAY_MODE=fullscreen`. |
| `LARP_DARK_TITLE` | `auto`, `1`, `0` | `auto` | Applies Windows 10/11 dark title bar (`auto` follows system theme). |
| `LARP_EXPOSURE` | `-2.0` .. `+2.0` | `0.0` | Live brightness offset in EV (also adjustable live in the `F10` menu). |
| `LARP_HDR` | `0`, `1` | `0` | Enables native HDR10 (`DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020`) when Windows HDR is on. |
| `LARP_HDR_MAX_NITS` | `200..10000` | EDID | Overrides display peak luminance reported to the title in HDR10 mode. |
| `LARP_HDR_PAPER_WHITE` | `80..500` | `150` | SDR HUD / UI brightness in nits when `LARP_HDR=1`. |
| `LARP_MFG_UNLOCKER` | `0`, `1` | `0` | Loads `winmm.dll` from `mfg\` before D3D12/NGX init to unlock DLSS Frame Gen on RTX 30-series GPUs. |
| `LARP_MFG_UNLOCKER_DLL` | `<path>` | unset | Explicit path to MFGUnlocker `winmm.dll`. |
| `LARP_CVV` | `0`, `1`, `off`, `on` | `0` (`off`) | Opt-in NVIDIA NVAPI CPU-Visible VRAM (CVV) for NVIDIA GPUs with Resizable BAR / expanded BAR1 (> 256 MiB) when D3D12 `GPU_UPLOAD` is unavailable (e.g. RTX 20 Turing or Windows 10 / pre-24H2 RTX 30/40/50; also toggleable in `F10` -> `nvapi_cvv`, applies on next start). |
| `LARP_FG_HUDLESS` | `0`, `off`, `false`, `no` to disable | on | Frame generation excludes the title's interface (DLSS-G `HUDLess` / FSR `HUDLessColor`) by capturing the frame before the UI composite. Set to `0` only if that capture misbehaves; frame generation then works as before it existed. |
| `LARP_MOUSE_CAMERA` | `direct`, `1`, `native` | unset (right stick) | Opt-in direct 1:1 mouse camera (no stick deadzone/smoothing) ported from Darner; `LARP_MOUSE_CAMERA_SENS` sets radians per mouse count (default `0.0015`). |
| `LARP_MAP_MOUSE` | `0` to disable | on (mouse & keyboard) | Mouse on the world map: click = waypoint, drag = pan, wheel = zoom, right click = back. |
| `LARP_FIRST_PERSON` | `0`, `1` | `0` | The title's own first-person view (also the `F10` `first_person` row and `F7` in game). Game build 1.0.2.1 only. |

### Mods, AMD Workarounds, Performance & Diagnostics
| Variable | Values | Default | Description |
|---|---|---|---|
| `LARP_NO_MODS` | `0`, `1` | `0` | Skips loading `.dll`/`.asi` files from `mods\` when `1`. |
| `LARP_HOST_NAME` | `<file name>` (e.g. `host.exe`) | unset | From the start of `run --execute` until the mods are loaded (a `winmm.dll` proxy beside `larp.exe`, MFG Unlocker, `mods\`; a library loaded early, such as NVIDIA's, can pull the proxy in on its own), the process' main module goes by this file name, in the same folder, for mods that only start in a host program they know (`GetModuleFileNameW(NULL)` in their `DllMain`). Put back right after, so larp's own path is unchanged. `winmm.dll` is delay-loaded, so a proxy beside `larp.exe` is loaded by full path at that point instead of at process start; the log and the run summary name the `winmm.dll` in use. |
| `LARP_TRAINER` | `0`, `1` | `0` | Maps Z-ROX shared controller-hold page at `0x5A52_4F58_0000`. |
| `LARP_AMD_GLASS_PREPASS` | `0`, `1` | `0` | Keeps breakable-glass shader `cad3ecfdcdcf2a7d` on AMD GPUs when `1` (skipped by default on AMD to prevent `amdxc64` crash). |
| `LARP_LEAVE_OUT` | `<hash1>,<hash2>` | unset | Comma-separated 16-hex-char shader hashes whose pipelines should be skipped. |
| `LARP_PIPELINE_PRELOAD` | `all`, `adaptive` | `all` | Full catalogue preloading with menu/loading barriers by default. `adaptive` explicitly enables experimental demand-driven startup using first-use history only on verified watchdog builds. Unset, invalid values and unknown watchdog builds use full mode. |
| `LARP_PIPELINE_PRELOAD_LIMIT` | `0..2048` | `512` | Maximum previous-use PSOs selected for adaptive preloading. Zero means pure demand. Actual use always follows the normal cache and synchronization paths. |
| `LARP_PRELOAD_THREADS` | `low`, `medium`, `high`, `max`, `<1..32>` | `high` (75%) | Worker thread count for background shader/pipeline compilation. |
| `LARP_PIPELINE_WAIT_MS` | `<ms>` (e.g. `8`) | `0` (off) | Opt-in per-frame wait budget (ms) for non-lasting graphics pipelines to eliminate shader-compilation hitches while driving. |
| `LARP_LANGUAGE` | `auto`, `en`, `de`, `fr`, `es`, `pl`, `pt-BR`, `tr`, `zh-CN`, `zh-TW` | `auto` (OS UI) | UI/overlay/CLI language (also switchable live in the `F10` menu or via `--lang`). |
| `LARP_SOUND_THREADS` | `0`, `1` | `1` | Registers the XMA decoder and threads that process/mix audio with Windows Pro Audio (MMCSS). Uses MMCSS task-relative priority, with ordinary priority on failure. `0` disables all registrations. A valid explicit `LARP_XMA_PRIORITY` bypasses MMCSS for the XMA decoder. |
| `LARP_SOUND_PACERS` | `auto`, `0`, `1` | `auto` | Pacing-thread registration: `auto` requires an audio-related Windows thread name plus the 1–2 ms / low-CPU test; `0` disables pacing guesses; `1` explicitly enables the broader PR #654 heuristic for unnamed threads. At most three successful guessed registrations; slots return on failure/exit. `Sleep(0)` and failed CPU measurements never qualify. `LARP_SOUND_THREADS=0` overrides this. |
| `LARP_DSTORAGE_WORKERS` | `<1..64>` | logical cores | Worker thread count for DirectStorage decompression. |
| `LARP_DSTORAGE_STAGING_MB` | `<16..512>` | `32` | DirectStorage staging buffer size in MiB for fast NVMe drives. |
| `LARP_NO_ADVISOR` | `0`, `1` | `0` | Silences startup NVIDIA shader heap and XMP/EXPO RAM speed warnings. |
| `LARP_D3D12_DEBUG` | `0`, `1` | `0` | Enables the Windows D3D12 debug layer (requires Graphics Tools optional feature). |

## Personal build 4 resource preparation

| Variable | Values | Default | Effect |
|---|---|---|---|
| `LARP_VERIFY_RESOURCE_EVENTS` | `0`, `1` | `0` | Re-enable expensive diagnostic descriptor sweeps, repeat/carry/resolve/target comparisons, region-level retained-buffer/write accounting, constant snapshots, texture event detail and hash verification, object/ring hashes, placed-texture filler tracking and detailed barrier/layout auditing. Performance counters, resource invalidation, dependency planning and stale-object destruction reporting remain enabled. |
| `LARP_COPY_PLAN` | `0`, `1` | `1` | Consolidate overlapping immutable upload snapshots and merge contiguous copy commands. `0` restores the previous ordered copy-run scheduler (adjacent commands may still merge). |
| `LARP_NATIVE_BARRIERS` | `0`, `1` | `1` | Resource-scoped shader barriers only for complete standalone groups on exact canonical GPU-only WC allocations. `0` retains global barriers. |

## Personal build 6 GPU hitches and retirement

| Variable | Values | Default | Effect |
|---|---|---|---|
| `LARP_ASYNC_SWEEP` | `0`, `1` | `1` | Run periodic maintenance without forcing every GPU flight to land. `0` restores the old five-second settle. |
| `LARP_OPT_RELEASE_HELD` | `0`, `1` | `1` | Reap release-only idle shadows off the submitting/landing thread after their retirement fence. The queue is bounded to 64 jobs and 64 MiB of estimated retained shadow bytes; saturation falls back to inline release. `0` disables the worker. |
| `LARP_RT_TARGETED_BARRIERS` | `0`, `1` | `1` | Use resource-scoped RT copy and instance-batch UAV barriers where dependencies are known. Keep the first instance decode's global dependency and all unproven build barriers. `0` restores the original global barriers. |

## Personal build 7 VRAM fragmentation and maintenance

| Variable | Values | Default | Effect |
|---|---|---|---|
| `LARP_TEXHEAP_SIZE_CLASSES` | `0`, `1` | `1` | Five size/type pools (16/32/64 MiB), best-fit placement, dedicated non-target allocations above 16 MiB. `0` restores the three original 64 MiB pools. Existing MSAA alignment and conservative 64 MiB budget-growth check are preserved. |
| `LARP_ADAPTIVE_VRAM_PLACEMENT` | `0`, `1` | `1` | At DXGI budgets >= 10 GiB, increase copy-placement allowance only when free physical RAM falls below 4 GiB; below 2 GiB use at most target minus streaming reserve. Normal or unknown RAM keeps the original 80% allowance. `0` always uses the original cap. |
| `LARP_DESCRIPTOR_SWEEP_SLICES` | `0`, `1` | `1` | Sweep one quarter of staged pages and shared shards per eligible frame, preserving entry/index lock order and live-list serial retirement. `0` restores the full scan every four frames. |
| `LARP_VRAM_SHADOW_EVICTION` | `0`, `1` | `1` | Under VRAM pressure, shorten idle VRAM-backed shadow expiry to 2 seconds, keeping the existing four-frame minimum, ownership/refcount checks and fence-safe reaper. `0` keeps RAM-only policy. |

## Personal build 8 CPU recording and submission

| Variable | Values | Default | Effect |
|---|---|---|---|
| `LARP_FAST_HEAP_TABLES` | `0`, `1` | `1` | Early cache of list identity and bound descriptor heaps for stride/shift tables. |
| `LARP_OPT_COPY_BATCH` | `0`, `1` | `1` | Batch disjoint object and fed-heap uploads, coalesce copies and use enhanced COPY_DEST barriers for ordered fallback runs. Geometry uploads retain their earlier position before texture events. The build 4 byte-exact copy planner is independently controlled by LARP_COPY_PLAN. |
| `LARP_OPT_VIEW_MIRROR` | `0`, `1` | `1` | Avoid redundant null descriptors, stride writes and non-buffer membership locks; per-slot striping remains active. |
| `LARP_OPT_LIST_REUSE` | `0`, `1` | `1` | Batch list/state recycling and skip redundant reset/owned-texture work. |

The existing `LARP_OPT_RELEASE_HELD` also controls speculative queue drain handoff and release-only standalone upload reaping after fence completion. Full upload resource widths share the existing 64 MiB worker budget; destination shadows used by uploads and geometry pieces stay on normal retirement. WriteWatch shared reads, geometry idle hints, clustered copy planning, and bounded scratch reuse are structural changes, not separate feature flags.

## Personal build 9 placed-view canonicalization

All placed SRV, UAV and mip-handle writers use the same canonical constructor before compact or whole-view interning. Only known resource and view padding is cleared. The address, console extension words, live union fields and unknown union payloads are preserved. Normalization is always active; the upstream raw-padding A/B switch is intentionally not exposed. The existing diagnostic-only PLACED_RAW guard remains unchanged.

## Personal build 11 native presentation

| Variable | Values | Default | Effect |
|---|---|---|---|
| `LARP_NATIVE_PRESENT` | `0`, `1` | `1` | Report the primary monitor's physical size at startup and fit the presented canvas to the window's monitor, preserving aspect ratio. Set to 0 and restart for the old fixed 4K mode and uncapped swap chain. |
| `LARP_DISPLAY_SIZE` | `WxH` (e.g. `1920x1080`) | auto | With native presentation enabled, override both the reported display size and the maximum output dimensions. Invalid or zero sizes are ignored. |

The window monitor is rechecked at most twice a second unless an override is set. Swap-chain resizing uses the existing fence, frame-generation and HDR resize path. The title's reported startup mode stays stable until restart; its internal render size, UI textures, frame-rate contract and shader cache settings are independent. The existing aspect-preserving viewport (and opt-in LARP_STRETCH behavior) remains in use.

## Personal build 12 RDNA 2 pixel shader discard exits

| Variable | Values | Default | Effect |
|---|---|---|---|
| `LARP_DEFER_DISCARDS` | `0`, `1` | on for detected RDNA 2, off otherwise | Unify eligible pixel shader discard exits to avoid the Windows AMD DXIL compiler's multi-return WQM miscompilation. Set 0 and restart to disable, or 1 to test on other hosts. |

The pass is restricted to pixel shaders and leaves unsafe return blocks untouched, including unknown calls or memory accesses after an active discard. Existing heap-first-lane, live-quad and BVH fence settings are unchanged. The translator and resolved switch participate in shader cache identity; existing shader translations must be rebuilt. This workaround is not intended to fix unrelated compute-shader page faults.

Build 16 retains the bindless heap's pure GPU-owned buffer read set in immutable, 32-shard snapshots. Descriptor writes, releases and mapping events update only affected spans; lists hold their original snapshot through retirement, and queue hazard planning includes all grouped owners. CPU-uploaded objects and mirrored ranges retain their original individual lock/refresh paths. Deep diagnostic re-resolution remains available with `LARP_VERIFY_RESOURCE_EVENTS=1`.

Ordinary diagnostic draw tracing now retains a bounded compact frame context (256 entries), while the first startup draws and explicitly listed capture frames still record full resource descriptions. Diagnostic descriptions never read a GPU-owned constant from stale title RAM. `LARP_VERIFY_RESOURCE_EVENTS=1` restores deep descriptions for the retained entries as well.

Build 17: exact unchanged transient descriptor refills retain the existing immutable table and owed bits within the same list and live epochs (deep verification uses the ordinary path). The fed graphics heap packs byte-addressed upload snapshots and folds touching source/destination spans before submission, keeping arena retirement counts. The copy planner skips redundant sorting and repeated identical spans. Only title lists proved state-only since reset omit GPU execution, retaining submission and fence semantics; GPU timing/profiling keeps all lists. Native buffer barriers admit complete all-buffer calls only for exact validated owners; adjacent identical global barriers in one call are folded. Existing counters plus `resource plan: recording work eliminated per frame` quantify the changes.

### Build 18: submission overlap and immutable heap journal

| Variable | Values | Default | Effect |
| --- | --- | --- | --- |
| `LARP_HEAP_SNAPSHOT_PACK` | `0`, `1` | `1` | Capture small heap writes (up to 16 KiB) in a bounded 4 MiB immutable CPU journal, then pack exact last-writer spans in destination order. Large writes, full initialization, over-budget events and heap-model checks use original direct staging. |
| `LARP_EARLY_HEAP_SEND` | `0`, `1` | `1` | Send a captured heap/geometry wave during submission preparation, retaining a final drain and all GPU copy fences. Deep resource verification retains the original late-only order. |
| `LARP_SUBRENDER_POLICY` | `auto`, `native`, `extended` | `auto` | Up to 12 logical CPUs preserve the original five recorders and native async-compute configuration; larger hosts retain extended recording. Explicit `LARP_SUBRENDER_WORKERS=5..8` overrides the policy. More than five recorders still requires async compute off because of the engine's context limit. |

New metrics: `resource plan: heap upload waves per frame`. Legacy UAV barriers use resource-scoped native owners only where the existing exact-owner proof applies. Empty submission groups keep fence signals without an empty ExecuteCommandLists. The writable fed heap and its aliased typed views retain their device-local backing; GPU_UPLOAD support alone is not proof that the whole heap can be CPU-mapped without breaking its shader and alias contracts.
