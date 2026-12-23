## 2026-12-23: A captured city or promoted unit blinked while it repainted

- The native map shows a piece's last painting until the new one is back, looked up by everything the piece shows but its
  size, health and meters (`family` in `crates/render/src/pieces/mod.rs`). A new owner, new Walls, a rank or a dug-in
  posture is part of that key, so none was found and the piece was missing until the new painting arrived.
- Dropping those fields from the key would be wrong: on a zoom, when every piece repaints, all Spearmen would wear the
  rank of whichever was painted last. So a looser key (`kin`) is tried only when `family` finds nothing.
