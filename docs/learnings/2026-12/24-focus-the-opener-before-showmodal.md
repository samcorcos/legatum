# Focus the opener before a dialog opens, not after it closes (2026-12-24)

Closing Settings, Account or Load an earlier turn left the keyboard on the page, not on the Menu button. `onClose` set
the state and then called `focus()`, but the dialog was still modal at that moment, and everything behind a modal dialog
is inert, so the call did nothing. The browser's own focus return failed too: the menu row that opened the dialog was
gone. Give focus to something that stays, then call `showModal()`; `close()` hands it back.

**What gets the focus depends on how it was opened.** After a key press (`click.detail === 0`) it is the button. After a
click it is the map: a focused Menu button would take the next Return and open the menu instead of playing on
(`returnFocusAfterPointer`, which leaves controls inside a `data-game-overlay` to do this themselves).

happy-dom doesn't model inert or the focus return, so a unit test can only check who holds focus at `showModal()`.
