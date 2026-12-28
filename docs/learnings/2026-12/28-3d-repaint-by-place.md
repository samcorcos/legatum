## 2026-12-28: Repaint a shipped 3D figure by where each texel lies on him

- **A shipped sheet can be painted anew without its source.** Draw each triangle on the sheet and carry its place on the figure along: every
  texel then knows where on the body it is, whatever scrap it lies in. Feather rows, spirals and shield bands are then plain functions of
  place, run across seams, and look the same in all three copies. `tools/art/tabletop/units/peoples.py` does this for four units.
- **Bands beat detail at play zoom.** The Eagle Warrior had well-drawn feathers, each in a colour of its own, and read as noise. The same
  feathers coloured by row read at 1.25x.
- **Dark specks in cloth can be holes, not paint.** The Peltast's tunic had 114 open edges, and its unlit lining showed through them. Lighting the
  lining as if it faced outward hides them, with no new triangle.
- **What flies needs a bone of its own.** The Warak'aq's stone was part of his sling, so it could never leave. A twenty-second bone
  after the weapon and the shield carries it; `idle.py` has to name it, or it stays behind while he breathes.
