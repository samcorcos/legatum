# The hard edge beside a lone mountain is the edge of sight, not the art

**Date:** 2026-12-22. **Issue:** #2320.

- A review of the turn-20 save (`crates/wasm/tests/fixtures/saves/p892-alliance-loop-t20.current.legatum`, zoom 1.8) reported a hard hex edge where a lone mountain meets open ground. The mountain is in sight and the neighbours on that side are not. The wash over remembered land is cut hex by hex, so it stops the dark rock at the hex edge.
- Check: the six mountains in that save with at most one mountain neighbour, shot again with every explored tile set to `visible: true`. The rock then fades into open ground on every side. Two straight lines stay, both on purpose: the grid line against hills, and a border.
- Nothing changed: the edge of sight is information a player needs. Before calling a map edge an art fault, look at `visible` on both tiles.
- Also from #2320: `e2e/build-card-summary.spec.ts` failed at 1000×600 because 15 of 39 build cards fitted on one line and it wants 40%. The three project cards said "each turn", which their More text already says; without it they fit. The spec is not in hosted CI, so run it after changing a build card's text.
