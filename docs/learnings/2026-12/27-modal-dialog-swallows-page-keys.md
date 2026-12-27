## 2026-12-27: A page inside a modal dialog never sees a bubbling key on `window`

- The mission tree's arrow keys had never worked. `useModalDialog({ trapKeys: true })` stops key events at the dialog, so a page's own `window` listener in the bubble phase gets nothing. No test pressed a key.
- Listen in the capture phase (`addEventListener('keydown', key, true)`), as the city picker already did, and press the key in an end-to-end test (`app/e2e/missions.spec.ts`).
