## 2026-12-23: A captured city or promoted unit blinked while it repainted

- The native map shows a piece's last painting until the new one is back, looked up by what `family` in
  `crates/render/src/pieces/mod.rs` keeps of it. A new owner, new Walls, a rank, a dug-in posture, or a new population on
  a zoomed-out seal is part of that key, so none was found and the piece was missing until the new painting arrived.
- Dropping those fields from the key would be wrong: on a zoom, when pieces repaint, all of a player's Spearmen could wear
  the rank of whichever was painted last. So a looser key (`kin`) is tried only when `family` finds nothing.
