## 2026-12-31: Tune a rider's fall with his rest already in it

- A rider's fall is made from his shape as stored, and `rests/riders.py` then blends the first part of it into his resting pose. The Cavalry
  stores his sabre raised and rests it on his thigh, so the two are far apart. A fall that was clean before that step was not clean after it:
  the sabre went through him and his horse in six half rows, and left his hand with a jump of 1.2 units.
- Three numbers have to be fitted together, on the rows as the pack has them: where the weapon is brought to (`BROUGHT`), how long the way out of
  the rest takes (`SINKS`), and when he lets go (`LET_GO`). Checking takes seconds, because only the poses need to be made again, not the mesh.
- A curved blade needs its own turn about itself to lie flat (`ROLLED`). With the spear's turn its point was .7 under the ground.
- `riders_late.py` still gives the same mesh, skin and paint, to the byte, so a change to a fall changes only `poses.f32` and the manifest.
- **Measure how he lies before drawing it.** A man whose head ended 9 units above the ground looked as if he stood or crouched in two facings, though he
  was clear of the horse and the ground in every check. The height of his head and the way from his feet to his head show it at once.
- **Check a pose at the near copy.** An end pose that was clean at the far copy had the sabre in his arm and a sleeve under the ground at the near one.
- **An arm toward the player looks like an arm he leans on.** His chest and head lay on the ground, and still he seemed to be on his hands and knees, because
  one arm ran straight down the screen. Put a fallen man's arms on his far side, or along him.
