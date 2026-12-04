# React pointer enter/leave in unit tests (2026-12-03)

React builds `onPointerEnter` / `onPointerLeave` from `pointerover` / `pointerout`, so a unit test that dispatches `pointerenter` on a node never reaches the handler. Dispatch `new PointerEvent('pointerover', { bubbles: true, pointerType: 'mouse' })` (and `pointerout` to leave). Seen while testing the tech tree hover preview (`TechPanel.test.tsx`).
