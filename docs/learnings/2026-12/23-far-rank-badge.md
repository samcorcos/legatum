# Zoomed out, the rank badge covered the unit it ranks

Date: 2026-12-23
Issue: #2484 (also item 2 of #2322).

- **Cause:** the zoomed-out badge was 20 by 28 px, on a roundel only 18 px across. It hid the people's emblem and often the unit beside it, so a group of veterans read as a stack of badges.
- **Fix, both maps:** the badge is 13 px wide and hangs off the roundel's upper right, over the rim and clear of the emblem (`farRankRect` in `app/src/map/sprites.ts`, `far_rank` in `crates/render/src/pieces/units.rs`). Each side's test holds the same three numbers.
- **The strength mark moves over:** a small rising or falling mark used to sit on the badge. On a unit with a badge it now stands on the roundel's left.
- **The golden pictures don't cover this.** `pieces-web-blocks.txt` is taken at zoom 1.2, so nothing in CI compares the zoomed-out marks of the two maps.
