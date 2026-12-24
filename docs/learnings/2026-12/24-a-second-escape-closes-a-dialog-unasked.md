# A second Escape closes a dialog without asking (2026-12-24)

Pressing Escape twice while a sign-in code was being checked made Sign in on the title do nothing until a reload.

Chrome lets a page refuse to close a modal `<dialog>` only once per user action. The first Escape sends `cancel`, which
`preventDefault()` refuses. A second one, with no click or typed key between, closes the dialog and sends only `close`.
React still held the window as open, so asking for it again changed nothing. Android's Back should do the same (not
tried on a device).

A dialog that can refuse to close, or whose Back goes back one step, therefore also needs `onClose`: show it again,
then do what Back does (`mobile/kit/Page.tsx`, `AccountDialog.tsx`, `EarlierTurnDialog.tsx`). A dialog that always
closes on the first Escape doesn't need it, and the game-over screen lets the forced close dismiss it. Switch off its
entrance animation first, or the window blinks. Check `!e.currentTarget.open` first: `close` arrives late, and in
development React opens each dialog twice.

The forced close also drops the keyboard's focus, and showing the dialog again gives it to the first control inside: on
a phone page that is the Back arrow, where it then stayed. `mobile/kit/Page.tsx` remembers the control that had it and
gives it back. If that control is off by then, nothing has the focus, and `useFocusAfterWait` places it after the wait.
