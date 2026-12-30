## 2026-12-30: Redrawing only the moving parts of a still 3D view saved too little in busy views

One part of #3820. A still 3D view with water in it is drawn whole 8 times a second. The trial kept the last frame's colour and depth, and redrew only the 16-pixel squares that something moving could reach: water, woods, crops, units, land works, pennants, smoke and caravans, with their shadows. The rate, size and detail stayed the same. The code is not merged. It is commit `7c5b95363f` on the branch `claude/3d-idle-redraw`.

The pass mark was set before the final timing: at least 20% less time in all four views at 2880 × 1800, and at least 10% less at 1440 × 900. It was missed in two of the four views.

Milliseconds per idle frame, from the start of the frame until the graphics chip is done. Real turn 210, Intel UHD 770, Vulkan. Median of 32 frames each, whole and partial redraws taking turns in one run:

| View | Size | Whole | Partial | Less | Squares redrawn |
| --- | --- | ---: | ---: | ---: | ---: |
| Coast | 1440 × 900 | 56.3 | 54.4 | 3% | 72% |
| Coast | 2880 × 1800 | 133.9 | 125.1 | 7% | 69% |
| Inland | 1440 × 900 | 65.0 | 61.7 | 5% | 79% |
| Inland | 2880 × 1800 | 149.9 | 135.5 | 10% | 73% |
| East | 1440 × 900 | 48.2 | 38.3 | 21% | 53% |
| East | 2880 × 1800 | 116.4 | 85.3 | 27% | 49% |
| Wide | 1440 × 900 | 68.0 | 54.0 | 21% | 43% |
| Wide | 2880 × 1800 | 140.8 | 103.8 | 26% | 41% |

Both graphics locks were held, but the server's processors were busy with other work. Compare the two columns with each other, not with other runs.

- **The picture was right.** In sampled frames of the same four views, the partial redraw differed from a whole one by at most 1 level of 255, in 1 pixel.
- **Too much really moves.** Over about 4 seconds, some pixel changed in 52% of the squares in the coast view, 46% inland, 28% east and 30% in the wide view. Even perfect marking would have to redraw those.
- **Keeping the frame has a cost.** Every sample of colour and depth is stored and loaded again. The first version marked generously, and was slower than a whole redraw in the coast and inland views.
- **Leaving out the models outside the marked squares** saved nothing measurable and caused the only visible error (up to 12 levels in a few pixels). It was dropped.

**For the next round.** Don't retry partial redraw by marking more tightly alone: the coast view cannot go far below half its squares. Making the ground cheaper to draw (`ground_color`, 46 of 107 ms in an earlier still view) helps every frame, idle or moving. Not tried here: a browser, and Apple Metal.
