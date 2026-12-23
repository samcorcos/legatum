# White background left inside two wonder cutouts

Date: 2026-12-23
Issue: #2778.

- **Cause:** Bletchley Park and the Grand Canal were painted on white, not magenta. The cutout kept white wherever leaves or guy wires enclosed it, and left a pale rim. The "two white patches between the trees" at Bletchley Park are the gaps between a radio mast and its guy wires.
- **Fix:** `tools/art/white-unmix.py` treats a pale pixel as part white, part paint, and makes the white part transparent. Erasing white pixels outright would have taken the thin wires and willow fronds with it.
- **Pale stone looks like white.** Whole boxes around the trees also changed roofs and the quay. The tool uses drawn outlines of the crowns and masts, and only cleans the rim elsewhere.
- **The masters are unchanged.** `docs/design/unlock-art/masters/` (outside git) still has the white in it, so run the tool again after any rebuild from them. It corrects the existing card, which must be the uncorrected one (`git checkout 587ab3558 -- app/src/assets/unlocks/<slug>-256.png`). Without the archive address, the masters can be read from git history: `git show 587ab3558:docs/design/unlock-art/masters/building-grandcanal.png > docs/design/unlock-art/masters/building-grandcanal.png`.
- **The construction stages were already clean:** they were painted on magenta.
- **Thin steel needs its darkest colour.** With a lighter grey as the mast's paint, the masts vanished on grass and mid-tones. Check on those grounds as well as on dark.
