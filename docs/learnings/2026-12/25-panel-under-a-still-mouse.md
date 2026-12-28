# A panel that opens under a still mouse gets a hover it didn't earn (2026-12-25)

When a click opens a panel under the pointer, Chromium sends `pointerenter` to whatever is now there, though the mouse
hasn't moved. On the finished Research page that opened a benefit's card over the technology just clicked. `Tip.tsx`
already waited for a `pointermove` after a key; it now does the same after a press, and other hover cards can ask
`pointerAtRest()` (`UnlockHover.tsx` does). Test it with `page.mouse.down()` and `up()` and no move after them
(`app/e2e/research-tree.spec.ts`).
