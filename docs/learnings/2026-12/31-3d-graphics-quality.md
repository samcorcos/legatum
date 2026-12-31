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
- Use `Board::high_quality()` for optional detail such as close-up packs or wild
  plants. Check it before requesting a pack and before showing detail that
  may already be loaded. The page updates the choice before asking for packs,
  including when the player switches back to High without moving the camera.

On Intel UHD 770 with Chromium WebGPU at 1440×900, Low kept the labels, unit
badges and resource icons sharp. Forests and buildings looked softer. In a
separate check with a damaged city and a wounded unit, the fires and both
health bars were still visible. Low uses a 1536-pixel shadow map and keeps four
samples per scene pixel to smooth edges. Low skips contact shade, which
previously took about 12 ms of a 119 ms frame at 2880×1800 (#3820).

| View at 1.25 zoom | High median / p95 (ms) | Low median / p95 (ms) |
| --- | ---: | ---: |
| Turn 20, still | 31.2 / 32.8 | 16.4 / 17.1 |
| Turn 20, pan | 33.2 / 36.0 | 17.2 / 19.0 |
| Turn 203, still | 51.4 / 57.1 | 28.4 / 30.0 |
| Turn 203, pan | 49.8 / 60.0 | 30.4 / 34.9 |

These are times for the 3D layer in the two p892 saves, from drawing a frame
through WebGPU queue completion, with motion off. After four warm-up frames,
we measured 60 still frames and 60 moving two world units per frame. The times
exclude the UI and browser composition. The late pan missed the 33 ms target
by 1.9 ms. Ground shading is still the main cost to investigate in #3820.

High matched master (`a40e84d063`) pixel for pixel on both turns at 1000×600
and 1440×900. Use the same compiler, camera, clock and scene updates for both
builds. In an earlier comparison with different Rust versions, one pixel
differed even after fixing the camera.
