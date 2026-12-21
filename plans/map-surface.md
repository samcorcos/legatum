# Desktop map surface test

Refs #2353. This test keeps 2D as the only public setting. The opt-in local build tests the same shared Rust renderer used by native clients. The Three.js study stays out of the game.

## Checks for the first integration

- Start a generated game and continue an existing late-game save in separate browser contexts. Visit without the test flag first. Verify the browser requests no optional renderer code or textures.
- With the internal test enabled, keep the existing map mounted through startup. Check panning, zoom, unit and city selection, a queued order, forecast, playback and a turn in both views. Compare picks and overlay targets at the same camera and viewport.
- Switch repeatedly, including during loading. Change seat and verify that old units, shadows and territory disappear before another frame. Check unseen and remembered tiles separately.
- Force import failure, unavailable WebGPU and device loss. The same game must keep responding in 2D. Check the built app under the hosted content security policy.
- Keep one map input. Review each new map feature for shared draw data and equivalent interaction. Art and timing checks on the playable map are required before exposure.
