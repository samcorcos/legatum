# 2026-12-22: A panel opened by a key can land under a resting pointer

The browser fires `pointerenter` when a key opens a panel under a still mouse, so a `Tip` opened unasked. `Tip.tsx` now waits for a `pointermove` when a key was pressed since the pointer last moved or pressed (issue 2462). It listens in the capture phase: a bubbling move reaches the outer of two nested tips last, and its empty bubble replaced the inner one.
