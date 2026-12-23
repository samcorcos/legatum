# 2026-12-22: the Rust map's tile pickers are worked out on the page, its air and campaign marks in the worker

PR for issue 2616, the map drawn by Rust behind `?rustmap=1`.

- Which tiles a wonder's site, an improvement or a tile purchase offers, with prices and affordability, is the
  ordinary map's TypeScript (`tilePickers.ts`, `tilePurchasePreview`, which reads the turn's order errors). The iPhone
  picks those tiles in lists and has no shared Rust for their map marks, so the page computes the marks with the same functions
  (`placeSitesFor`, `placeOverlayFor`, `improveOverlayFor`, `queuedBuysFor`, split out of the hooks) and hands them to
  the worker in `Turn`; the worker only draws (`legatum_render::overlay::Pickers`). Porting them to Rust can wait until
  a native map picker needs them.
- The aircraft's rings, targets and order lines, and the campaign rings, do have Rust the iPhone uses, so the worker
  builds them from `legatum_client::air::air_overlay` and `campaigns::campaign_targets`. The web's air picker offers
  targets at Peace (the tap asks about War) and rebase cities; the iPhone's aim offers only what it can strike, so the
  iPhone keeps its own `air_marks` and shares only the order lines and campaign targets.
- A tap goes to `pickerClick` before the tile cycle in `selectAt`, as `MapCanvas.clickHex` does. A tap with a city
  or an aircraft in hand reaches it through the worker's `Select` answer (no unit in hand), so no new tap path was
  needed. `selection` of kind `air` now goes to the worker as `Picked::Air` (its selection mark is on its base).
- Zustand: a selector that returns a fresh array (`[s.improve, s.place, s.air]`) re-renders forever; take each field
  with its own selector.
- `scripts/build-rustmap.sh` honours `LEGATUM_WASM_NO_OPT=1` (passes `--no-opt` to wasm-pack), as
  `scripts/build-wasm.sh` does, for hosts where wasm-pack cannot download or run its own `wasm-opt` (a sandbox).
