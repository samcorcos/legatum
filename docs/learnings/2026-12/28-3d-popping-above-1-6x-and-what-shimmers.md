## 2026-12-28: What pops above 1.6x on the 3D map, and three more cures for the shimmer that are not worth it

**Popping.** We drew a slow zoom from 1.55x to 4.95x in steps of 0.7%, on a plain screen and a sharp one, over wonders, towns and woods, units, land works
and hills. Each frame was laid over the next through the camera's own sum for flat ground, and a square whose difference stood out from the frames round it was looked at.

- A step in a model goes by device pixels, so a plain screen takes at 1.8x the one a sharp screen takes at 0.9x. Look at both.
- The built wonders were the one thing that changed plainly: the Kennedy Space Center lost its pond and paths, the Ford Plant swapped a gantry. There are only a handful
  on a map, so they and Ha Long Bay now keep their near copy at every zoom (`ONE_COPY` in `board.rs`).
- That has a price: far off, where the far copies stood, the near ones flicker a little more while the view pans. Close round four wonders, 4.6% of the pixels became 5.4%
  at 0.4x on a plain screen, and 2.6% became 3.1% at 0.6x on a sharp one. A change of shape in front of the player is the worse of the two.
- **A flat floor of a few large triangles can't hold a share that varies.** The Kennedy floor took the land's colour by what each of its 24 rim corners
  happened to stand on, and one grassy corner washed out a third of the floor. `tools/art/tabletop/floors.py` evens it.
- Units at 1.6x to 1.8x on a sharp screen, mountains, single trees and towns on a plain one also change copy. In the pictures it is a slight change of a crown or an edge. Near copies of
  every tree and town at that zoom would cost frames, so they stay.

**Shimmer.** Measured as in `27-softer-paint-does-not-calm-the-3d-map.md`, share of a sharp picture's pixels that jump by more than 12 of 255, at 0.6 / 0.8 / 1.25:

| | 0.6 | 0.8 | 1.25 |
| --- | --- | --- | --- |
| as it is | 1.61% | 2.00% | 1.74% |
| the sun's picture held to its own texels | 1.58 | 1.91 | 1.62 |
| also half the trees, 1.3 times as large | 1.31 | 1.62 | 1.57 |
| also a third of the trees, 1.5 times as large | 1.18 | 1.51 | 1.58 |
| also models shaded at each of the four samples | 1.47 | 1.74 | 1.47 |
| also 2.25 times the pixels | 0.75 | 0.95 | 0.91 |

- The sun's picture is fitted to the view anew in every frame, which looks like an obvious cause. It is not: with no shadows at all the flicker is as high. Holding it still made no
  visible jump when panning, zooming, leaning or turning, but at the speed of a real pan it took away under 1%. Left out.
- Fewer, larger crowns opened the fir woods to bare ground, lost lone trees, and make trees swell and shrink as the view zooms. Left out.
- Only more pixels help much, and the frame target is already missed (issue 2820).

**A graphics chip that draws a triangle wrong.** On the server's Intel UHD 770 one triangle of the Kennedy floor, 137 pixels at 2x, now and then comes out with all its values wrong: paint,
direction and light, sometimes near white. It did so in 5 of 12 pictures of one unchanged view and 2 of 12 beside it, and on the Mac in none of 24. So a small patch that differs
between two pictures there is no proof of a fault in the change under test: draw the same view a dozen times, then on the Mac.
