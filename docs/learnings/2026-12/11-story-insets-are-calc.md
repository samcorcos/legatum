## 2026-12-11: The map's story insets can be calc() strings; measure them, don't parse them

- Cause: a card placed against the free map read `--story-left` / `--story-right` with `parseFloat(getComputedStyle(game).getPropertyValue(...))`. With the This Turn dock open, `--story-right` is `calc(320px + 32px)`, so the parse returned 320 and the card's computed "right edge" place was off by 32 px. At 1000x600 with a unit card open the free map is under 300 px wide, so every candidate place landed on the same spot.
- Fix: the campaign offer (`useClearOf` in `app/src/ui/Campaigns.tsx`) measures a hidden probe positioned with `left: var(--story-left); right: var(--story-right)` and reads its rect.
- Rule: to know where a story card can stand, measure the insets with a probe element. At 1000x600 with a side panel open, no edge place clears a target, so plan a one-time map glide (as the advisor and the campaign offer do) instead of moving the card.
