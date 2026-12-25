# A fight inside the camera's central frame can still be hidden

Date: 2026-12-24
Issue: #2428.

- **Fault:** the fight queue's camera stayed put for any fight inside the central frame (`QUEUE_SAFE_FRAME`), but the turn dock, the minimap and an open unit card reach into that frame at 1000x600.
- **Fix:** `queueCamera.ts` also checks the fight's tile against the panels (`MapCanvas.tsx::hudObstacles`) and places it with `visibleTilePoint`.
- **Rule:** near the middle does not mean seen. Test a map target against the panels, not only a share of the canvas.
