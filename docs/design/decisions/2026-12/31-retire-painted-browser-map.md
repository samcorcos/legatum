# Retire the experimental Rust 2D browser map (2026-12-31)

Remove the worker behind `?rustmap=1` and its WebGL2 option. Keep the TypeScript Canvas map. It hosts 3D, draws the desktop app's map and stays playable when WebGPU fails. The [December 27](27-2d-map-stays-as-the-strategy-view.md) and [December 28](28-3d-is-the-default-map.md) decisions protect the 2D view. They leave the implementation open.

The experiment was meant to share a renderer with a native client. That client is gone. The site never built the experimental package, yet changes to orders, scoring and the camera required work in both maps. WebGL2 was checked previously. We have no timing comparison. Even faster frames would leave missing route warnings, combat playback, lens layout, input and fallback work.

This replaces step 3 of the [native client plan](20-native-client-plan.md) and the line in the [mobile removal decision](29-mobile-removed.md) continuing the Rust browser map. The 3D board, native rendering tools and picture tests stay. See #2375, #3167 and #4734.

If players report slow 2D play, profile Canvas first. To repeat the experiment, branch from `7829a883a9506a71e2ffc11e251c54894c2c9347` and follow the painted map section of that revision's `plans/map-surface.md`.
