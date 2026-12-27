# Road freight miniatures

Standalone art studies for #3389. No game assets are loaded or replaced at runtime.
Build from the repository root with Blender 4.0.2, its glTF add-on, NumPy and CPU Cycles.

```sh
blender -b --factory-startup --python-exit-code 1 \
  -P tools/art/caravans/build.py -- /tmp/freight packhorse wagon lorry semi
```

Each model produces an editable GLB with named parts and three orthographic PNGs.
Blender coordinates use Z up, the nose points toward negative X and the wheels
sit on Z = 0. The previews fit each model independently. Use the dimensions in
the parts lists when comparing sizes. The horse comes from the existing Horseman
pack in `assets/tabletop/unit-horseman`. The cargo, wagon, lorry and semi are
original geometry.
The ochre band marks the cab on both and continues along the semi trailer.

These are static source models. Decide map scale, simplify for repeated instances,
test on roads at both zooms and verify visibility in the running game before
integrating. Avoid shipping the GLBs as individual draw calls per part.
