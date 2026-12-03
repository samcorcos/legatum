# The tech tree's pictures were queued behind every other small picture (2026-12-03)

The nightly first-open check flagged the tech tree: 53 files and 1,300 KB fetched as it opened, 1.1 s until the
last picture was in. The pictures were the right size. They were in the background warm-up list
(`app/src/artWarm.ts`), at the very end of it.

On a dense screen the warm-up list is every people's 64 px and 128 px picture: about 470 files, 6.8 MB. At
10 Mbit/s that takes longer than the six seconds a player waits before opening the tree, and the tree's building,
effect and improvement pictures came last.

- `warmTechTreeArt` now fetches the tree's own pictures first: one people's benefits at the size the screen takes
  (`ui/techTreeArt.ts`, the same lookup the tree's cards use), about sixty files.
- The probe (`tools/perf/first-open.cjs`) counted every request made while a screen was open, so the background
  warm-up's files were charged to whichever screen happened to be open. It now counts a picture only if the
  screen shows it, and reports the rest as `background_images`.

Measured with the corrected probe, same save: the tree fetched 637 KB and settled in 874 ms before; 73 KB (its
code chunk) and 525 ms after.

A warm-up list is a queue. When it grows, what a common screen needs has to be at the front, not merely on it.
