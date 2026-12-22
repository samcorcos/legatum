# The iPhone's city banners faded over any unit, because the shared default was a mouse

**2026-12-22, issue 2612.** `crates/render` fades a city's banner by what the player has in hand (`Focus`). Only the
browser's Rust map set it. The iPhone map kept `Focus::default()`, which means a mouse, so its banners faded to 42% over
any unit behind them. On a touch screen they should fade only over the selected unit.

- **When a shared renderer gains an input, check both of its callers:** `crates/painted-map-web` and
  `crates/native/src/map.rs`. A default that compiles hides the caller that was missed.
- **The selection is not in the marks.** Choosing another unit on the same tile can leave every mark as it was, so
  `publish_marks` compares the selection too before it decides that nothing changed.
