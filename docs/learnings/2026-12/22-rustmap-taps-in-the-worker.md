# 2026-12-22: the Rust map answers taps in its worker, so the page must drop stale answers

PR 2558 (issue 2375), the map drawn by Rust behind `?rustmap=1`.

- The worker already holds the parsed `PlayerView`, so it answers what a tap does (`legatum_client::map_tap`) and
  builds the marks (`legatum_client::marks`) there, instead of the page asking the engine's `client_call`, which
  parses the whole view again for every question. The answer comes back a message later. If the view, the
  selection or the orders changed meanwhile, the page drops it (`RustMap.tsx`, `order`): carrying it out would act
  on a moment the player has left.
- The worker reads the selection as `{kind, id}` with kind `unit` or `city` only (`Picked`). The web's selection can
  also be an aircraft; sending that would fail to parse and stop the map (a worker error gives way to the ordinary
  map). `input.ts::turnOf` leaves anything else out.
- A confirmed move queues the route the preview drew (`map_tap::confirmed_order`, the iPhone's `confirm` too). The
  ordinary map's `moveSelected` plans its own route on the page (`path.ts`, which also avoids known enemy reach), so
  calling it after a Rust preview could order a different route from the one drawn. (Since #2687 both planners avoid it; a War declared this turn can still make them differ.) Moves go through
  `commands.ts::issueMapMove` instead: the same refusals, the route as given. Shots still go through
  `rangedSelected`, which has the ranged refusals and the War question.
- `crates/render` (which already depended on `legatum-client`) now re-exports `Route`, `RouteStep` and `PendingLine`
  from `legatum_client::marks`, so marks built by the shared logic need no copying between two sets of types.
- A `wasm-opt` on the PATH wins over the one wasm-pack downloads. Debian's binaryen 108 is too old for this
  wasm-bindgen: the package it optimises builds without error and then fails at start with
  `WebAssembly.Table.set(): Argument 1 is invalid`, and the flag falls back to the ordinary map. Where wasm-pack cannot
  download its own (a sandbox), build with `--no-opt` instead of installing binaryen.
