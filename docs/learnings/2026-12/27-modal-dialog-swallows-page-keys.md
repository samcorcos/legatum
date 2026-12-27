## 2026-12-27: A page inside a modal dialog never sees a bubbling key on `window`

- The mission tree's arrow keys had never worked. `useModalDialog({ trapKeys: true })` stops key events at the dialog, so a page's own `window` listener in the bubble phase gets nothing. No test pressed a key.
- Handle the key inside the dialog, on the element it belongs to (`onKeyDown` on the mission tree's own box); it runs before the dialog stops the event. A capture-phase `window` listener also works, as the city picker does. Press the key in an end-to-end test (`app/e2e/missions.spec.ts`).
