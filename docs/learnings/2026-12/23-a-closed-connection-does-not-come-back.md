# 2026-12-23: a closed connection does not come back by itself

`ConnState` `closed` in a running online game means the client stopped retrying: too many windows from one address, or too many
messages twice (`app/src/remote.ts`). Several places treated every state but `open` as "reconnecting", so the player waited for
something that would never happen, with no button to press.

- The words live in `app/src/connectionWords.ts`: the word, the tooltip and the reason the turn can't end. Don't test `conn !== 'open'`
  and write "Reconnecting" beside it.
- The game screen shows a banner with Rejoin and Leave for `closed`, as it does for a taken seat. The reason is inside the banner:
  as a separate notice it covered the Rejoin button at 1000x600 and 1440x900 (`e2e/tour/closed-connection.spec.ts` checks that).
- That reason has its own field, `net.closedReason`. Read from the shared `error`, it was replaced by the next refused order.
