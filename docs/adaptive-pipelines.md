# Adaptive pipeline startup (personal build 2)

The supported title creates roughly 84,000 pipeline permutations before the world is fully loaded; historical records can exceed 100,000. The legacy scheduler replays all of those records and blocks both the menu and the render-phase creation boundary. Even its existing cached-graphics skip still derives the host description before checking the blob. Adaptive mode eliminates that entire speculative path, not merely the progress overlay.

## Default path

- Do not replay the full creation catalogue or add unused live recipes to the compilation queue.
- Use the existing shared Pending object for every title pipeline and quad variant.
- Learn first actual draw/dispatch requests, store up to 8192 ordered unique recipe keys beside the existing blob cache, and select up to 512 for the next launch.
- As matching live recipes arrive, queue those selected PSOs for workers and keep them alive; ordinary graphics, mesh, compute and quad variants all follow this rule.
- The first actual use of any other recipe still calls ready(), uses the existing priority queue and validated host blob cache, and retains the actual PSO. Missing/damaged/rejected blobs are compiled by the original path. No new cache identity or format for shader code or blobs.
- No global speculative menu or render-phase barrier in adaptive mode. The verified watchdog and normal first-use wait path are preserved. No new draw/dispatch skipping behavior.
- Profile writes reuse the periodic cache-save worker and shutdown save. No full creation catalogue serialization in adaptive mode; existing catalogue files and cached blobs are kept.

The first adaptive launch has no local first-use profile, so it uses up to 512 keys from the repository's existing measured early-use list for the exact supported executable (1970 keys common to two cold runs). That seed is not recorded as the user's own history. Subsequent launches prewarm earlier actual local use; without either a seed or a profile, launch is demand-only. Other scenarios can still have first-use stalls, especially for missing blobs. Prediction count is bounded, not a byte-size VRAM/RAM budget.

## Controls

LARP_PIPELINE_PRELOAD=all restores the old full preload including startup barriers. Unknown watchdog builds also use full mode to preserve the old safety behavior. LARP_PIPELINE_PRELOAD_LIMIT=0 uses pure demand; default 512, maximum 2048.

## Validation

Compare menu and world-entry time for two successive adaptive runs with unchanged settings and cache folder. Log the adaptive policy, previous_used, selected, predicted, predicted_ready, first_use_not_ready, loaded_with_blob, made_without and pipeline wait episodes. Compare in-game frametimes, visuals and memory. Compile/test on the Windows target before release; the unit tests cover profile merge and bounds, not actual D3D12 behavior.
