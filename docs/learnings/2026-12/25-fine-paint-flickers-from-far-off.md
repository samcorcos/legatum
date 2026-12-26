## 2026-12-25: Paint finer than a pixel flickers, and averaging it doesn't help

- **To measure flicker,** move the camera by a quarter of a pixel and shift the first picture by the same amount. What is left over is flicker. Moved by whole pixels, what is left over is ground that pops in.
- Grass strokes one pixel wide looked like fur from far off. Averaged copies keep most of the contrast. Each coarser copy of the ground is now painted at its own fineness, and strokes melt into the colour under them as they get finer.
- Hedges flickered most: dark bushes three pixels wide on pale fields. Bushes that take up to half their look from the ground as they get small helped; leaving out their shadows or lightening the leaves did not.
- What stands on the land has to ask for the land's paint as fine as the land itself does (`level_step` in `models.wgsl`).
