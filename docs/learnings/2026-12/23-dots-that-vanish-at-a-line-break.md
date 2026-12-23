# Separator dots that vanish where a line wraps

Date: 2026-12-23
Issue: #2734.

- **Problem:** "1st · 4 cities: 400 · 14 buildings: 700" leaves a dot at the end of a line whenever it wraps, and non-breaking spaces only move the dot to the start of the next one.
- **Fix:** `ui/ScoreParts.tsx` gives every piece, the first included, a fixed space on its left that holds the dot. The row is pulled left by that space inside a clipping box, so the first piece of each line loses its dot and the text still starts at the edge. It works for left-aligned text only.
- **Centred text:** an empire's seat goes on its own line instead (`SeatLines` in `mobile/moments/EndGamePlate.tsx`).
- **The portrait strip** wrapped because `touch.css` gives every button 44 px at least, with a specificity the page's own width rule did not beat (`22-is-list-specificity.md`).
