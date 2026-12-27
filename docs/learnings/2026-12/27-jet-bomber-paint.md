## 2026-12-27 — The Jet Bomber wore the Jet Fighter’s silver

- The two 3D models already had different wings. Most of the bomber’s corners sampled the silver rows of its own paint sheet. Compare the UV coordinates with the actual swatches before replacing a texture. The dark olive lies above row 128, and the warm ivory for the support is near (736, 177).
- Check both levels. The distant copy stores the pylons after the engines, the close one before each pod. The original drawing code is absent from this checkout. `python3 tools/art/jet-bomber/build.py` reads the original Git objects at the pinned revision and rebuilds both levels without touching the paint or animation clips.
