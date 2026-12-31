## 2026-12-31: Land looks like copies when its colour does not change over regions

- **Cause.** Every hex of one terrain had the same mean colour, and only fine brush strokes differed. At play zoom the strokes blur
  and the flat colour is all that is left. Changes over two to seven hexes, with patches of soil inside a hex, are what the eye reads
  as different places.
- **Tune ground paint without the graphics queue.** naga turns `ground.wgsl` and its parts into GLSL, which compiles as C++ with a
  small header of vector types. A 1440 by 900 picture of a real scene then takes about 12 seconds on four processor threads. The final
  judgement still needs the real renderer.
- **Desert and dry Plains meet.** A desert that drifts to red ground looks like Plains. Keep its range pale.
- **Crowns need flat paint.** A round projection stretches the leaf paint at the top and a mirrored one makes faces. Paint laid on
  from six sides, each turned its own way, does neither.
- **The processor preview shows weaker colours than the renderer.** Paint tuned on it alone came out about twice as strong as planned.
  Measure saturation on a real picture before settling the colours.
- **A blur narrower than a hex leaves its scallops.** The shoreline's blur has to be wider than a hex's edge, and the circle that keeps
  each middle on land or water has to join the line on a curve, or its own arc shows.
- **A rock painted from halfway up looks afloat.** Its stone has to begin at the water, with dark water round its foot.
- **Open sea was painted twice.** A page painted its land first and then covered it with water. Skipping the land there made the paint of
  open sea about 60% cheaper on the processor preview, with the same picture.
