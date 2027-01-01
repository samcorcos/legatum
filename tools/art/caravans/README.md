# Road freight miniatures

The caravans on the 3D map's roads (#3389).
Build from the repository root with Blender 4.0.2, its glTF add-on, NumPy and CPU Cycles.

```sh
blender -b --factory-startup --python-exit-code 1 \
  -P tools/art/caravans/build.py -- /tmp/freight packhorse wagon lorry semi
```

Each model produces an editable GLB with named parts and three orthographic PNGs.
Blender coordinates use Z up, the nose points toward negative X and the wheels
sit on Z = 0. The previews fit each model independently. Use the dimensions in
the parts lists when comparing sizes. The horse comes from the Horseman's pack
(`assets/tabletop/unit-horseman`) as it was at the commit named in `horse.py`,
read from Git, so a shallow clone can't build it. The cargo, wagon, lorry and semi are
original geometry.
The ochre band marks the cab on both and continues along the semi trailer.

`tabletop.py` packs all four for the 3D map (`assets/tabletop/caravans`), each at about 3,200, 1,100 and 380 triangles, with one flat
colour for each paint and the open sky baked into every corner. The horses walk with the bones of the Horseman's march.
Two builds of the packhorse and the wagon are not the same byte for byte: Blender splits and thins a few of their triangles differently
each time. The lorry, the semi, the walk and the paint are.

```sh
blender -b --factory-startup --python-exit-code 1 -P tools/art/caravans/tabletop.py
```

`gates.py` makes the four covered gateways that caravans drive out of and into (`assets/tabletop/caravan-gates`, #4440), with their paint, from
numbers alone. It needs only NumPy and Pillow. The opening is 3.1 wide and 3.05 high. A caravan that grows, or a new one, has to fit it
(`caravans::size`).

```sh
python3 tools/art/caravans/gates.py
```

`scholar.py` makes the travelling scholar with his donkey cart (`assets/tabletop/scholars`, #4757), at about 3,600, 1,500 and 860 triangles. The donkey
is the packhorse of `assets/tabletop/caravans` without its load, so build that pack first. The man walks a clip of the Universal Animation
Library (`tools/art/tabletop/PROVENANCE-ual.md`). It needs only NumPy and Pillow, and two builds are the same byte for byte.

```sh
python3 tools/art/caravans/scholar.py
```
