# "Offline" outside the Account page, after the server answered

2026-12-23, issue 2459.

- The Account page said "Could not refresh" when the server answered a list request with an error, but the title screen's account button, Settings and both game menus still read `syncState` alone and said "Offline".
- They now read `shownSync` (`app/src/platform/accountFlow.ts`), which is `'refused'` when `syncState` is `'offline'`, the server `answered` and `lastList` is `'refused'`. The labels then say "Could not refresh", as the iPhone's Settings does. The game menu's own line drops "· offline" and says only "Saved each turn": a refused list says nothing about that game.
- An upload the server refuses also sets `syncState` to `'offline'`, and `lastList` doesn't record it. The account snapshot's `answered` says whether the last try to sync reached the server; when it did, `shownSync` gives `'unsent'` ("Could not sync"). `syncState: 'offline'` on its own means only "something is not synced".
- A flex button's two text spans are read out with no space between them, even with a space in the markup: the title screen's account button has an `aria-label`.
- The Account window's status colour came from `syncState` while its words came from `lastList`, so "Could not refresh" turned grey once an upload worked. Both now come from the same state (`accountStatusBad`).
- A row removed from a list takes its focused button with it, and the keyboard's focus falls to the page. The Account window moves it to Refresh after a removal. A busy button that must keep focus uses `aria-disabled`, not `disabled` (the phone's Refresh now does, as the desktop's did).
