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
