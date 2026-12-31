# 3D map: every soldier's weapon is checked, against a list of known contacts (2026-12-31, #3745)

`tools/art/tabletop/units/shafts.py` now checks all 22 soldiers with a long weapon and fails on any contact its `KNOWN` list does not
have. The list names exact rows, looked at in halves. A first and a last row are not enough: the Trench Infantry's rifle touches the stone
in 18 of the 148 half rows between them, and a new contact in the gap would have passed.

- A weapon is not always bone 19. The Scout's staff is bone 20 (bone 19 is his cloak, which gave 2,319 false crossings). The Musketman's
  fork, the limbs of a bow and the second cord of Warak'aq's sling have bones of their own. `WEAPONS` says which.
- A contact is a fault only when a player can see it at 1.25x or 2.4x at normal speed. The contacts were judged on still pictures at 2.4x
  of rows in each range, from six sides, the falls with the change of #4709, and by how long each lasts. One fault shows there: the
  Scout's staff comes out through the back of his cloak for about 0.4 s of his 1.1 s blow.
- The butts of the Spearman's spear and the Reisläufer's pike go into the ground on the march. These two are listed as faults from the
  measured rows; their pictures come with the fix.
- Warak'aq: the cords of his sling touch his kilt in the blow and lie in the grass after the fall. Neither shows, so nothing is changed.
- The check follows a straight line from end to end, so a bent bow is only measured roughly.
