## 2026-12-29: a modal dialog inherits `pointer-events: none` from the panel that renders it

- A `<dialog>` opened with `showModal()` is drawn in the top layer, but it still inherits CSS from its parent element. The right sidebar has `pointer-events: none` (clicks go through to the map), so the Charts dialog rendered inside `VpTrack` looked right and took the keyboard, yet no mouse click reached it. Playwright reported `<html> intercepts pointer events`.
- Unit tests in happy-dom do not catch it: `fireEvent.click` ignores `pointer-events`. A browser test that clicks inside the dialog does (`app/e2e/tour/charts-end-game.spec.ts`).
- `styles.css` now sets `dialog { pointer-events: auto; }` for every dialog.
