# 2026-12-31: On the 3D map the Cavalry falls as the Horseman does, except when he faces up the screen (Refs #3745)

- When he is destroyed, the Cavalry now has three falls. Facing E and SE on the screen he falls to his right. Facing W and SW he falls to his left,
  with a horse that kneels first. Facing NW and NE he falls to his right and lies straight out from his horse. Before, he had one fall for every facing.
- Why: with one fall he lay behind his horse in some facings, where the player hardly saw him.
- Why a third fall of his own (`fall-up`): the Horseman's falls to the right leave a rider along his horse with his chest propped up. Facing up the screen,
  that looks like a man who stands beside his horse, or crouches. Now he lies on his side with his head on the ground and his legs together, across the
  screen in both facings.
- The page now tells the board when a rider faces up and to the right. A pack without `fall-up` plays the same fall there as before, so no other unit
  changes.
- To his right he keeps hold of his sabre. To his left he lets go of it early, and it lands on the far side of the horse, as the Cuirassier's
  pistol does.
- He fades as the Horseman does since #4340, so the ground beside him no longer darkens as he goes.
- The two extra falls add 122,880 bytes to his pack, about 100 KB compressed. No triangles or draw calls are added.
