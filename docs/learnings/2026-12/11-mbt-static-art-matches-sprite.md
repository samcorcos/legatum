# Repainting a unit's map sprite leaves its static pictures stale

2026-12-11. The Main Battle Tank's animated map sheet was repainted (#1522) from a new keyframe, but its static set (`-256`, `-128`, `-64`, `-48`, `-card`, `-panel`) still showed the old green tank, so the build list, unlock cards and unit introduction showed a different vehicle from the one on the map.

- A unit's picture lives in two independent sets: the static miniature set in `app/src/assets/units/` (build cards, unlock cards, tech tree, unit intro) and the animated sheets in `units/anim/painterly/` (the map). Nothing links them, so a repaint of one must regenerate the other in the same change.
- Audit: put the first `se` idle frame of every `*-anim.json` beside its `-256`, `-card` and `-panel` on one sheet. On 2026-12-11 only the Main Battle Tank differed across all 39 non-barbarian animated units.
- With no high-resolution keyframe in the repo, the static set can be rebuilt from the 128 px sprite cell: Real-ESRGAN x4plus (CPU PyTorch is fast enough, about 7 s a frame) blended about 55/45 with Lanczos keeps some paint texture; pure ESRGAN reads plastic. The result holds up at the sizes the UI shows (the largest is the 138 px unlock-card figure) but not at full 512 px, so a later repaint should start from a high-resolution master and regenerate both sets from it.
