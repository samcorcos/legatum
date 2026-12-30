# 2026-12-29: 3D: a rider goes over with his horse

From the shared fall of the Horseman, Cataphract and Knight (#3745). Code: `FALLEN` and `fall` in `tools/art/tabletop/units/riders-early.py`.
Finished 2026-12-30.

- **The old fault was the order.** The rider folded some 50 degrees at the hips and chest before his hips had moved, so he lay down on the neck
  and the horse rolled into his legs.
- **Lean him with the roll, not away from it.** Two tries kept him upright, or tipped him back towards the horse, while he slid off. Astride a
  barrel that rolls, his legs can then only clear it by drawing up, and he floated beside the horse with his legs crossed. Tipping to the
  same side as the saddle keeps the legs where they fit, and he comes off shoulder first.
- **That floating passed every number.** No hop, no point inside the horse, the ground and the speed all right. What it lacked was contact: limit
  how far his seat may be from its place on the saddle, and how far his knees may come up. Watch one side film before measuring anything more.
- **Count triangles that cross, not only corners inside.** A shaft or a shield has few corners. One version had 2 corners in the wrong place by the
  corner count, while the spear cut his chest, shield and arm for five rows, and the Knight's shield cut his chest as he lay. Check every pair
  of parts, in half rows, at each level of detail, against the pack it replaces. In a search, put samples along every long triangle.
- **A part held by two bodies stretches when they part.** The stirrup straps were weighted half to the horse and half to the leg. The falls shipped
  before this drew them to twice their length, and this one, which parts man and horse, to four times. Every check of points and crossings passed;
  a film of the running board showed it. Each strap now goes with the leg alone, and `riderFall.test.ts` fails when any edge that both horse
  and rider hold grows by 1.5 units in any clip. Before moving a rider off his mount, list the pieces that share bones with it.
- **One set of keys can serve different riders.** Seats 1 unit apart, a wider horse, and legs without knees were no obstacle. What differed was
  small: extra thigh angles where there is no knee, and a 55-unit lance that has to be let go.
- **Search with real gradients.** With the horse's fall as a grid of distances for each row, some 200 numbers settle in minutes. Guessing each
  slope by small changes took far longer and missed limits that turned out to be reachable.
- **End keys on a row.** The page starts to sink a fallen unit at 0.66 of the clip, between rows 25 and 26. Keys that end at 0.66 still move there.
- **A side view turns sideways into upwards.** The camera looks down, so a man who slides away from it seems to rise. Look from the other side too.
- **Give heights from the ground.** A drop measured from the seat lands riders of different seats at different heights.
