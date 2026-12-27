## 2026-12-27: Softer paint does not calm the 3D map

- What flickers while the 3D view pans is woods and towns, not grass, water or the hatching. We drew nine frames with tiny steps of the view between them, at 0.6, 0.8 and
  1.25 and counted, at the page's own size, the pixels that jump out of line with the frames before and after: about 0.5 to 0.65% of the picture.
- Reading the models' paint two mip levels softer takes off about a fifth of that at 0.6 and a seventh at 1.25, and turns leafy crowns into smooth balls and windowed
  fronts into plain walls. One level softer takes off a tenth and already loses the leaves. Not worth it.
- Sampling the paint and the normals inside the covered part of a pixel (`@interpolate(…, centroid)`) did nothing, or made it slightly worse.
- With the models in one flat colour half the flicker is still there: it is their outlines. The same picture drawn at sixteen times the pixels
  and shrunk has next to none at 0.6 and 0.8, so what is missing is samples, not a better material. What is left to try is more samples where the graphics
  card has time to spare, or fewer, larger crowns far out.
