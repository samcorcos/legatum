# Focus the button before opening a dialog, not after closing it (2026-12-24)

Closing Settings, Account or Load an earlier turn left the keyboard on the page, not on the Menu button. `onClose` set
the state and then called `focus()`, but the dialog was still modal at that moment, and everything behind a modal dialog
is inert, so the call did nothing. The browser's own focus return failed too: the menu row that opened the dialog was
gone. Give focus to the button that stays, then call `showModal()`; `close()` hands it back.

happy-dom doesn't model inert or the focus return, so a unit test can only check who holds focus at `showModal()`.
