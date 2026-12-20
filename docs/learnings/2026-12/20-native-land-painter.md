# Porting the web land painter (`terrain.ts` `paintChunk`) to Rust: what was not obvious

Date: 2026-12-20 (`crates/render/src/terrain/`, tests in `crates/render/tests/terrain.rs`)

- **The web grid uses round caps by accident.** `drawGlyphs` leaves `lineCap`/`lineJoin` at `'round'`, and
  `drawGrid` runs next without resetting them. A faithful port draws the grid round-capped; a golden harness that
  stubs `drawGlyphs` must set the caps itself or its reference is wrong.
- **The farm feather cut only bites inside the last farm's disc.** The `destination-out` feather in the improvement
  ground keeps the last farm's radial gradient as `fillStyle`. The port copies this; fixing it on the web changes
  farm edges, so change both together.
- **The colour soft layer is not opaque inside land** (alpha about 250-254 along the seams between colour buckets),
  so deep water shows through faintly and "skip the water under opaque land" rarely applies.
- **Canvas `filter: blur()` in Chromium is Skia's blur:** three box passes (SVG box-size formula) for sigma 2 and
  up, a true gaussian below, transparent outside the canvas. Matching that, not a gaussian, brought the soft layers
  to about 0.1/255 of the web.
- **`Uint8ClampedArray` stores round half to even**, which `detailFrom` relies on; `f64::round` drifts by one.
- **Python 3.12+ `sum()` of floats is compensated**, so it is not a checksum to compare with a Rust `.sum()`; hash
  the bit patterns.
- **The highland relief (`relief.rs` `ReliefCache::update`) dominates painter set-up**: about 1.7 s for the
  p892 save in release on 4 cores, against 11 ms for the coast field and about 100 ms for the soft layers.
