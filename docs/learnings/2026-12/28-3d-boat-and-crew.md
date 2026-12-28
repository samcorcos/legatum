## 2026-12-28: The transport boat is a real cutter, and is rowed

- **A museum's measurements of a scale model are published dimensions.** Few full-size open boats have their breadth and depth online. Royal
  Museums Greenwich gives length, breadth and height in millimetres for its 1:24 models, so 24 times that is the boat (SLR0774, a clinker
  cutter of about 1838: 6.36 by 1.78 by 1.06 m). `boat.py` measures the model against it on every build. The old one was 2.3 times
  as long as broad; the real one is 3.6.
- **Move the oar and work out the arms** (`boat_crew.py`). Sweep, dip and lean are three short formulas; both hands are points on the
  loom, and each elbow follows from its shoulder and hand. No hand can leave the oar, and a rower is seven bones.
- **A march without a `gait` plays half a round to a hex.** Two strokes to a round make one stroke a hex, and no gait is needed.
- **A bone count is a type in the renderer.** 20 to 25 is a person and 32 a horse (`march::prepare`, `idle::prepare`). The boat and her
  crew have 33.
- **A fall belongs to its hull.** The old capsize, played by a narrower boat, left her in the air. The build now sets each row down on the stone.
- **Two photographs of a scale model from opposite sides are a scaled view.** Read the stations off both as shares of the length from one
  stated edge; where they agree, they stand. `boat.py` then finds the seats as laid in the mesh and compares those, because a check on the
  numbers they were made from can't fail. What isn't to scale (the oars) is listed as such in `boat-parts.json`, with the real figure.
- **A badge clears a long piece's far end, not its top.** The new boat is lower, so her badge was brought down from 17 to 12. In the game it
  then touched the hull and hid the far oars, because from the usual camera a stern that points away stands higher on the screen than a
  man's head on board. It is back at 17. Look at a badge in the game with the piece lying in several directions.
