# A long Walls name fits the narrow forecast only on two lines (2026-12-23)

Refs #2696, #2539.

- **Two lines only in the narrow card.** Letting "Alpine Redoubt" wrap above its figures at every width made the tallest card
  13 px too tall (`22-forecast-card-walls-name-width.md`). `.forecast` is now a size container, so the name moves above its
  figures only when the card is 310 px wide or less: the 300 px hover shape and the tablet's preview card.
- **"Walls +10" beside "Alpine Redoubt" in test pictures is not a bug.** Those tests change the owner's faction in the view
  only, so the engine still names the strength row for the real owner. In a real game `combat.rs` names it by faction. The one
  real mix was the route warning in `cityFire.ts`.
- **A sticky foot leaves the top.** `position: sticky; bottom` holds a button only until its own place scrolls into view, then
  it scrolls away with the text. With `top` set as well, it stays in view both ways.
