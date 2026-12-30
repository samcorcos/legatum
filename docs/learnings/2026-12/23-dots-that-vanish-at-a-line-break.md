# Separator dots that vanish where a line wraps

> The components named here, `ui/ScoreParts.tsx` and the phone's `SeatLines`, were deleted on 2026-12-29 with Blitz ([decision](../../design/decisions/2026-12/29-remove-blitz.md)) and the phone layout ([decision](../../design/decisions/2026-12/29-mobile-removed.md)). The layout method still works.

Date: 2026-12-23
Issue: #2734.

- **Problem:** "1st · 4 cities: 400 · 14 buildings: 700" leaves a dot at the end of a line whenever it wraps, and non-breaking spaces only move the dot to the start of the next one.
- **Fix:** `ui/ScoreParts.tsx` gives every part a fixed space on its left that holds the dot, and the lead the same space as padding. The row is pulled left by that space inside a clipping box, so the first piece of each line loses its dot and the text still starts at the edge. Only the lead may wrap (a team's name can be wider than a phone). It works for left-aligned text only.
- **Centred text:** a lone empire's seat goes on its own line instead, and a team's name breaks between its empires; on the podium each empire of a team still puts its seat on its own line (`SeatLines` in `mobile/moments/EndGamePlate.tsx`).
- **The portrait strip** wrapped because `touch.css` gives every button 44 px at least, with a specificity the page's own width rule did not beat (`22-is-list-specificity.md`).
