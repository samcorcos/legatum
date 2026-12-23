# 2026-12-22: After a replay, the story card and the Losses strip ended on two clocks

A replayed fight ends for the story card at the queue's end (`useReplayPlaying`, `app/src/celebrate/FightStrip.tsx`), but
the Losses card waited for the whole plan (`usePlaybackLeft` in `LossesCard.tsx`: `plan.total`, which also covers the
second or two the damage marks stay). So the strip came back under the story card late. A replay now ends for both at
the queue's end; the turn's own playback still waits for the whole plan, so the card never covers the last marks.

Two key rules for a card that is out of sight for a replay (`MomentLane.tsx`):

- A key it leaves to the game still tells it something. Return opens production or ends the turn, so the story ends
  there, as it does on a map press. The handler must not cancel the key.
- The key that ends the replay arrives again a moment later (a double Esc, or a held key). The card that came back
  ignores Esc for 0.6 s (the arming time other replacing surfaces use) and ignores a repeating key, or the skip also
  closes the story.

The card's "+40" chips are CSS animations that start when they mount, so they played again with the card that came back.
`returned` in the celebration context now leaves them out (issue 2462).
