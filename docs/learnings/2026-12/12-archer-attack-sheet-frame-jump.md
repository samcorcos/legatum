# Archer jumped back on every shot: one attack frame off its feet

The painterly Archer's attack sheet had one frame (column 6, both facings) whose whole figure sat 10 px of the
128 px cell away from the other seven, feet included. At 8 fps that is a 125 ms hop backwards a quarter second
after the arrow leaves, then a snap back: on the map the archer looked like it teleported on each ranged attack,
most visible on a phone where the figure fills more of the hex. The pipeline foot-anchors only the reference
frame's crop, so a frame where the generated clip drifted keeps its drift.

Fix: shifted that frame back onto its feet (+10 px se, -10 px sw). `tools/art/test_unit_sprite_sheet.py` now
checks every committed ranged attack sheet: between consecutive frames the feet move at most 5 px (field cannon,
rocket artillery and drone swarm excepted, they roll back or fly by design). That test is not in CI; run
`python3 -m pytest tools/art/test_unit_sprite_sheet.py` after packing new sheets.

Walk cycles and melee attacks move their feet on purpose (strides, lunges), so the check is ranged-only.
