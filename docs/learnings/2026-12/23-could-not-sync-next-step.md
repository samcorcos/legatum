# "Could not sync" over a normal list gave no next step

2026-12-23, issue 2459.

- When the server took the list of games but refused a turn, the web Account page said "Could not sync" over an ordinary list and nothing else. A line now says "Some turns are not synced yet. Click Refresh to try again." (`savesListLine` in `app/src/platform/accountFlow.ts`). It is true because Refresh sends the waiting turns again before it asks for the list (`refreshCloudSaves` in `accounts.ts`).
- **The line must not flicker during the retry.** A retry sets `syncState` to `'syncing'`, so a line read from `shownSync` alone would vanish and come back, moving the rows. It stays up while `loadingSaves` is set, the server `answered` last time and `pendingCount` is above 0. Without `answered`, the line would flash up during a retry made while offline.
- When the list could not be reached and a later upload was refused, the page said "Could not refresh" while the menus said "Could not sync". `accountStatusLabel` now lets the refused upload win; the line over the games still says the list may be out of date.
- The delete question on the desktop filled "Delete permanently". It now follows the rule for Raze in `legatum-ui`: the safe button first and focused, the destructive one a red outline, nothing filled. The question is one sentence a line: `text-wrap: balance` cured the lone "stay." but split "synced / games?", and the same lone last word showed in the phone's hint at 320 pt, where balance is the right cure.
