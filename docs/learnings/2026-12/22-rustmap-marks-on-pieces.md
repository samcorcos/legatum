# 2026-12-22: the Rust map's unit and banner marks are pieces, and the bar is apart from the banner

PR for issue 2618 (the Rust map's strength cue, order badges, target tags and city alarm).

- The overlay (`crates/render/src/overlay.rs`) draws under the units, so anything the web draws on or over a unit
  or banner (order badges, the strength cue, padlocks, the siege ring, target tags) goes through the pieces'
  `layout::Focus`. `Marks` carries them so the iPhone gets them from its session (`Focus::of_marks`); the web's
  worker builds the same `Marks` and sets both.
- A banner's bar (and a city's alarm) must stay at least 78% opaque when the banner fades over a unit behind it.
  A piece fades as one picture, so the bar is now its own piece (`Piece::Bar`) placed right after the banner with
  `health_alpha`. The banner piece still knows its bar (`BannerLook::bar`, `siege`) for its layout.
- New small pieces (bar, alarm, padlock, tag) paint on the calling thread: they have no earlier painting to stand
  in, so painting them in the background left a one-frame gap the first time a city was hit
  (`tests/pieces.rs` `a_banner_stays_up_while_its_changes_paint` caught it).
- The lettering face (Libre Franklin, latin subset) has no ▼ or ✕; the web gets them from a fallback font. The
  target tag draws them as shapes (`units.rs` `paint_tag`).
- The ordinary map draws no line for the selected unit's own queued shot (its `pendingLines` skip the selection);
  the Rust map used to. It now outlines the target in the ranged mode's attack ink instead.
- Target tags need the engine's forecasts, which the map's worker does not have (it only holds the `PlayerView`):
  the page works them out with `map/targetTags.ts` and sends them in the `turn` message.
- Two marks met when this was merged with the layer over the pieces (#2672). The target tags are pieces, but the
  ordinary map draws them over the reticles and prices, so `Pieces::visible_layers` returns them apart and the web's
  worker adds them to the end of the top layer. And the selected aircraft is pushed among the view's units to be
  painted on its base, where `layout.rs` `exposed` took it for a garrison: `layout` now takes the view its units are
  drawn from (`standing`) apart from the real one, which the cities are drawn from.
