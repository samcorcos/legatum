# The 3D map's standing clips move enough to notice

[Issue](https://github.com/samcorcos/legatum/issues/3404), 27 December 2026.

The maintainer compared two strengths of the Spearman's, Archer's and Rifleman's standing clips on film and chose the stronger:
`TURN` 3 and `SHIFT` 9, 3, 1.5 in `tools/art/tabletop/idle.py`, instead of 1.2 and 3, 1, 0.5.

**Why:** at the usual zoom the weaker one is hard to see. The stronger one shows, and still reads as a calm painted miniature: the feet
stay planted, and weapons and stone bases stay as they were. Start from this strength when the other people and riders get a clip.
