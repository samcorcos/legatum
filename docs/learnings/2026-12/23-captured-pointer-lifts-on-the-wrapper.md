# 2026-12-23: On the Rust map a finger lifts on the wrapper, not the canvas

On the Rust map (`?rustmap=1`) the phone's promotion cards stayed up over the battle forecast (issue 2768). The tray
waited for a `pointerdown` and then a `pointerup` on `canvas.map-canvas`. `RustMap.tsx` calls `setPointerCapture` on its
wrapper, so every later event of that press is sent to the wrapper and never reaches the canvas inside it.

Listen on `[data-game-map]`: it is the canvas on the ordinary map and the wrapper on the Rust map. The wrapper also holds
the compass, minimap, lens buttons and touch cards, so check where the press started (`e.target` at `pointerdown`), not
where it was lifted. A test that sends both events to the canvas passes either way; send the lift to the wrapper.
