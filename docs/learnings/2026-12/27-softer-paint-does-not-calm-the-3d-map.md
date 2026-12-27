## 2026-12-27: Softer paint does not calm the 3D map

- What flickers while the 3D view pans is woods and towns, not grass, water or the hatching. We drew nine frames with tiny steps of the view between them, at 0.6, 0.8 and
  1.25 and counted, at the page's own size, the pixels that jump out of line with the frames before and after: about 0.5 to 0.65% of the picture.
- Reading the models' paint two mip levels softer takes off about a fifth of that at 0.6 and a seventh at 1.25, and turns leafy crowns into smooth balls and windowed
  fronts into plain walls. One level softer takes off a tenth and already loses the leaves. Not worth it.
- Sampling the paint and the normals inside the covered part of a pixel (`@interpolate(…, centroid)`) did nothing, or made it slightly worse.
- With the models in one flat colour half the flicker is still there: it is their outlines. The same picture drawn at sixteen times the pixels
  and shrunk has next to none at 0.6 and 0.8, so what is missing is samples, not a better material. What is left to try is more samples where the graphics
  card has time to spare, or fewer, larger crowns far out.
- All that was tried, as the share of a double-density picture's own pixels that jump by more than 12 of 255, at 0.6 / 0.8 / 1.25 (`models.wgsl`, in `textureSampleGrad` and the interpolation of its inputs):

  | | 0.6 | 0.8 | 1.25 |
  | --- | --- | --- | --- |
  | as it is | 1.57% | 1.99% | 1.74% |
  | paint softer by 1.5, 2 and 4 times | 1.48, 1.43, 1.32 | 1.86, 1.79, 1.65 | 1.63, 1.57, 1.48 |
  | centroid for the paint, the normals, both | 1.64, 1.63, 1.73 | 2.12, 1.98, 2.13 | 1.83, 1.68, 1.79 |
  | centroid for both, and paint softer by 2 | 1.53 | 1.84 | 1.56 |
  | models in one flat colour | 0.68 | 0.81 | 0.79 |
  | drawn at sixteen times the pixels and shrunk | 0.01 | 0.02 | 0.41 |
