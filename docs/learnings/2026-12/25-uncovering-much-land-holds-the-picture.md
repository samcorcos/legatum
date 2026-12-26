## 2026-12-25: A turn that uncovers much land holds the 3D picture

- The old picture stays up until all of the new land is ready. On the largest map six scouts at once held it for 83 to 125 ms, and Recursive AI, which shows the whole map, for about 630 ms. The median turn uncovers nothing.
- Cutting the work into smaller parts doesn't shorten this. Only less work, or drawing the old board meanwhile, can.
- What would cure it: take the new hexes in a few at a time, nearest to the eye first, each lot whole before it shows. Towns, works and roads on hexes still to come have to wait with them, and the page must not draw those in 2D meanwhile. Not built.
- **No frame may show ground that is out of date.** Painting the changed pages first wasn't enough, because more can change than fit in one frame: hexes just lost from sight stood in full colour. The coarser page shows until the right one is painted. To tell wrong ground from soft ground, shrink both pictures eight times before comparing them.
