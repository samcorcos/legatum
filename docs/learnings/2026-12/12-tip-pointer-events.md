# A Tip inside the research tree's era band never opened

2026-12-12. `.tree-era` (the research tree's era column) has `pointer-events: none` so clicks fall through to the technology cards and links. A hover `Tip` placed in its header inherited that, so `elementFromPoint` returned `.tree-canvas` and the tooltip never showed, while the unit test (DOM and `aria-label` only) passed. Fix: `pointer-events: auto` on the trigger. Check any new hover tip with a real Playwright hover (`getByRole('tooltip')`), especially inside overlays or bands that ignore the pointer.
