## 2026-12-31: Keep the camera and labels at full size when reducing 3D detail

- The live 3D map uses `MapCanvas` and `mapSurface`. The transparent canvas
  above the scene draws labels and badges. The same view in CSS pixels drives
  picking and camera movement. Changing the view size would move the targets.
- Low reduces the internal colour and depth textures to at most 0.75 pixels per
  CSS pixel along each axis. The existing model selector uses that density.
  The last pass scales the scene to fill the original screen. The overlay and
  the recording surface keep their dimensions.
- Changing the shadow texture also changes the size of the squares used to find
  shadow casters and the distance used to prevent a surface from shading itself.
  All three calculations must use the same texture width.

On Intel UHD 770 with Chromium WebGPU at 1440×900, Low kept the labels, unit
badges and resource icons sharp. Forests and buildings looked softer. In a
separate check with a damaged city and a wounded unit, the fires and both
health bars were still visible. The 2048-pixel shadow map and the smaller scene
keep four samples per pixel to smooth edges. Low skips contact shade, which
previously took about 12 ms of a 119 ms frame at 2880×1800 (#3820).

| View at 1.25 zoom | High median / p95 (ms) | Low median / p95 (ms) |
| --- | ---: | ---: |
| Turn 20, still | 34.3 / 36.9 | 18.3 / 19.5 |
| Turn 20, pan | 36.6 / 40.5 | 21.5 / 30.5 |
| Turn 203, still | 50.0 / 53.6 | 28.9 / 31.5 |
| Turn 203, pan | 51.5 / 56.3 | 31.3 / 33.9 |

These are times for the 3D layer in the two p892 saves, from drawing a frame
through WebGPU queue completion, with motion off. After four warm-up frames,
we measured 60 still frames and 60 moving two world units per frame. The times
exclude the UI and browser composition. The late pan missed the 33 ms target
by 0.9 ms. Ground shading is still the main cost to investigate in #3820.
