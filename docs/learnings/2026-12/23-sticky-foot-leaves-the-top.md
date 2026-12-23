# A sticky foot scrolls away once you read past it (2026-12-23)

Refs #2696.

- **Set `top` as well as `bottom`.** `position: sticky; bottom` holds a button only until its own place scrolls into view; then
  it leaves with the text. With `top` set too, Confirm on the tablet's preview card stays in view both ways (`touch.css`).
- **"Walls +10" beside "Alpine Redoubt" in test pictures is not a bug.** Those tests change the owner's faction in the view
  only, so the engine still names the strength row for the real owner. In a real game `combat.rs` names it by faction. The one
  real mix was the route warning in `cityFire.ts`.
